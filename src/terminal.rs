// Emulador de terminal nativo: portable-pty (ConPTY/POSIX PTY) + vt100 + renderizado en egui.
// Incluye zoom (Ctrl+/-), Ctrl+Clic en URLs, busqueda (Ctrl+Shift+F), indicador de scrollback y actividad.
use crate::agents;
use crate::config;
use crate::i18n::{self, Lang};
use crate::theme::{TermTheme, UiTokens};
use egui::{Color32, CornerRadius, FontId, Key, Pos2, Rect, Sense, Stroke, Vec2};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub struct PtyTerminal {
    parser: Arc<Mutex<vt100::Parser>>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    master: Box<dyn MasterPty + Send>,
    child: Arc<Mutex<Box<dyn Child + Send + Sync>>>,
    alive: Arc<AtomicBool>,
    exit_code: Arc<Mutex<Option<i32>>>,
    last_output_ms: Arc<AtomicU64>,
    bell_flag: Arc<AtomicBool>,
    cols: u16,
    rows: u16,
    scrollback_offset: usize,
    font_size: f32,
    pub pid: Option<u32>,
    sel_start: Option<(u16, u16)>,
    sel_end: Option<(u16, u16)>,
    selecting: bool,
    exit_banner_written: bool,

    // Busqueda en terminal (Ctrl+Shift+F)
    pub search_open: bool,
    pub search_query: String,

    // Deteccion de actividad en segundo plano
    busy_since: Option<Instant>,
    pub needs_attention: bool,
    spawned_at: Instant,
}

impl PtyTerminal {
    pub fn spawn(
        shell: &str,
        args: &[String],
        cwd: &str,
        cols: u16,
        rows: u16,
        ctx: egui::Context,
    ) -> Result<Self, String> {
        let cols = cols.clamp(10, 500);
        let rows = rows.clamp(4, 300);

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("openpty: {}", e))?;

        let mut cmd = CommandBuilder::new(shell);
        for a in args {
            cmd.arg(a);
        }
        cmd.cwd(cwd);
        cmd.env_clear();
        for (k, v) in agents::shell_env() {
            cmd.env(k, v);
        }

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("spawn: {}", e))?;
        let pid = child.process_id();

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("clone_reader: {}", e))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("take_writer: {}", e))?;

        let parser = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, 5000)));
        let alive = Arc::new(AtomicBool::new(true));
        let exit_code = Arc::new(Mutex::new(None));
        let last_output_ms = Arc::new(AtomicU64::new(0));
        let bell_flag = Arc::new(AtomicBool::new(false));
        let child_arc = Arc::new(Mutex::new(child));

        let parser_bg = Arc::clone(&parser);
        let alive_bg = Arc::clone(&alive);
        let exit_bg = Arc::clone(&exit_code);
        let out_bg = Arc::clone(&last_output_ms);
        let bell_bg = Arc::clone(&bell_flag);
        let child_bg = Arc::clone(&child_arc);
        let ctx_bg = ctx.clone();

        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let slice = &buf[..n];
                        if slice.contains(&0x07) {
                            bell_bg.store(true, Ordering::SeqCst);
                        }
                        out_bg.store(now_ms(), Ordering::SeqCst);
                        if let Ok(mut p) = parser_bg.lock() {
                            p.process(slice);
                        }
                        ctx_bg.request_repaint();
                    }
                    Err(_) => break,
                }
            }
            let code = if let Ok(mut c) = child_bg.lock() {
                c.wait().map(|s| s.exit_code() as i32).unwrap_or(0)
            } else {
                0
            };
            if let Ok(mut ec) = exit_bg.lock() {
                *ec = Some(code);
            }
            alive_bg.store(false, Ordering::SeqCst);
            ctx_bg.request_repaint();
        });

        Ok(Self {
            parser,
            writer: Arc::new(Mutex::new(writer)),
            master: pair.master,
            child: child_arc,
            alive,
            exit_code,
            last_output_ms,
            bell_flag,
            cols,
            rows,
            scrollback_offset: 0,
            font_size: 13.0,
            pid,
            sel_start: None,
            sel_end: None,
            selecting: false,
            exit_banner_written: false,
            search_open: false,
            search_query: String::new(),
            busy_since: None,
            needs_attention: false,
            spawned_at: Instant::now(),
        })
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    /// Actualiza el estado de actividad para avisar cuando una consola en segundo plano termino.
    pub fn poll_activity(&mut self, is_focused: bool) {
        if is_focused {
            self.needs_attention = false;
            self.bell_flag.store(false, Ordering::SeqCst);
            self.busy_since = None;
            return;
        }
        // Ignorar los primeros 4 s de arranque del shell
        if self.spawned_at.elapsed().as_secs() < 4 {
            self.bell_flag.store(false, Ordering::SeqCst);
            return;
        }
        if self.bell_flag.swap(false, Ordering::SeqCst) {
            self.needs_attention = true;
            return;
        }
        let last = self.last_output_ms.load(Ordering::SeqCst);
        if last == 0 {
            return;
        }
        let silence_ms = now_ms().saturating_sub(last);
        if silence_ms < 1200 {
            if self.busy_since.is_none() {
                self.busy_since = Some(Instant::now());
            }
        } else if silence_ms > 2500 {
            if let Some(since) = self.busy_since.take() {
                if since.elapsed().as_secs() >= 2 {
                    self.needs_attention = true;
                }
            }
        }
    }

    pub fn check_exit_banner(&mut self, lang: Lang) -> Option<i32> {
        if !self.is_alive() && !self.exit_banner_written {
            self.exit_banner_written = true;
            let code = self.exit_code.lock().ok().and_then(|g| *g).unwrap_or(0);
            let msg = format!("\r\n\x1b[90m  {}\x1b[0m\r\n", i18n::t_session_ended(lang, code));
            if let Ok(mut p) = self.parser.lock() {
                p.process(msg.as_bytes());
            }
            return Some(code);
        }
        None
    }

    pub fn write_bytes(&self, data: &[u8]) {
        if !self.is_alive() {
            return;
        }
        if let Ok(mut w) = self.writer.lock() {
            let _ = w.write_all(data);
            let _ = w.flush();
        }
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        let cols = cols.clamp(10, 500);
        let rows = rows.clamp(4, 300);
        if cols == self.cols && rows == self.rows {
            return;
        }
        self.cols = cols;
        self.rows = rows;
        let _ = self.master.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        });
        if let Ok(mut p) = self.parser.lock() {
            p.set_size(rows, cols);
        }
    }

    pub fn kill(&mut self) {
        self.alive.store(false, Ordering::SeqCst);
        if let Ok(mut c) = self.child.lock() {
            let _ = c.kill();
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        let (s, e) = (self.sel_start?, self.sel_end?);
        if s == e {
            return None;
        }
        let ((r0, c0), (r1, c1)) = if s <= e { (s, e) } else { (e, s) };
        let Ok(p) = self.parser.lock() else {
            return None;
        };
        let screen = p.screen();
        let mut out = String::new();
        for r in r0..=r1 {
            let start_c = if r == r0 { c0 } else { 0 };
            let end_c = if r == r1 { c1 } else { self.cols.saturating_sub(1) };
            let mut line = String::new();
            for c in start_c..=end_c {
                if let Some(cell) = screen.cell(r, c) {
                    let txt = cell.contents();
                    if txt.is_empty() {
                        line.push(' ');
                    } else {
                        line.push_str(&txt);
                    }
                }
            }
            out.push_str(line.trim_end());
            if r < r1 {
                out.push('\n');
            }
        }
        if out.is_empty() {
            None
        } else {
            Some(out)
        }
    }

    fn url_at(&self, row: u16, col: u16) -> Option<String> {
        let Ok(p) = self.parser.lock() else {
            return None;
        };
        let screen = p.screen();
        let mut line = String::with_capacity(self.cols as usize);
        for c in 0..self.cols {
            if let Some(cell) = screen.cell(row, c) {
                let txt = cell.contents();
                if txt.is_empty() {
                    line.push(' ');
                } else {
                    line.push_str(&txt);
                }
            } else {
                line.push(' ');
            }
        }
        extract_url_at_col(&line, col as usize)
    }

    /// Renderiza el terminal dentro de `rect` y procesa teclado/raton si `focused`.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        theme: &TermTheme,
        tok: &UiTokens,
        lang: Lang,
        focused: bool,
        time: f64,
    ) -> bool {
        let mut clicked = false;

        // Barra de busqueda opcional en la parte superior del terminal
        let term_rect = if self.search_open {
            let sbar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 28.0));
            ui.painter().rect_filled(sbar, 0.0, tok.surface_2);
            ui.painter().line_segment(
                [Pos2::new(sbar.min.x, sbar.max.y), Pos2::new(sbar.max.x, sbar.max.y)],
                Stroke::new(1.5_f32, tok.ink),
            );
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(sbar.shrink2(Vec2::new(6.0, 3.0))), |ui| {
                ui.horizontal_centered(|ui| {
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut self.search_query)
                            .hint_text(i18n::t(lang, "searchHint"))
                            .desired_width((sbar.width() - 70.0).max(80.0))
                            .font(FontId::monospace(11.5)),
                    );
                    if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                        self.search_open = false;
                    }
                    if ui.small_button("X").clicked() {
                        self.search_open = false;
                        self.search_query.clear();
                    }
                });
            });
            Rect::from_min_max(Pos2::new(rect.min.x, sbar.max.y), rect.max)
        } else {
            rect
        };

        let response = ui.allocate_rect(term_rect, Sense::click_and_drag());
        if response.clicked() || response.drag_started() {
            clicked = true;
        }

        let font_id = FontId::monospace(self.font_size);
        let (char_w, char_h) = ui.fonts(|f| {
            let w = f.glyph_width(&font_id, 'M').max(6.0);
            let h = f.row_height(&font_id).max(12.0);
            (w, h)
        });

        let inner = term_rect.shrink(6.0);
        let target_cols = ((inner.width() / char_w).floor() as u16).max(10);
        let target_rows = ((inner.height() / char_h).floor() as u16).max(4);
        self.resize(target_cols, target_rows);

        // Scrollback con rueda del raton
        if response.hovered() {
            let scroll_y = ui.input(|i| i.raw_scroll_delta.y);
            if scroll_y.abs() > 0.5 {
                let delta = (scroll_y / 24.0).round() as isize;
                if delta > 0 {
                    self.scrollback_offset = (self.scrollback_offset + delta as usize).min(5000);
                } else {
                    self.scrollback_offset = self
                        .scrollback_offset
                        .saturating_sub((-delta) as usize);
                }
                if let Ok(mut p) = self.parser.lock() {
                    p.set_scrollback(self.scrollback_offset);
                    self.scrollback_offset = p.screen().scrollback();
                }
            }
        }

        let pos_to_cell = |pos: Pos2| -> (u16, u16) {
            let c = (((pos.x - inner.min.x) / char_w).floor() as i32)
                .clamp(0, self.cols.saturating_sub(1) as i32) as u16;
            let r = (((pos.y - inner.min.y) / char_h).floor() as i32)
                .clamp(0, self.rows.saturating_sub(1) as i32) as u16;
            (r, c)
        };

        // Ctrl+Clic en URL -> abrir en navegador
        let ctrl_down = ui.input(|i| i.modifiers.ctrl);
        if response.hovered() && ctrl_down {
            if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                let (r, c) = pos_to_cell(pos);
                if self.url_at(r, c).is_some() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        }

        if response.clicked_by(egui::PointerButton::Primary) && ctrl_down {
            if let Some(pos) = response.interact_pointer_pos() {
                let (r, c) = pos_to_cell(pos);
                if let Some(url) = self.url_at(r, c) {
                    let _ = webbrowser::open(&url);
                }
            }
        } else if response.drag_started_by(egui::PointerButton::Primary) {
            if let Some(pos) = response.interact_pointer_pos() {
                let cell = pos_to_cell(pos);
                self.sel_start = Some(cell);
                self.sel_end = Some(cell);
                self.selecting = true;
            }
        } else if response.dragged_by(egui::PointerButton::Primary) && self.selecting {
            if let Some(pos) = response.interact_pointer_pos() {
                self.sel_end = Some(pos_to_cell(pos));
            }
        } else if response.drag_stopped() {
            self.selecting = false;
        } else if response.clicked_by(egui::PointerButton::Primary) {
            self.sel_start = None;
            self.sel_end = None;
        }

        // Clic derecho: pegar desde portapapeles
        if response.secondary_clicked() {
            clicked = true;
            self.paste_clipboard();
        }

        // Entrada de teclado cuando esta consola tiene el foco (y no esta escribiendo en busqueda)
        if focused && self.is_alive() && !self.search_open {
            let events = ui.input(|i| i.events.clone());
            let mut app_cursor = false;
            if let Ok(p) = self.parser.lock() {
                app_cursor = p.screen().application_cursor();
            }

            let has_paste_event = events.iter().any(|e| matches!(e, egui::Event::Paste(_)));
            for ev in events {
                match ev {
                    egui::Event::Paste(text) => {
                        self.reset_scrollback();
                        let normalized = text.replace("\r\n", "\r").replace('\n', "\r");
                        self.write_bytes(normalized.as_bytes());
                    }
                    egui::Event::Copy => {
                        self.copy_selection();
                    }
                    egui::Event::Text(text) => {
                        self.reset_scrollback();
                        self.sel_start = None;
                        self.sel_end = None;
                        self.write_bytes(text.as_bytes());
                    }
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => {
                        // No interceptar Ctrl+Alt+Flechas (atajos de snap del gestor de ventanas)
                        if modifiers.ctrl && modifiers.alt {
                            continue;
                        }
                        // Ctrl+Shift+F: abrir busqueda
                        if modifiers.ctrl && modifiers.shift && key == Key::F {
                            self.search_open = !self.search_open;
                            continue;
                        }
                        // Zoom de fuente: Ctrl + / Ctrl - / Ctrl 0
                        if modifiers.ctrl && !modifiers.alt && matches!(key, Key::Plus | Key::Equals) {
                            self.font_size = (self.font_size + 1.0).min(26.0);
                            continue;
                        }
                        if modifiers.ctrl && !modifiers.alt && key == Key::Minus {
                            self.font_size = (self.font_size - 1.0).max(9.0);
                            continue;
                        }
                        if modifiers.ctrl && !modifiers.alt && key == Key::Num0 {
                            self.font_size = 13.0;
                            continue;
                        }
                        // Ctrl+Shift+C: copiar; Ctrl+Shift+V: pegar
                        if modifiers.ctrl && modifiers.shift && key == Key::C {
                            self.copy_selection();
                            continue;
                        }
                        if modifiers.ctrl && modifiers.shift && key == Key::V {
                            if !has_paste_event {
                                self.paste_clipboard();
                            }
                            continue;
                        }
                        // Ctrl+C con seleccion copia; sin seleccion manda SIGINT (\x03)
                        if modifiers.ctrl && !modifiers.shift && !modifiers.alt && key == Key::C {
                            if self.selected_text().is_some() {
                                self.copy_selection();
                                self.sel_start = None;
                                self.sel_end = None;
                                continue;
                            }
                        }
                        // Ctrl+V pega (evitar doble pegado si egui ya emitio Event::Paste)
                        if modifiers.ctrl && !modifiers.shift && !modifiers.alt && key == Key::V {
                            if !has_paste_event {
                                self.paste_clipboard();
                            }
                            continue;
                        }

                        if let Some(bytes) = key_to_vt(key, modifiers, app_cursor) {
                            self.reset_scrollback();
                            self.sel_start = None;
                            self.sel_end = None;
                            self.write_bytes(&bytes);
                        }
                    }
                    _ => {}
                }
            }
        } else if focused && self.search_open && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.search_open = false;
        }

        // Pintado del terminal
        let painter = ui.painter_at(term_rect);
        painter.rect_filled(term_rect, 0.0, theme.bg);

        let sel_range = match (self.sel_start, self.sel_end) {
            (Some(s), Some(e)) if s != e => {
                if s <= e {
                    Some((s, e))
                } else {
                    Some((e, s))
                }
            }
            _ => None,
        };

        let query_lower = if self.search_open && !self.search_query.is_empty() {
            Some(self.search_query.to_lowercase())
        } else {
            None
        };

        if let Ok(p) = self.parser.lock() {
            let screen = p.screen();
            let (cur_r, cur_c) = screen.cursor_position();
            let hide_cursor = screen.hide_cursor() || self.scrollback_offset > 0;

            for r in 0..self.rows {
                let y = inner.min.y + r as f32 * char_h;
                if y > inner.max.y {
                    break;
                }

                // Coincidencias de busqueda en esta fila
                let mut match_cols: Vec<bool> = vec![false; self.cols as usize];
                if let Some(ref q) = query_lower {
                    let mut row_txt = String::with_capacity(self.cols as usize);
                    for c in 0..self.cols {
                        let ch = screen
                            .cell(r, c)
                            .and_then(|cell| cell.contents().chars().next())
                            .unwrap_or(' ');
                        row_txt.push(ch);
                    }
                    let row_lower = row_txt.to_lowercase();
                    let q_len = q.chars().count();
                    for (byte_idx, _) in row_lower.match_indices(q.as_str()) {
                        let start_c = row_lower[..byte_idx].chars().count();
                        for ci in start_c..(start_c + q_len).min(self.cols as usize) {
                            match_cols[ci] = true;
                        }
                    }
                }

                for c in 0..self.cols {
                    let x = inner.min.x + c as f32 * char_w;
                    let cell_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(char_w, char_h));
                    let Some(cell) = screen.cell(r, c) else {
                        continue;
                    };

                    let mut fg = map_color(cell.fgcolor(), true, theme);
                    let mut bg = map_color(cell.bgcolor(), false, theme);
                    if cell.inverse() {
                        std::mem::swap(&mut fg, &mut bg);
                    }

                    let is_sel = sel_range
                        .map(|(s, e)| (r, c) >= s && (r, c) <= e)
                        .unwrap_or(false);
                    if is_sel {
                        bg = theme.selection;
                    } else if match_cols[c as usize] {
                        bg = tok.warn;
                        fg = tok.ink;
                    }

                    if bg != theme.bg {
                        painter.rect_filled(cell_rect, 0.0, bg);
                    }

                    let txt = cell.contents();
                    if !txt.is_empty() && txt != " " {
                        painter.text(
                            Pos2::new(x, y),
                            egui::Align2::LEFT_TOP,
                            txt,
                            font_id.clone(),
                            fg,
                        );
                    }

                    if cell.underline() {
                        let uy = y + char_h - 1.5;
                        painter.line_segment(
                            [Pos2::new(x, uy), Pos2::new(x + char_w, uy)],
                            Stroke::new(1.0_f32, fg),
                        );
                    }
                }
            }

            // Cursor parpadeante cuando la ventana tiene el foco
            if !hide_cursor && cur_r < self.rows && cur_c < self.cols {
                let blink_on = !focused || ((time * 2.0) as i64 % 2 == 0);
                if blink_on {
                    let cx = inner.min.x + cur_c as f32 * char_w;
                    let cy = inner.min.y + cur_r as f32 * char_h;
                    let crect = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(char_w, char_h));
                    if focused {
                        painter.rect_filled(
                            crect,
                            0.0,
                            Color32::from_rgba_unmultiplied(
                                theme.cursor.r(),
                                theme.cursor.g(),
                                theme.cursor.b(),
                                180,
                            ),
                        );
                    } else {
                        painter.rect_stroke(
                            crect,
                            0.0,
                            Stroke::new(1.0_f32, theme.cursor),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
            }
        }

        // Indicador flotante de scrollback + boton para saltar al final
        if self.scrollback_offset > 0 {
            let label = format!("+{} · {}", self.scrollback_offset, i18n::t(lang, "jumpBottom"));
            let galley = ui.painter().layout_no_wrap(label, FontId::monospace(10.0), tok.surface);
            let pill_size = galley.size() + Vec2::new(16.0, 8.0);
            let pill_rect = Rect::from_min_size(
                Pos2::new(term_rect.max.x - pill_size.x - 18.0, term_rect.max.y - pill_size.y - 10.0),
                pill_size,
            );
            let pill_resp = ui.interact(
                pill_rect,
                ui.id().with(("jump_bottom", self.pid)),
                Sense::click(),
            );
            ui.painter().rect_filled(pill_rect, CornerRadius::same(3), tok.ink);
            ui.painter().galley(
                pill_rect.center() - galley.size() / 2.0,
                galley,
                tok.surface,
            );
            if pill_resp.clicked() {
                self.reset_scrollback();
            }
        }

        clicked
    }

    fn reset_scrollback(&mut self) {
        if self.scrollback_offset > 0 {
            self.scrollback_offset = 0;
            if let Ok(mut p) = self.parser.lock() {
                p.set_scrollback(0);
            }
        }
    }

    fn copy_selection(&self) {
        if let Some(txt) = self.selected_text() {
            if let Ok(mut cb) = arboard::Clipboard::new() {
                let _ = cb.set_text(txt);
            }
        }
    }

    fn paste_clipboard(&mut self) {
        if let Ok(mut cb) = arboard::Clipboard::new() {
            if let Ok(txt) = cb.get_text() {
                self.reset_scrollback();
                let normalized = txt.replace("\r\n", "\r").replace('\n', "\r");
                self.write_bytes(normalized.as_bytes());
            }
        }
    }
}

impl Drop for PtyTerminal {
    fn drop(&mut self) {
        self.kill();
    }
}

pub fn extract_url_at_col(line: &str, col: usize) -> Option<String> {
    let bytes = line.as_bytes();
    if col >= bytes.len() {
        return None;
    }
    let mut i = 0;
    while i < line.len() {
        let rest = &line[i..];
        if let Some(pos) = rest.find("https://").or_else(|| rest.find("http://")) {
            let start = i + pos;
            let end = line[start..]
                .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | ')' | ']' | '}'))
                .map(|off| start + off)
                .unwrap_or(line.len());
            let clean = line[start..end].trim_end_matches(|c| matches!(c, '.' | ',' | ';' | ':'));
            let char_start = line[..start].chars().count();
            let char_end = char_start + clean.chars().count();
            if col >= char_start && col < char_end {
                return Some(clean.to_string());
            }
            i = end.max(start + 1);
        } else {
            break;
        }
    }
    None
}

fn map_color(color: vt100::Color, is_fg: bool, theme: &TermTheme) -> Color32 {
    match color {
        vt100::Color::Default => {
            if is_fg {
                theme.fg
            } else {
                theme.bg
            }
        }
        vt100::Color::Idx(i) => {
            if (i as usize) < 16 {
                theme.ansi[i as usize]
            } else if i < 232 {
                let idx = i - 16;
                let r = idx / 36;
                let g = (idx % 36) / 6;
                let b = idx % 6;
                let to_u8 = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
                Color32::from_rgb(to_u8(r), to_u8(g), to_u8(b))
            } else {
                let v = 8 + (i - 232) * 10;
                Color32::from_rgb(v, v, v)
            }
        }
        vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
    }
}

fn key_to_vt(key: Key, mods: egui::Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
    if mods.ctrl && !mods.alt {
        let ctrl_byte = match key {
            Key::A => Some(0x01),
            Key::B => Some(0x02),
            Key::C => Some(0x03),
            Key::D => Some(0x04),
            Key::E => Some(0x05),
            Key::F => Some(0x06),
            Key::G => Some(0x07),
            Key::H => Some(0x08),
            Key::I => Some(0x09),
            Key::J => Some(0x0a),
            Key::K => Some(0x0b),
            Key::L => Some(0x0c),
            Key::M => Some(0x0d),
            Key::N => Some(0x0e),
            Key::O => Some(0x0f),
            Key::P => Some(0x10),
            Key::Q => Some(0x11),
            Key::R => Some(0x12),
            Key::S => Some(0x13),
            Key::T => Some(0x14),
            Key::U => Some(0x15),
            Key::V => Some(0x16),
            Key::W => Some(0x17),
            Key::X => Some(0x18),
            Key::Y => Some(0x19),
            Key::Z => Some(0x1a),
            Key::OpenBracket => Some(0x1b),
            Key::Backslash => Some(0x1c),
            Key::CloseBracket => Some(0x1d),
            _ => None,
        };
        if let Some(b) = ctrl_byte {
            return Some(vec![b]);
        }
    }

    let arrow = |ch: u8| -> Vec<u8> {
        if app_cursor {
            vec![0x1b, b'O', ch]
        } else {
            vec![0x1b, b'[', ch]
        }
    };

    match key {
        Key::Enter => Some(vec![b'\r']),
        Key::Backspace => Some(vec![0x7f]),
        Key::Tab => {
            if mods.shift {
                Some(b"\x1b[Z".to_vec())
            } else {
                Some(vec![b'\t'])
            }
        }
        Key::Escape => Some(vec![0x1b]),
        Key::ArrowUp => Some(arrow(b'A')),
        Key::ArrowDown => Some(arrow(b'B')),
        Key::ArrowRight => Some(arrow(b'C')),
        Key::ArrowLeft => Some(arrow(b'D')),
        Key::Home => Some(b"\x1b[H".to_vec()),
        Key::End => Some(b"\x1b[F".to_vec()),
        Key::Insert => Some(b"\x1b[2~".to_vec()),
        Key::Delete => Some(b"\x1b[3~".to_vec()),
        Key::PageUp => Some(b"\x1b[5~".to_vec()),
        Key::PageDown => Some(b"\x1b[6~".to_vec()),
        Key::F1 => Some(b"\x1bOP".to_vec()),
        Key::F2 => Some(b"\x1bOQ".to_vec()),
        Key::F3 => Some(b"\x1bOR".to_vec()),
        Key::F4 => Some(b"\x1bOS".to_vec()),
        Key::F5 => Some(b"\x1b[15~".to_vec()),
        Key::F6 => Some(b"\x1b[17~".to_vec()),
        Key::F7 => Some(b"\x1b[18~".to_vec()),
        Key::F8 => Some(b"\x1b[19~".to_vec()),
        Key::F9 => Some(b"\x1b[20~".to_vec()),
        Key::F10 => Some(b"\x1b[21~".to_vec()),
        Key::F11 => Some(b"\x1b[23~".to_vec()),
        Key::F12 => Some(b"\x1b[24~".to_vec()),
        _ => None,
    }
}

pub fn log_terminal_err(id: &str, err: &str) {
    config::log_err(&format!("spawn fallo {}: {}", id, err));
}
