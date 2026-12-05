// Interfaz nativa de AI DECK (egui/eframe) con paridad 1-a-1 frente a la version Electron.
use crate::agents::{self, AgentDef};
use crate::config::{self, CustomAgentConfig, SavedLayout, SavedWin};
use crate::i18n::{self, Lang};
use crate::layout::{self, LayoutPreset, ALL_PRESETS};
use crate::terminal::{self, PtyTerminal};
use crate::theme::{self, PaletteId, ThemeMode, UiTokens, ALL_PALETTES};
use crate::updater::{self, UpdateInfo};
use crate::usage::{self, UsageDetail, UsageReport};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Key, Order, Pos2, Rect, Sense, Stroke,
    StrokeKind, Vec2,
};
use std::collections::HashSet;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

enum BgEvent {
    InitialDetect(Vec<AgentDef>),
    AgentsDetected(Vec<AgentDef>, bool), // (agents, silent)
    InstallPoll(String, Vec<AgentDef>, bool), // (agent_id, agents, finished_timeout)
    UsageReady(UsageReport),
    UpdateFound(UpdateInfo),
}

#[derive(Default)]
struct AgentForm {
    id: String,
    title: String,
    exe: String,
    tag: String,
    resume: String,
    command: String,
}

struct ConsoleWin {
    id: usize,
    agent: AgentDef,
    install: bool,
    zone: Option<usize>,
    /// Posicion/tamano flotante en coordenadas relativas al escritorio (px)
    float_rect: Rect,
    sub_label: String,
    alive: bool,
    term: Option<PtyTerminal>,
    spawn_error: Option<String>,
}

enum DragState {
    MoveWin {
        win_id: usize,
        offset: Vec2,
        snap_target: Option<(LayoutPreset, usize)>,
    },
    ResizeWin {
        win_id: usize,
        start_pos: Pos2,
        start_size: Vec2,
    },
    Divider {
        vertical: bool,
        before: Vec<usize>,
        after: Vec<usize>,
    },
}

pub struct AiDeckApp {
    folder: String,
    log_file: String,
    agents: Vec<AgentDef>,
    theme: ThemeMode,
    palette: PaletteId,
    lang: Lang,

    wins: Vec<ConsoleWin>,
    active_win: Option<usize>,
    next_win_id: usize,
    zones: Vec<[f32; 4]>,
    auto_grid: bool,
    pending_restore: Option<SavedLayout>,

    drag: Option<DragState>,
    palette_open: bool,
    picker_for_win: Option<(usize, Pos2)>,

    recent_folders: Vec<String>,
    workspaces_cache: std::collections::HashMap<String, SavedLayout>,
    sidebar_open: bool,
    workspaces_open: bool,
    agent_modal_open: bool,
    agent_form: AgentForm,
    pending_install: Option<AgentDef>,
    broadcast_open: bool,
    broadcast_input: String,
    broadcast_excluded: HashSet<usize>,
    update_info: Option<UpdateInfo>,

    memory_file: Option<String>,
    workspace_memories: std::collections::HashMap<String, String>,
    memory_modal_open: bool,
    memory_editor_path: String,
    memory_editor_text: String,

    usage: Option<UsageReport>,
    usage_busy: bool,
    last_usage_at: Option<Instant>,
    boot_at: Instant,
    initial_usage_triggered: bool,

    status_msg: String,
    status_err: bool,

    save_dirty_at: Option<Instant>,
    last_desk_rect: Rect,
    last_focused: bool,

    tx: Sender<BgEvent>,
    rx: Receiver<BgEvent>,
}

impl AiDeckApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        config::log_info("=== inicio ai-deck (rust nativo) ===");
        install_system_mono_font(&cc.egui_ctx);

        let cfg = config::read_config();
        let home = dirs::home_dir()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| ".".into());
        let folder = cfg
            .last_folder
            .as_deref()
            .filter(|p| Path::new(p).is_dir())
            .map(|s| s.to_string())
            .unwrap_or(home);
        let mut recent_folders = cfg.recent_folders.clone();
        if !recent_folders.contains(&folder) {
            recent_folders.insert(0, folder.clone());
        }
        let initial_layout = cfg
            .workspaces
            .get(&folder)
            .cloned()
            .or(cfg.layout.clone());

        let theme = ThemeMode::from_str(cfg.theme.as_deref().unwrap_or("light"));
        let palette = PaletteId::from_str(cfg.palette.as_deref().unwrap_or("sky"));
        let lang = Lang::from_str(cfg.lang.as_deref().unwrap_or("es"));

        let (tx, rx) = mpsc::channel();

        // Deteccion inicial en segundo plano para no bloquear el primer frame.
        let tx_init = tx.clone();
        let ctx_init = cc.egui_ctx.clone();
        std::thread::spawn(move || {
            let detected = agents::detect_agents(None);
            for a in &detected {
                config::log_info(&format!(
                    "agente {}: {}",
                    a.id,
                    if a.available {
                        a.path.as_deref().unwrap_or("OK")
                    } else {
                        "NO DETECTADO"
                    }
                ));
            }
            let _ = tx_init.send(BgEvent::InitialDetect(detected));
            ctx_init.request_repaint();
        });

        // Comprobacion discreta de nueva version en GitHub Releases.
        let tx_upd = tx.clone();
        let ctx_upd = cc.egui_ctx.clone();
        std::thread::spawn(move || {
            if let Some(info) = updater::check_latest_release() {
                config::log_info(&format!("nueva version disponible: {}", info.tag));
                let _ = tx_upd.send(BgEvent::UpdateFound(info));
                ctx_upd.request_repaint();
            }
        });

        let status_msg = i18n::t(lang, "start").to_string();

        Self {
            folder,
            log_file: config::log_file().to_string_lossy().into_owned(),
            agents: agents::all_agents(),
            theme,
            palette,
            lang,
            wins: Vec::new(),
            active_win: None,
            next_win_id: 1,
            zones: Vec::new(),
            auto_grid: true,
            pending_restore: initial_layout,
            drag: None,
            palette_open: false,
            picker_for_win: None,
            recent_folders,
            workspaces_cache: cfg.workspaces,
            sidebar_open: cfg.sidebar_open.unwrap_or(true),
            workspaces_open: false,
            agent_modal_open: false,
            agent_form: AgentForm::default(),
            pending_install: None,
            broadcast_open: false,
            broadcast_input: String::new(),
            broadcast_excluded: HashSet::new(),
            update_info: None,
            memory_file: cfg.memory_file,
            workspace_memories: cfg.workspace_memories,
            memory_modal_open: false,
            memory_editor_path: String::new(),
            memory_editor_text: String::new(),
            usage: None,
            usage_busy: false,
            last_usage_at: None,
            boot_at: Instant::now(),
            initial_usage_triggered: false,
            status_msg,
            status_err: false,
            save_dirty_at: None,
            last_desk_rect: Rect::from_min_size(Pos2::ZERO, Vec2::new(1180.0, 560.0)),
            last_focused: true,
            tx,
            rx,
        }
    }

    fn say(&mut self, msg: impl Into<String>, is_err: bool) {
        self.status_msg = msg.into();
        self.status_err = is_err;
    }

    fn mark_layout_dirty(&mut self) {
        self.save_dirty_at = Some(Instant::now());
    }

    fn flush_layout_save(&mut self) {
        let Some(at) = self.save_dirty_at else {
            return;
        };
        if at.elapsed() < Duration::from_millis(600) {
            return;
        }
        self.save_dirty_at = None;
        let desk = self.last_desk_rect;
        let dw = desk.width().max(1.0);
        let dh = desk.height().max(1.0);
        let wins: Vec<SavedWin> = self
            .wins
            .iter()
            .filter(|w| !w.install)
            .map(|w| {
                let r = if let Some(zi) = w.zone {
                    if let Some(&z) = self.zones.get(zi) {
                        layout::zone_rect(z, desk)
                    } else {
                        w.float_rect.translate(desk.min.to_vec2())
                    }
                } else {
                    w.float_rect.translate(desk.min.to_vec2())
                };
                SavedWin {
                    agent_id: w.agent.id.clone(),
                    zone: w.zone,
                    rect: Some([
                        (r.min.x - desk.min.x) / dw,
                        (r.min.y - desk.min.y) / dh,
                        r.width() / dw,
                        r.height() / dh,
                    ]),
                }
            })
            .collect();

        let saved = SavedLayout {
            auto_grid: self.auto_grid,
            zones: self.zones.clone(),
            wins,
            updated_at: Some(chrono::Local::now().format("%d/%m %H:%M").to_string()),
        };
        self.workspaces_cache.insert(self.folder.clone(), saved.clone());
        config::update_layout(&self.folder, saved);
    }

    fn switch_workspace(&mut self, new_folder: String, ctx: &egui::Context) {
        if !Path::new(&new_folder).is_dir() {
            self.say(i18n::t(self.lang, "folderMissing"), true);
            return;
        }
        // Guardar layout del workspace actual antes de cambiar
        self.save_dirty_at = Some(Instant::now() - Duration::from_secs(1));
        self.flush_layout_save();

        // Cerrar consolas del workspace anterior
        for mut w in self.wins.drain(..) {
            if let Some(ref mut t) = w.term {
                t.kill();
            }
        }
        self.active_win = None;
        self.zones.clear();
        self.auto_grid = true;

        self.folder = new_folder.clone();
        config::update_folder(&new_folder);
        self.recent_folders.retain(|f| f != &new_folder);
        self.recent_folders.insert(0, new_folder.clone());
        self.recent_folders.truncate(10);
        self.say(i18n::t_folder_set(self.lang, &new_folder), false);

        // Restaurar layout guardado para este workspace si existe
        let cfg = config::read_config();
        if let Some(saved) = cfg.workspaces.get(&new_folder).cloned() {
            self.restore_layout(saved, ctx);
        }
    }

    fn trigger_detect(&mut self, max_age: Option<Duration>, silent: bool, ctx: &egui::Context) {
        if !silent {
            self.say(i18n::t(self.lang, "searching"), false);
        }
        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let found = agents::detect_agents(max_age);
            let ok: Vec<&str> = found
                .iter()
                .filter(|a| a.available)
                .map(|a| a.id.as_str())
                .collect();
            config::log_info(&format!(
                "redeteccion: {}",
                if ok.is_empty() {
                    "ninguno".into()
                } else {
                    ok.join(", ")
                }
            ));
            let _ = tx.send(BgEvent::AgentsDetected(found, silent));
            ctx_c.request_repaint();
        });
    }

    fn trigger_usage(&mut self, ctx: &egui::Context) {
        if self.usage_busy {
            return;
        }
        self.usage_busy = true;
        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let report = usage::read_usage_all();
            let _ = tx.send(BgEvent::UsageReady(report));
            ctx_c.request_repaint();
        });
    }

    fn process_bg_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                BgEvent::InitialDetect(detected) => {
                    self.agents = detected;
                    if let Some(saved) = self.pending_restore.take() {
                        self.restore_layout(saved, ctx);
                    }
                }
                BgEvent::AgentsDetected(detected, silent) => {
                    self.agents = detected;
                    if !silent {
                        let ok: Vec<&str> = self
                            .agents
                            .iter()
                            .filter(|a| a.available)
                            .map(|a| a.title.as_str())
                            .collect();
                        if ok.is_empty() {
                            self.say(i18n::t(self.lang, "noneDetected"), false);
                        } else {
                            self.say(i18n::t_detected(self.lang, &ok.join(", ")), false);
                        }
                    }
                }
                BgEvent::InstallPoll(agent_id, detected, finished_timeout) => {
                    self.agents = detected;
                    if let Some(a) = self.agents.iter().find(|a| a.id == agent_id) {
                        if a.available {
                            let title = a.title.clone();
                            self.say(i18n::t_installed(self.lang, &title), false);
                        } else if finished_timeout {
                            let title = a.title.clone();
                            self.say(i18n::t_install_stuck(self.lang, &title), true);
                        }
                    }
                }
                BgEvent::UsageReady(report) => {
                    self.usage = Some(report);
                    self.usage_busy = false;
                    self.last_usage_at = Some(Instant::now());
                }
                BgEvent::UpdateFound(info) => {
                    self.update_info = Some(info);
                }
            }
        }
    }

    fn restore_layout(&mut self, saved: SavedLayout, ctx: &egui::Context) {
        if saved.wins.is_empty() {
            return;
        }
        self.auto_grid = saved.auto_grid;
        self.zones = saved.zones;
        self.say(i18n::t_restoring(self.lang, saved.wins.len()), false);

        for sw in saved.wins {
            let Some(agent) = self
                .agents
                .iter()
                .find(|a| a.id == sw.agent_id && a.available)
                .cloned()
            else {
                continue;
            };
            self.open_agent(agent, false, true, Some((sw.zone, sw.rect)), ctx);
        }
        self.mark_layout_dirty();
    }

    fn open_agent(
        &mut self,
        agent: AgentDef,
        install: bool,
        resume: bool,
        restore: Option<(Option<usize>, Option<[f32; 4]>)>,
        ctx: &egui::Context,
    ) {
        let id = self.next_win_id;
        self.next_win_id += 1;

        if !Path::new(&self.folder).is_dir() {
            self.say(i18n::t(self.lang, "folderMissing"), true);
            return;
        }

        let (shell, args, label) = agents::build_spawn_command(&agent, install, resume, self.lang);
        let spawn_res = PtyTerminal::spawn(&shell, &args, &self.folder, 100, 30, ctx.clone());

        let (term, sub_label, alive, spawn_error) = match spawn_res {
            Ok(t) => {
                let pid_str = t.pid.map(|p| format!("pid {} · ", p)).unwrap_or_default();
                config::log_info(&format!(
                    "spawn w{} {}{}{} pid={:?} cwd={}",
                    id,
                    agent.id,
                    if install { " (instalacion)" } else { "" },
                    if resume && agent.resume.is_some() {
                        " (retoma)"
                    } else {
                        ""
                    },
                    t.pid,
                    self.folder
                ));
                if !install {
                    let msg = i18n::t_opened(self.lang, &agent.title, &self.folder);
                    self.say(msg, false);
                }
                (Some(t), format!("{}{}", pid_str, label), true, None)
            }
            Err(e) => {
                terminal::log_terminal_err(&agent.id, &e);
                let msg = i18n::t_cannot_open(self.lang, &e);
                self.say(msg.clone(), true);
                (None, label, false, Some(msg))
            }
        };

        let desk = self.last_desk_rect;
        let n_existing = self.wins.len();
        let mut float_rect = {
            let w = (desk.width() / 2.0 - 24.0).clamp(320.0, 640.0);
            let h = (desk.height() / 2.0 - 24.0).clamp(200.0, 420.0);
            let x = (24.0 + ((n_existing % 6) as f32) * 28.0).clamp(0.0, (desk.width() - w).max(0.0));
            let y = (20.0 + ((n_existing % 6) as f32) * 26.0).clamp(0.0, (desk.height() - h).max(0.0));
            Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
        };

        let mut zone = None;
        if let Some((rz, rrect)) = restore {
            if let Some(zi) = rz {
                if zi < self.zones.len() {
                    zone = Some(zi);
                }
            }
            if zone.is_none() {
                if let Some([x, y, w, h]) = rrect {
                    float_rect = Rect::from_min_size(
                        Pos2::new(x * desk.width(), y * desk.height()),
                        Vec2::new((w * desk.width()).max(280.0), (h * desk.height()).max(160.0)),
                    );
                }
            }
        } else if !self.auto_grid && !self.zones.is_empty() {
            let taken: HashSet<usize> = self.wins.iter().filter_map(|w| w.zone).collect();
            let free = (0..self.zones.len()).find(|i| !taken.contains(i));
            zone = free.or_else(|| layout::grow_zones(&mut self.zones, desk));
        }

        self.wins.push(ConsoleWin {
            id,
            agent,
            install,
            zone,
            float_rect,
            sub_label,
            alive,
            term,
            spawn_error,
        });
        self.active_win = Some(id);

        if restore.is_none() && self.auto_grid {
            self.regrid();
        } else {
            self.mark_layout_dirty();
        }
    }

    fn install_agent(&mut self, agent: AgentDef) {
        if agent.install.is_none() {
            self.say(i18n::t(self.lang, "noAutoInstall"), true);
            return;
        }
        self.pending_install = Some(agent);
    }

    fn confirm_install_agent(&mut self, agent: AgentDef, ctx: &egui::Context) {
        config::log_info(&format!("confirmacion instalar {}: si", agent.id));
        self.say(i18n::t_installing(self.lang, &agent.title), false);
        let aid = agent.id.clone();
        self.open_agent(agent, true, false, None, ctx);

        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            for i in 0..45 {
                std::thread::sleep(Duration::from_secs(4));
                let found = agents::detect_agents(None);
                let ok = found.iter().any(|a| a.id == aid && a.available);
                let finished = i == 44;
                let _ = tx.send(BgEvent::InstallPoll(aid.clone(), found, finished));
                ctx_c.request_repaint();
                if ok {
                    break;
                }
            }
        });
    }

    fn close_win(&mut self, win_id: usize) {
        if let Some(pos) = self.wins.iter().position(|w| w.id == win_id) {
            let mut w = self.wins.remove(pos);
            if let Some(ref mut t) = w.term {
                t.kill();
            }
            config::log_info(&format!("kill w{}", win_id));
        }
        if self.active_win == Some(win_id) {
            self.active_win = self.wins.last().map(|w| w.id);
        }
        if self.auto_grid {
            self.regrid();
        } else {
            self.compact_zones();
            self.mark_layout_dirty();
        }
        self.say(i18n::t(self.lang, "closed"), false);
    }

    fn focus_win(&mut self, win_id: usize) {
        self.active_win = Some(win_id);
        // Traer al frente en el orden Z (ultimo elemento se dibuja encima)
        if let Some(pos) = self.wins.iter().position(|w| w.id == win_id) {
            let w = self.wins.remove(pos);
            self.wins.push(w);
        }
    }

    fn regrid(&mut self) {
        if self.wins.is_empty() {
            self.zones.clear();
            self.mark_layout_dirty();
            return;
        }
        self.zones = layout::grid_zones(self.wins.len());
        for (i, w) in self.wins.iter_mut().enumerate() {
            w.zone = Some(i);
        }
        self.mark_layout_dirty();
    }

    fn fill_zones(&mut self) {
        let taken: HashSet<usize> = self.wins.iter().filter_map(|w| w.zone).collect();
        let mut free: Vec<usize> = (0..self.zones.len())
            .filter(|i| !taken.contains(i))
            .collect();
        for w in &mut self.wins {
            if w.zone.is_none() {
                if let Some(i) = free.first().copied() {
                    free.remove(0);
                    w.zone = Some(i);
                } else {
                    break;
                }
            }
        }
    }

    fn compact_zones(&mut self) {
        let mut snapped: Vec<(usize, usize)> = self
            .wins
            .iter()
            .enumerate()
            .filter_map(|(idx, w)| w.zone.map(|z| (z, idx)))
            .collect();
        snapped.sort_by_key(|(z, _)| *z);
        for (new_z, (_, idx)) in snapped.into_iter().enumerate() {
            self.wins[idx].zone = Some(new_z);
        }
        self.fill_zones();
    }

    fn set_layout(&mut self, preset: LayoutPreset, win_id: usize, zone_index: usize) {
        self.auto_grid = false;
        self.zones = preset.zones();
        for w in &mut self.wins {
            w.zone = None;
        }
        if let Some(w) = self.wins.iter_mut().find(|w| w.id == win_id) {
            w.zone = Some(zone_index.min(self.zones.len().saturating_sub(1)));
        }
        self.fill_zones();
        self.mark_layout_dirty();
        self.say(i18n::t(self.lang, preset.i18n_key()), false);
    }

    fn cascade(&mut self) {
        self.auto_grid = false;
        self.zones.clear();
        let desk = self.last_desk_rect;
        let w = (desk.width() * 0.7).min(720.0).max(280.0);
        let h = (desk.height() * 0.7).min(460.0).max(160.0);
        for (i, win) in self.wins.iter_mut().enumerate() {
            win.zone = None;
            let x = (20.0 + i as f32 * 30.0).clamp(0.0, (desk.width() - w).max(0.0));
            let y = (16.0 + i as f32 * 28.0).clamp(0.0, (desk.height() - h).max(0.0));
            win.float_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
        }
        self.mark_layout_dirty();
        self.say(i18n::t(self.lang, "cascadeMsg"), false);
    }

    fn save_prefs(&self) {
        config::update_prefs(self.theme.code(), self.palette.code(), self.lang.code());
    }

    fn active_memory_path(&self) -> Option<String> {
        if let Some(p) = self.workspace_memories.get(&self.folder) {
            if Path::new(p).is_file() {
                return Some(p.clone());
            }
        }
        for name in ["AI-DECK-MEMORY.md", "MEMORY.md", "CLAUDE.md", "AGENTS.md"] {
            let cand = Path::new(&self.folder).join(name);
            if cand.is_file() {
                return Some(cand.to_string_lossy().into_owned());
            }
        }
        if let Some(ref g) = self.memory_file {
            if Path::new(g).is_file() {
                return Some(g.clone());
            }
        }
        None
    }

    fn pick_memory_file(&mut self) {
        let mut dlg = rfd::FileDialog::new()
            .set_title(i18n::t(self.lang, "memoryPickTitle"))
            .add_filter("Markdown", &["md", "markdown"]);
        if Path::new(&self.folder).is_dir() {
            dlg = dlg.set_directory(&self.folder);
        }
        if let Some(picked) = dlg.pick_file() {
            let p = picked.to_string_lossy().into_owned();
            self.workspace_memories.insert(self.folder.clone(), p.clone());
            self.memory_file = Some(p.clone());
            config::update_workspace_memory(&self.folder, Some(p.clone()));
            self.memory_editor_path = p.clone();
            self.memory_editor_text = std::fs::read_to_string(&p).unwrap_or_default();
            self.say(i18n::t(self.lang, "memorySaved"), false);
        }
    }

    fn open_memory_modal(&mut self) {
        if let Some(p) = self.active_memory_path() {
            self.memory_editor_path = p.clone();
            self.memory_editor_text = std::fs::read_to_string(&p).unwrap_or_default();
        } else {
            let default_p = Path::new(&self.folder)
                .join("AI-DECK-MEMORY.md")
                .to_string_lossy()
                .into_owned();
            self.memory_editor_path = default_p;
            self.memory_editor_text.clear();
        }
        self.memory_modal_open = true;
    }

    fn inject_memory_into(&mut self, target_win_id: Option<usize>) {
        let Some(path) = self.active_memory_path() else {
            self.say(i18n::t(self.lang, "noMemory"), true);
            return;
        };
        let prompt = match self.lang {
            Lang::Es => format!(
                "Lee el archivo '{}' para cargar el contexto del proyecto antes de continuar.\r",
                path
            ),
            Lang::En => format!(
                "Read the file '{}' to load the project context before continuing.\r",
                path
            ),
        };

        let mut sent = 0usize;
        if let Some(wid) = target_win_id.or(self.active_win) {
            if let Some(w) = self.wins.iter().find(|w| w.id == wid && w.alive && !w.install) {
                if let Some(ref t) = w.term {
                    t.write_bytes(prompt.as_bytes());
                    sent += 1;
                }
            }
        } else {
            for w in &self.wins {
                if w.alive && !w.install {
                    if let Some(ref t) = w.term {
                        t.write_bytes(prompt.as_bytes());
                        sent += 1;
                    }
                }
            }
        }
        if sent > 0 {
            self.say(i18n::t(self.lang, "memoryInjected"), false);
        }
    }

    fn check_timers_and_focus(&mut self, ctx: &egui::Context) {
        // Sondeo de uso inicial a los 3 s del arranque, luego cada 10 minutos.
        if !self.initial_usage_triggered && self.boot_at.elapsed() >= Duration::from_secs(3) {
            self.initial_usage_triggered = true;
            self.trigger_usage(ctx);
        } else if let Some(last) = self.last_usage_at {
            if last.elapsed() >= Duration::from_secs(600) {
                self.trigger_usage(ctx);
            }
        }

        // Redeteccion con cache de 30s al recuperar el foco de la ventana.
        let focused = ctx.input(|i| i.focused);
        if focused && !self.last_focused {
            self.trigger_detect(Some(Duration::from_secs(30)), true, ctx);
        }
        self.last_focused = focused;

        // Revisar si alguna consola termino o requiere atencion.
        let active_id = self.active_win;
        for w in &mut self.wins {
            let is_active = active_id == Some(w.id);
            if let Some(ref mut term) = w.term {
                term.poll_activity(is_active);
                if let Some(code) = term.check_exit_banner(self.lang) {
                    w.alive = false;
                    config::log_info(&format!("exit w{} {} code={}", w.id, w.agent.id, code));
                }
            }
        }

        // Atajos Ctrl+Alt+Flechas para acoplar la consola activa.
        if let Some(active_id) = self.active_win {
            let snap_cmd = ctx.input(|i| {
                if !i.modifiers.ctrl || !i.modifiers.alt {
                    return None;
                }
                if i.key_pressed(Key::ArrowLeft) {
                    Some((LayoutPreset::TwoCol, 0))
                } else if i.key_pressed(Key::ArrowRight) {
                    Some((LayoutPreset::TwoCol, 1))
                } else if i.key_pressed(Key::ArrowUp) {
                    Some((LayoutPreset::Full, 0))
                } else if i.key_pressed(Key::ArrowDown) {
                    Some((LayoutPreset::TwoRow, 1))
                } else {
                    None
                }
            });
            if let Some((preset, zidx)) = snap_cmd {
                self.set_layout(preset, active_id, zidx);
            }
        }

        self.flush_layout_save();
    }
}

impl eframe::App for AiDeckApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_bg_events(ctx);
        self.check_timers_and_focus(ctx);

        let tok = theme::ui_tokens(self.palette, self.theme);
        let ttheme = theme::term_theme(self.palette, self.theme);
        let time = ctx.input(|i| i.time);

        // Aplicar visuales base de egui coherentes con la paleta actual.
        let mut visuals = match self.theme {
            ThemeMode::Light => egui::Visuals::light(),
            ThemeMode::Dark => egui::Visuals::dark(),
        };
        visuals.panel_fill = tok.surface;
        visuals.window_fill = tok.surface;
        visuals.override_text_color = Some(tok.ink);
        ctx.set_visuals(visuals);

        // --- 1. CABECERA (#bar) ---
        egui::TopBottomPanel::top("header_bar")
            .exact_height(48.0)
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter();
                painter.rect_filled(rect, 0.0, tok.accent);
                paint_scanlines(painter, rect, theme::with_alpha(tok.ink, 18), 6.0, 2.0);
                painter.line_segment(
                    [Pos2::new(rect.min.x, rect.max.y - 1.5), Pos2::new(rect.max.x, rect.max.y - 1.5)],
                    Stroke::new(3.0_f32, tok.ink),
                );

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(14.0, 7.0))), |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;

                        // Sidebar toggle + Brand plaque [ AI DECK ]
                        if retro_icon_button(
                            ui,
                            VectorIcon::Sidebar,
                            &tok,
                            i18n::t(self.lang, "sessionsToggle"),
                        )
                        .clicked()
                        {
                            self.sidebar_open = !self.sidebar_open;
                            config::update_sidebar_open(self.sidebar_open);
                        }
                        paint_brand_badge(ui, &tok, time);

                        // Folder box: [ 01 // CARPETA ] [ path ] [ EXAMINAR ]
                        let right_controls_w = 240.0;
                        let avail_w = (ui.available_width() - right_controls_w).max(200.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(avail_w, 32.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                let box_rect = ui.available_rect_before_wrap();
                                ui.painter().rect_filled(
                                    box_rect,
                                    CornerRadius::same(4),
                                    theme::with_alpha(tok.surface, 145),
                                );
                                ui.painter().rect_stroke(
                                    box_rect,
                                    CornerRadius::same(4),
                                    Stroke::new(1.5_f32, tok.ink),
                                    StrokeKind::Inside,
                                );
                                ui.add_space(6.0);
                                paint_section_lbl(ui, i18n::t(self.lang, "secFolder"), &tok);
                                ui.add_space(4.0);

                                let browse_w = 88.0;
                                let field_w = (ui.available_width() - browse_w - 14.0).max(80.0);
                                let (f_rect, f_resp) =
                                    ui.allocate_exact_size(Vec2::new(field_w, 24.0), Sense::click());
                                ui.painter().rect_filled(
                                    f_rect,
                                    CornerRadius::same(3),
                                    if f_resp.hovered() { tok.surface_2 } else { tok.surface },
                                );
                                ui.painter().rect_stroke(
                                    f_rect,
                                    CornerRadius::same(3),
                                    Stroke::new(2.0_f32, tok.ink),
                                    StrokeKind::Inside,
                                );
                                let clipped = ui.painter().with_clip_rect(
                                    Rect::from_min_max(f_rect.min + Vec2::new(8.0, 2.0), f_rect.max - Vec2::new(20.0, 2.0)),
                                );
                                clipped.text(
                                    Pos2::new(f_rect.min.x + 8.0, f_rect.center().y),
                                    Align2::LEFT_CENTER,
                                    &self.folder,
                                    FontId::monospace(12.0),
                                    tok.ink,
                                );
                                // Caret vectorial para indicar que es desplegable
                                let cx = f_rect.max.x - 11.0;
                                let cy = f_rect.center().y;
                                ui.painter().add(egui::Shape::convex_polygon(
                                    vec![
                                        Pos2::new(cx - 3.5, cy - 2.0),
                                        Pos2::new(cx + 3.5, cy - 2.0),
                                        Pos2::new(cx, cy + 2.5),
                                    ],
                                    tok.muted,
                                    Stroke::NONE,
                                ));
                                f_resp.clone().on_hover_text(format!(
                                    "{}\n{}",
                                    self.folder,
                                    i18n::t(self.lang, "workspacesTitle")
                                ));
                                if f_resp.clicked() && !self.recent_folders.is_empty() {
                                    self.workspaces_open = !self.workspaces_open;
                                }
                                if self.workspaces_open {
                                    let pop_pos = Pos2::new(f_rect.min.x, f_rect.max.y + 6.0);
                                    self.show_workspaces_popup(ctx, pop_pos, f_rect.width().max(260.0), &tok);
                                }

                                ui.add_space(4.0);
                                if retro_button(ui, i18n::t(self.lang, "browse"), &tok, false, false, None).clicked() {
                                    if let Some(picked) = rfd::FileDialog::new()
                                        .set_title(i18n::t(self.lang, "pickFolderTitle"))
                                        .set_directory(&self.folder)
                                        .pick_folder()
                                    {
                                        let f = picked.to_string_lossy().into_owned();
                                        self.switch_workspace(f, ctx);
                                    }
                                }
                            },
                        );

                        // Right controls: Palette, Theme, Lang
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;

                            if retro_button(
                                ui,
                                self.lang.other_label(),
                                &tok,
                                false,
                                false,
                                Some(i18n::t(self.lang, "langTitle")),
                            )
                            .clicked()
                            {
                                self.lang = self.lang.toggle();
                                self.save_prefs();
                            }

                            let theme_icon = match self.theme {
                                ThemeMode::Dark => VectorIcon::Sun,
                                ThemeMode::Light => VectorIcon::Moon,
                            };
                            if retro_icon_button(
                                ui,
                                theme_icon,
                                &tok,
                                i18n::t(self.lang, "themeTitle"),
                            )
                            .clicked()
                            {
                                self.theme = self.theme.toggle();
                                self.save_prefs();
                            }

                            let swatch = self.palette.swatches()[if self.theme == ThemeMode::Dark { 1 } else { 0 }];
                            let pal_name = i18n::t(self.lang, self.palette.label_key()).to_uppercase();
                            let pal_resp = retro_palette_button(
                                ui,
                                &pal_name,
                                swatch,
                                &tok,
                                i18n::t(self.lang, "paletteTitle"),
                            );
                            if pal_resp.clicked() {
                                self.palette_open = !self.palette_open;
                            }

                            if self.palette_open {
                                let popup_pos = Pos2::new(
                                    (pal_resp.rect.min.x - 40.0).max(8.0),
                                    pal_resp.rect.max.y + 6.0,
                                );
                                self.show_palette_popup(ctx, popup_pos, &tok);
                            }

                            if let Some(ref upd) = self.update_info.clone() {
                                if retro_button(
                                    ui,
                                    &upd.tag,
                                    &tok,
                                    false,
                                    true,
                                    Some(i18n::t(self.lang, "updateAvailable")),
                                )
                                .clicked()
                                {
                                    let _ = webbrowser::open(&upd.url);
                                }
                            }
                        });
                    });
                });
            });

        // --- 2. BARRA DE AGENTES Y VISTA (#launcher) ---
        egui::TopBottomPanel::top("launcher_bar")
            .exact_height(52.0)
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().rect_filled(rect, 0.0, tok.surface_2);
                ui.painter().line_segment(
                    [Pos2::new(rect.min.x, rect.max.y - 1.0), Pos2::new(rect.max.x, rect.max.y - 1.0)],
                    Stroke::new(2.0_f32, tok.ink),
                );

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(14.0, 6.0))), |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        paint_section_lbl(ui, i18n::t(self.lang, "secAgents"), &tok);

                        let agents_snapshot = self.agents.clone();
                        for a in agents_snapshot {
                            let installable = !a.available && a.install.is_some();
                            let tag_text = if a.available {
                                if let Some(ref tk) = a.tag_key {
                                    i18n::t(self.lang, tk).to_string()
                                } else if let Some(ref tg) = a.tag {
                                    let tr = i18n::t(self.lang, tg);
                                    if tr.is_empty() {
                                        tg.clone()
                                    } else {
                                        tr.to_string()
                                    }
                                } else {
                                    String::new()
                                }
                            } else if installable {
                                i18n::t(self.lang, "toInstall").to_string()
                            } else {
                                i18n::t(self.lang, "notInstalled").to_string()
                            };

                            let tip = if a.available {
                                a.path.clone().unwrap_or_default()
                            } else if let Some(ref inst) = a.install {
                                let how = {
                                    let tr = i18n::t(self.lang, &inst.how_key);
                                    if tr.is_empty() {
                                        inst.how_key.as_str()
                                    } else {
                                        tr
                                    }
                                };
                                i18n::t_install_hint(self.lang, how, &inst.cmd)
                            } else {
                                a.note.clone().unwrap_or_else(|| {
                                    i18n::t_not_in_path(self.lang, a.exe.as_deref().unwrap_or(""))
                                })
                            };

                            let resp = retro_agent_button(
                                ui,
                                &a.title,
                                &tag_text,
                                a.available,
                                installable,
                                &tok,
                                &tip,
                            );
                            if resp.clicked() {
                                if installable {
                                    self.install_agent(a);
                                } else {
                                    self.open_agent(a, false, false, None, ctx);
                                }
                            }
                        }

                        if retro_button(
                            ui,
                            "+",
                            &tok,
                            false,
                            false,
                            Some(i18n::t(self.lang, "addAgent")),
                        )
                        .clicked()
                        {
                            self.agent_modal_open = !self.agent_modal_open;
                        }

                        if retro_icon_button(
                            ui,
                            VectorIcon::Refresh,
                            &tok,
                            i18n::t(self.lang, "redetect"),
                        )
                        .clicked()
                        {
                            self.trigger_detect(None, false, ctx);
                        }

                        // Right side: 03 // VISTA + MOSAICO / CASCADA / DIFUNDIR / LOG
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if retro_button(
                                ui,
                                i18n::t(self.lang, "log"),
                                &tok,
                                false,
                                false,
                                Some(i18n::t(self.lang, "logTitle")),
                            )
                            .clicked()
                            {
                                let msg = i18n::t_log_path(self.lang, &self.log_file);
                                self.say(msg, false);
                            }
                            if retro_button(
                                ui,
                                i18n::t(self.lang, "broadcast"),
                                &tok,
                                false,
                                self.broadcast_open,
                                Some(i18n::t(self.lang, "broadcastTitle")),
                            )
                            .clicked()
                            {
                                self.broadcast_open = !self.broadcast_open;
                            }
                            if retro_button(
                                ui,
                                i18n::t(self.lang, "cascade"),
                                &tok,
                                false,
                                false,
                                Some(i18n::t(self.lang, "cascadeTitle")),
                            )
                            .clicked()
                            {
                                self.cascade();
                            }
                            if retro_button(
                                ui,
                                i18n::t(self.lang, "tile"),
                                &tok,
                                false,
                                false,
                                Some(i18n::t(self.lang, "tileTitle")),
                            )
                            .clicked()
                            {
                                self.auto_grid = true;
                                self.regrid();
                                self.say(i18n::t(self.lang, "autoTile"), false);
                            }
                            paint_section_lbl(ui, i18n::t(self.lang, "secView"), &tok);
                        });
                    });
                });
            });

        // --- 2b. BARRA DE DIFUSION (BROADCAST) OPCIONAL ---
        if self.broadcast_open {
            egui::TopBottomPanel::top("broadcast_bar")
                .exact_height(40.0)
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let rect = ui.max_rect();
                    ui.painter().rect_filled(rect, 0.0, tok.install);
                    ui.painter().line_segment(
                        [Pos2::new(rect.min.x, rect.max.y - 1.0), Pos2::new(rect.max.x, rect.max.y - 1.0)],
                        Stroke::new(2.0_f32, tok.ink),
                    );
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(14.0, 5.0))), |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            paint_section_lbl(ui, i18n::t(self.lang, "broadcast"), &tok);

                            // Selector rapido de consolas destino
                            let win_list: Vec<(usize, String)> = self
                                .wins
                                .iter()
                                .filter(|w| w.alive && !w.install)
                                .map(|w| (w.id, format!("{} #{}", w.agent.title, w.id)))
                                .collect();
                            for (wid, label) in win_list {
                                let mut selected = !self.broadcast_excluded.contains(&wid);
                                if ui.checkbox(&mut selected, label).changed() {
                                    if selected {
                                        self.broadcast_excluded.remove(&wid);
                                    } else {
                                        self.broadcast_excluded.insert(wid);
                                    }
                                }
                            }

                            let send_w = 80.0;
                            let edit_w = (ui.available_width() - send_w - 16.0).max(160.0);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.broadcast_input)
                                    .hint_text(i18n::t(self.lang, "broadcastHint"))
                                    .desired_width(edit_w)
                                    .font(FontId::monospace(12.0)),
                            );
                            let enter_pressed = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                            let send_clicked = retro_button(ui, i18n::t(self.lang, "send"), &tok, false, false, None).clicked();

                            if (enter_pressed || send_clicked) && !self.broadcast_input.trim().is_empty() {
                                let payload = format!("{}\r", self.broadcast_input);
                                let mut sent = 0usize;
                                for w in &self.wins {
                                    if w.alive && !w.install && !self.broadcast_excluded.contains(&w.id) {
                                        if let Some(ref t) = w.term {
                                            t.write_bytes(payload.as_bytes());
                                            sent += 1;
                                        }
                                    }
                                }
                                if sent > 0 {
                                    self.broadcast_input.clear();
                                    self.say(i18n::t(self.lang, "broadcastSent"), false);
                                }
                            }
                        });
                    });
                });
        }

        // --- 5. PIE DE ESTADO (#status) ---
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(28.0)
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().rect_filled(rect, 0.0, tok.surface);
                ui.painter().line_segment(
                    [Pos2::new(rect.min.x, rect.min.y + 1.0), Pos2::new(rect.max.x, rect.min.y + 1.0)],
                    Stroke::new(2.0_f32, tok.ink),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(14.0, 2.0))), |ui| {
                    ui.horizontal_centered(|ui| {
                        let (ir, _) = ui.allocate_exact_size(Vec2::new(10.0, 12.0), Sense::hover());
                        if self.status_err {
                            let pts = vec![
                                Pos2::new(ir.center().x, ir.min.y + 1.0),
                                Pos2::new(ir.max.x, ir.max.y - 1.0),
                                Pos2::new(ir.min.x, ir.max.y - 1.0),
                            ];
                            ui.painter().add(egui::Shape::convex_polygon(pts, tok.bad, Stroke::NONE));
                        } else {
                            let pts = vec![
                                Pos2::new(ir.min.x + 1.0, ir.min.y + 1.0),
                                Pos2::new(ir.max.x - 1.0, ir.center().y),
                                Pos2::new(ir.min.x + 1.0, ir.max.y - 1.0),
                            ];
                            ui.painter().add(egui::Shape::convex_polygon(pts, tok.accent_strong, Stroke::NONE));
                        }
                        ui.label(
                            egui::RichText::new(&self.status_msg)
                                .monospace()
                                .size(11.0)
                                .strong()
                                .color(if self.status_err { tok.bad } else { tok.ink }),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let cnt_txt = i18n::t_consoles(self.lang, self.wins.len()).to_uppercase();
                            let galley = ui.painter().layout_no_wrap(
                                cnt_txt,
                                FontId::monospace(10.0),
                                tok.surface,
                            );
                            let size = galley.size() + Vec2::new(16.0, 6.0);
                            let (r, _) = ui.allocate_exact_size(size, Sense::hover());
                            ui.painter().rect_filled(r, CornerRadius::same(2), tok.ink);
                            ui.painter().galley(
                                Pos2::new(r.min.x + 8.0, r.center().y - galley.size().y / 2.0),
                                galley,
                                tok.surface,
                            );
                        });
                    });
                });
            });

        // --- 4. SECCION DE CONSUMO (#usage) ---
        egui::TopBottomPanel::bottom("usage_bar")
            .exact_height(44.0)
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().rect_filled(rect, 0.0, tok.surface_2);
                ui.painter().line_segment(
                    [Pos2::new(rect.min.x, rect.min.y + 1.0), Pos2::new(rect.max.x, rect.min.y + 1.0)],
                    Stroke::new(2.0_f32, tok.ink),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(14.0, 5.0))), |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        paint_section_lbl(ui, i18n::t(self.lang, "secUsage"), &tok);

                        if let Some(ref rep) = self.usage {
                            if rep.rows.is_empty() {
                                paint_usage_card_wait(ui, i18n::t(self.lang, "noUsage"), &tok);
                            } else {
                                for row in &rep.rows {
                                    paint_usage_card(ui, row, self.lang, &tok);
                                }
                            }
                        } else if self.usage_busy {
                            paint_usage_card_wait(ui, i18n::t(self.lang, "checking"), &tok);
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let at_txt = if self.usage_busy {
                                i18n::t(self.lang, "checking").to_string()
                            } else if let Some(ref rep) = self.usage {
                                i18n::t_at(self.lang, &rep.hhmm)
                            } else {
                                "—".to_string()
                            };
                            let galley = ui.painter().layout_no_wrap(
                                at_txt,
                                FontId::monospace(10.0),
                                tok.muted,
                            );
                            let (r, _) =
                                ui.allocate_exact_size(galley.size() + Vec2::new(14.0, 8.0), Sense::hover());
                            ui.painter().rect_stroke(
                                r,
                                CornerRadius::same(3),
                                Stroke::new(1.0_f32, tok.muted),
                                StrokeKind::Inside,
                            );
                            ui.painter().galley(
                                Pos2::new(r.min.x + 7.0, r.center().y - galley.size().y / 2.0),
                                galley,
                                tok.muted,
                            );

                            if retro_icon_button(
                                ui,
                                VectorIcon::Refresh,
                                &tok,
                                i18n::t(self.lang, "usageRefresh"),
                            )
                            .clicked()
                            {
                                self.trigger_usage(ctx);
                            }
                        });
                    });
                });
            });

        // --- 3a. PANEL LATERAL DE SESIONES (colapsable) ---
        if self.sidebar_open {
            let mut sb_focus: Option<usize> = None;
            let mut sb_close: Option<usize> = None;
            let mut sb_switch: Option<String> = None;
            let mut sb_remove_recent: Option<String> = None;
            let mut sb_pick_mem = false;
            let mut sb_edit_mem = false;
            let mut sb_inject_mem = false;
            let active_mem = self.active_memory_path();

            egui::SidePanel::left("sessions_sidebar")
                .exact_width(228.0)
                .resizable(false)
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let rect = ui.max_rect();
                    ui.painter().rect_filled(rect, 0.0, tok.surface_2);
                    ui.painter().line_segment(
                        [Pos2::new(rect.max.x - 1.0, rect.min.y), Pos2::new(rect.max.x - 1.0, rect.max.y)],
                        Stroke::new(2.0_f32, tok.ink),
                    );

                    ui.allocate_new_ui(
                        egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(10.0, 10.0))),
                        |ui| {
                            paint_section_lbl(ui, i18n::t(self.lang, "secSessions"), &tok);
                            ui.add_space(10.0);

                            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                                // --- ACTIVAS AHORA ---
                                ui.label(
                                    egui::RichText::new(i18n::t(self.lang, "activeNow"))
                                        .monospace()
                                        .size(10.0)
                                        .strong()
                                        .color(tok.muted),
                                );
                                ui.add_space(4.0);

                                if self.wins.is_empty() {
                                    ui.label(
                                        egui::RichText::new(i18n::t(self.lang, "noActive"))
                                            .monospace()
                                            .size(10.5)
                                            .color(tok.muted),
                                    );
                                } else {
                                    for w in &self.wins {
                                        let is_act = self.active_win == Some(w.id);
                                        let needs_attn = w
                                            .term
                                            .as_ref()
                                            .map(|t| t.needs_attention)
                                            .unwrap_or(false);
                                        let (r, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width() - 4.0, 28.0),
                                            Sense::click(),
                                        );
                                        let bg = if is_act {
                                            tok.accent
                                        } else if resp.hovered() {
                                            tok.surface
                                        } else {
                                            theme::with_alpha(tok.surface, 200)
                                        };
                                        ui.painter().rect_filled(r.translate(Vec2::splat(2.0)), CornerRadius::same(4), tok.shadow);
                                        ui.painter().rect_filled(r, CornerRadius::same(4), bg);
                                        ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.5_f32, tok.ink), StrokeKind::Inside);

                                        let led_col = if !w.alive {
                                            tok.surface
                                        } else if needs_attn || w.install {
                                            tok.warn
                                        } else {
                                            tok.accent_strong
                                        };
                                        let led_c = Pos2::new(r.min.x + 11.0, r.center().y);
                                        ui.painter().circle_filled(led_c, 3.5, led_col);
                                        ui.painter().circle_stroke(led_c, 3.8, Stroke::new(1.2_f32, tok.ink));

                                        let close_r = Rect::from_min_size(
                                            Pos2::new(r.max.x - 22.0, r.center().y - 9.0),
                                            Vec2::splat(18.0),
                                        );
                                        let close_resp = ui.interact(
                                            close_r,
                                            ui.id().with(("sb_close", w.id)),
                                            Sense::click(),
                                        );
                                        if close_resp.hovered() {
                                            ui.painter().rect_filled(close_r, CornerRadius::same(2), tok.bad);
                                            paint_vector_icon(ui.painter(), close_r.center(), VectorIcon::CloseX, Color32::WHITE);
                                        } else {
                                            paint_vector_icon(ui.painter(), close_r.center(), VectorIcon::CloseX, tok.muted);
                                        }

                                        let title_clip = ui.painter().with_clip_rect(
                                            Rect::from_min_max(Pos2::new(r.min.x + 20.0, r.min.y), Pos2::new(close_r.min.x - 4.0, r.max.y)),
                                        );
                                        let label = if needs_attn {
                                            format!("{} · {}", w.agent.title, i18n::t(self.lang, "activityDone"))
                                        } else {
                                            format!("{} #{}", w.agent.title, w.id)
                                        };
                                        title_clip.text(
                                            Pos2::new(r.min.x + 20.0, r.center().y),
                                            Align2::LEFT_CENTER,
                                            label,
                                            FontId::monospace(11.0),
                                            if w.alive { tok.ink } else { tok.muted },
                                        );

                                        if close_resp.clicked() {
                                            sb_close = Some(w.id);
                                        } else if resp.clicked() {
                                            sb_focus = Some(w.id);
                                        }
                                        ui.add_space(5.0);
                                    }
                                }

                                ui.add_space(12.0);
                                // --- ULTIMAS SESIONES (WORKSPACES) ---
                                ui.label(
                                    egui::RichText::new(i18n::t(self.lang, "recentSessions"))
                                        .monospace()
                                        .size(10.0)
                                        .strong()
                                        .color(tok.muted),
                                );
                                ui.add_space(4.0);

                                if self.recent_folders.is_empty() {
                                    ui.label(
                                        egui::RichText::new(i18n::t(self.lang, "noRecent"))
                                            .monospace()
                                            .size(10.5)
                                            .color(tok.muted),
                                    );
                                } else {
                                    for folder_path in &self.recent_folders {
                                        let is_curr = folder_path == &self.folder;
                                        let short_name = Path::new(folder_path)
                                            .file_name()
                                            .map(|n| n.to_string_lossy().into_owned())
                                            .filter(|s| !s.is_empty())
                                            .unwrap_or_else(|| folder_path.clone());

                                        let saved = self.workspaces_cache.get(folder_path);
                                        let agent_summary = saved
                                            .map(|s| {
                                                let names: Vec<String> = s
                                                    .wins
                                                    .iter()
                                                    .map(|w| w.agent_id.to_uppercase())
                                                    .collect();
                                                if names.is_empty() {
                                                    i18n::t_consoles(self.lang, 0)
                                                } else {
                                                    names.join(" · ")
                                                }
                                            })
                                            .unwrap_or_else(|| i18n::t_consoles(self.lang, 0));
                                        let when = saved
                                            .and_then(|s| s.updated_at.as_deref())
                                            .unwrap_or("");

                                        let (r, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width() - 4.0, 48.0),
                                            Sense::click(),
                                        );
                                        let bg = if is_curr {
                                            tok.accent
                                        } else if resp.hovered() {
                                            tok.surface
                                        } else {
                                            theme::with_alpha(tok.surface, 200)
                                        };
                                        ui.painter().rect_filled(r.translate(Vec2::splat(2.0)), CornerRadius::same(4), tok.shadow);
                                        ui.painter().rect_filled(r, CornerRadius::same(4), bg);
                                        ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.5_f32, tok.ink), StrokeKind::Inside);

                                        // Boton quitar (solo en no-actuales)
                                        let mut rm_clicked = false;
                                        let right_lim = if !is_curr {
                                            let rm_r = Rect::from_min_size(
                                                Pos2::new(r.max.x - 20.0, r.min.y + 4.0),
                                                Vec2::splat(16.0),
                                            );
                                            let rm_resp = ui.interact(
                                                rm_r,
                                                ui.id().with(("sb_rm", folder_path)),
                                                Sense::click(),
                                            );
                                            if rm_resp.hovered() {
                                                ui.painter().rect_filled(rm_r, CornerRadius::same(2), tok.bad);
                                                paint_vector_icon(ui.painter(), rm_r.center(), VectorIcon::CloseX, Color32::WHITE);
                                            } else if resp.hovered() {
                                                paint_vector_icon(ui.painter(), rm_r.center(), VectorIcon::CloseX, tok.muted);
                                            }
                                            rm_resp.clone().on_hover_text(i18n::t(self.lang, "removeRecent"));
                                            rm_clicked = rm_resp.clicked();
                                            rm_r.min.x - 4.0
                                        } else {
                                            r.max.x - 8.0
                                        };

                                        // Fila 1: nombre de carpeta
                                        let clip1 = ui.painter().with_clip_rect(
                                            Rect::from_min_max(Pos2::new(r.min.x + 8.0, r.min.y + 3.0), Pos2::new(right_lim, r.min.y + 20.0)),
                                        );
                                        clip1.text(
                                            Pos2::new(r.min.x + 8.0, r.min.y + 11.0),
                                            Align2::LEFT_CENTER,
                                            &short_name,
                                            FontId::monospace(11.5),
                                            tok.ink,
                                        );

                                        // Fila 2: agentes guardados
                                        let clip2 = ui.painter().with_clip_rect(
                                            Rect::from_min_max(Pos2::new(r.min.x + 8.0, r.min.y + 19.0), Pos2::new(r.max.x - 8.0, r.min.y + 33.0)),
                                        );
                                        clip2.text(
                                            Pos2::new(r.min.x + 8.0, r.min.y + 26.0),
                                            Align2::LEFT_CENTER,
                                            &agent_summary,
                                            FontId::monospace(9.5),
                                            tok.accent_strong,
                                        );

                                        // Fila 3: fecha/hora o ruta corta
                                        let sub_txt = if !when.is_empty() { when } else { folder_path.as_str() };
                                        let clip3 = ui.painter().with_clip_rect(
                                            Rect::from_min_max(Pos2::new(r.min.x + 8.0, r.min.y + 33.0), Pos2::new(r.max.x - 8.0, r.max.y - 2.0)),
                                        );
                                        clip3.text(
                                            Pos2::new(r.min.x + 8.0, r.min.y + 40.0),
                                            Align2::LEFT_CENTER,
                                            sub_txt,
                                            FontId::monospace(9.0),
                                            tok.muted,
                                        );

                                        resp.clone().on_hover_text(format!("{}\n{}", folder_path, agent_summary));
                                        if rm_clicked {
                                            sb_remove_recent = Some(folder_path.clone());
                                        } else if resp.clicked() && !is_curr {
                                            sb_switch = Some(folder_path.clone());
                                        }
                                        ui.add_space(6.0);
                                    }
                                }

                                // --- MEMORIA (.MD) ---
                                ui.add_space(12.0);
                                ui.label(
                                    egui::RichText::new(i18n::t(self.lang, "secMemory"))
                                        .monospace()
                                        .size(10.0)
                                        .strong()
                                        .color(tok.muted),
                                );
                                ui.add_space(4.0);

                                let mem_name = active_mem
                                    .as_deref()
                                    .and_then(|p| Path::new(p).file_name())
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| i18n::t(self.lang, "noMemory").to_string());
                                let (mr, mresp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width() - 4.0, 26.0),
                                    Sense::click(),
                                );
                                ui.painter().rect_filled(mr, CornerRadius::same(4), tok.surface);
                                ui.painter().rect_stroke(mr, CornerRadius::same(4), Stroke::new(1.5_f32, tok.ink), StrokeKind::Inside);
                                let mclip = ui.painter().with_clip_rect(mr.shrink2(Vec2::new(6.0, 0.0)));
                                mclip.text(
                                    Pos2::new(mr.min.x + 7.0, mr.center().y),
                                    Align2::LEFT_CENTER,
                                    &mem_name,
                                    FontId::monospace(10.5),
                                    if active_mem.is_some() { tok.ink } else { tok.muted },
                                );
                                if let Some(ref full) = active_mem {
                                    mresp.clone().on_hover_text(full);
                                }
                                if mresp.clicked() {
                                    sb_edit_mem = true;
                                }

                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::splat(5.0);
                                    if retro_button(ui, i18n::t(self.lang, "memoryPick"), &tok, false, false, None).clicked() {
                                        sb_pick_mem = true;
                                    }
                                    if retro_button(ui, i18n::t(self.lang, "memoryEdit"), &tok, false, false, None).clicked() {
                                        sb_edit_mem = true;
                                    }
                                    if active_mem.is_some()
                                        && retro_button(
                                            ui,
                                            i18n::t(self.lang, "memoryInject"),
                                            &tok,
                                            false,
                                            true,
                                            Some(i18n::t(self.lang, "memoryInjectAllTip")),
                                        )
                                        .clicked()
                                    {
                                        sb_inject_mem = true;
                                    }
                                });
                            });
                        },
                    );
                });

            if let Some(wid) = sb_focus {
                self.focus_win(wid);
            }
            if let Some(wid) = sb_close {
                self.close_win(wid);
            }
            if let Some(f) = sb_remove_recent {
                self.recent_folders.retain(|x| x != &f);
                self.workspaces_cache.remove(&f);
                config::remove_recent_folder(&f);
            }
            if let Some(f) = sb_switch {
                self.switch_workspace(f, ctx);
            }
            if sb_pick_mem {
                self.pick_memory_file();
            }
            if sb_edit_mem {
                self.open_memory_modal();
            }
            if sb_inject_mem {
                self.inject_memory_into(None);
            }
        }

        // --- 3. ESCRITORIO (#desk) ---
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let desk = ui.max_rect();
                self.last_desk_rect = desk;

                // Fondo halftone/dither
                paint_halftone_desk(ui.painter(), desk, tok.surface, tok.grid);

                if self.wins.is_empty() {
                    paint_hint_card(ui.painter(), desk, i18n::t(self.lang, "hint"), &tok, time);
                }

                // Procesar arrastre global (mover ventana, redimensionar, divisor)
                self.handle_active_drag(ctx, desk);

                // Pintar y actualizar todas las ventanas de consola
                let mut to_close: Option<usize> = None;
                let mut to_focus: Option<usize> = None;
                let mut dbl_clicked: Option<usize> = None;
                let mut open_picker_req: Option<(usize, Pos2)> = None;
                let mut to_inject_mem: Option<usize> = None;
                let has_mem_file = self.active_memory_path().is_some();

                let win_count = self.wins.len();
                for idx in 0..win_count {
                    let is_active = self.active_win == Some(self.wins[idx].id);
                    let is_snapped = self.wins[idx].zone.is_some();
                    let win_rect = if let Some(zi) = self.wins[idx].zone {
                        if let Some(&z) = self.zones.get(zi) {
                            layout::zone_rect(z, desk)
                        } else {
                            self.wins[idx].float_rect.translate(desk.min.to_vec2())
                        }
                    } else {
                        self.wins[idx].float_rect.translate(desk.min.to_vec2())
                    };

                    let win_id = self.wins[idx].id;
                    let is_dragging = matches!(
                        self.drag,
                        Some(DragState::MoveWin { win_id: id, .. }) if id == win_id
                    );

                    // Sombra dura retro
                    let sh_off = if is_dragging {
                        10.0
                    } else if is_snapped {
                        if is_active { 4.0 } else { 3.0 }
                    } else if is_active {
                        8.0
                    } else {
                        6.0
                    };
                    let rounding = CornerRadius::same(if is_snapped { 5 } else { 7 });
                    ui.painter().rect_filled(
                        win_rect.translate(Vec2::splat(sh_off)),
                        rounding,
                        tok.shadow,
                    );
                    ui.painter().rect_filled(win_rect, rounding, tok.surface);

                    // Barra de titulo (28 px)
                    let bar_h = 28.0;
                    let bar_rect = Rect::from_min_size(win_rect.min, Vec2::new(win_rect.width(), bar_h));
                    let body_rect = Rect::from_min_max(
                        Pos2::new(win_rect.min.x + 2.0, bar_rect.max.y),
                        Pos2::new(win_rect.max.x - 2.0, win_rect.max.y - 2.0),
                    );

                    let bar_bg = if !self.wins[idx].alive {
                        tok.dim
                    } else if self.wins[idx].install {
                        tok.install
                    } else if is_active {
                        tok.accent
                    } else {
                        tok.surface_2
                    };
                    ui.painter().rect_filled(bar_rect, CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, bar_bg);
                    paint_scanlines(ui.painter(), bar_rect, theme::with_alpha(tok.ink, 32), 4.0, 1.0);
                    ui.painter().line_segment(
                        [Pos2::new(bar_rect.min.x, bar_rect.max.y), Pos2::new(bar_rect.max.x, bar_rect.max.y)],
                        Stroke::new(2.0_f32, tok.ink),
                    );

                    // Botones de la barra (X, Snap y opcional MEM)
                    let x_rect = Rect::from_min_size(
                        Pos2::new(bar_rect.max.x - 28.0, bar_rect.min.y + 4.0),
                        Vec2::new(22.0, 20.0),
                    );
                    let snap_rect = Rect::from_min_size(
                        Pos2::new(x_rect.min.x - 28.0, bar_rect.min.y + 4.0),
                        Vec2::new(24.0, 20.0),
                    );
                    let mem_btn_rect = if has_mem_file && self.wins[idx].alive && !self.wins[idx].install {
                        Some(Rect::from_min_size(
                            Pos2::new(snap_rect.min.x - 36.0, bar_rect.min.y + 4.0),
                            Vec2::new(32.0, 20.0),
                        ))
                    } else {
                        None
                    };

                    let x_resp = ui.interact(x_rect, ui.id().with(("win_x", win_id)), Sense::click());
                    let snap_resp = ui.interact(snap_rect, ui.id().with(("win_snap", win_id)), Sense::click());
                    if let Some(mr) = mem_btn_rect {
                        let m_resp = ui.interact(mr, ui.id().with(("win_mem", win_id)), Sense::click());
                        let dr = if m_resp.hovered() { mr.translate(Vec2::splat(-1.0)) } else { mr };
                        ui.painter().rect_filled(dr.translate(Vec2::splat(2.0)), CornerRadius::same(3), tok.shadow);
                        ui.painter().rect_filled(dr, CornerRadius::same(3), if m_resp.hovered() { tok.install } else { tok.surface });
                        ui.painter().rect_stroke(dr, CornerRadius::same(3), Stroke::new(1.5_f32, tok.ink), StrokeKind::Inside);
                        ui.painter().text(
                            dr.center(),
                            Align2::CENTER_CENTER,
                            i18n::t(self.lang, "memoryBtn"),
                            FontId::monospace(9.5),
                            tok.ink,
                        );
                        m_resp.clone().on_hover_text(i18n::t(self.lang, "memoryInjectTip"));
                        if m_resp.clicked() {
                            to_inject_mem = Some(win_id);
                        }
                    }

                    // Area arrastrable de la barra (excluyendo botones)
                    let drag_right = mem_btn_rect.map(|r| r.min.x).unwrap_or(snap_rect.min.x) - 4.0;
                    let drag_bar_rect = Rect::from_min_max(bar_rect.min, Pos2::new(drag_right, bar_rect.max.y));
                    let bar_resp = ui.interact(drag_bar_rect, ui.id().with(("win_bar", win_id)), Sense::click_and_drag());

                    if bar_resp.double_clicked() {
                        dbl_clicked = Some(win_id);
                    } else if bar_resp.drag_started() {
                        to_focus = Some(win_id);
                        if let Some(pos) = bar_resp.interact_pointer_pos() {
                            // Si estaba acoplada, copiar su rect actual a float_rect para arrastrar suave
                            self.wins[idx].float_rect = win_rect.translate(-desk.min.to_vec2());
                            self.drag = Some(DragState::MoveWin {
                                win_id,
                                offset: pos - win_rect.min,
                                snap_target: None,
                            });
                        }
                    } else if bar_resp.clicked() {
                        to_focus = Some(win_id);
                    }

                    // Pintar placa del titulo + LED
                    let title_txt = if self.wins[idx].install {
                        i18n::t_install_win(self.lang, &self.wins[idx].agent.title)
                    } else {
                        self.wins[idx].agent.title.clone()
                    };
                    let title_col = if self.wins[idx].alive { tok.ink } else { tok.muted };
                    let t_galley = ui.painter().layout_no_wrap(title_txt, FontId::monospace(11.5), title_col);
                    let plaque_w = t_galley.size().x + 28.0;
                    let plaque_rect = Rect::from_min_size(
                        Pos2::new(bar_rect.min.x + 8.0, bar_rect.min.y + 4.0),
                        Vec2::new(plaque_w, 20.0),
                    );
                    ui.painter().rect_filled(plaque_rect.translate(Vec2::splat(2.0)), CornerRadius::same(3), tok.shadow);
                    ui.painter().rect_filled(plaque_rect, CornerRadius::same(3), tok.surface);
                    ui.painter().rect_stroke(plaque_rect, CornerRadius::same(3), Stroke::new(1.5_f32, tok.ink), StrokeKind::Inside);

                    let led_center = Pos2::new(plaque_rect.min.x + 11.0, plaque_rect.center().y);
                    let led_col = if !self.wins[idx].alive {
                        tok.surface
                    } else if self.wins[idx].install {
                        tok.warn
                    } else {
                        tok.accent_strong
                    };
                    let led_r = if self.wins[idx].alive && (is_active || self.wins[idx].install) {
                        let speed = if self.wins[idx].install { 6.0 } else { 2.0 };
                        3.5 + 0.7 * (time * speed).sin() as f32
                    } else {
                        3.5
                    };
                    ui.painter().circle_filled(led_center, led_r, led_col);
                    ui.painter().circle_stroke(led_center, 3.8, Stroke::new(1.3_f32, tok.ink));
                    ui.painter().galley(
                        Pos2::new(plaque_rect.min.x + 20.0, plaque_rect.center().y - t_galley.size().y / 2.0),
                        t_galley,
                        title_col,
                    );

                    // Subtitulo (pid · exe) + badge LISTO si la consola en segundo plano termino
                    let needs_attn = self.wins[idx]
                        .term
                        .as_ref()
                        .map(|t| t.needs_attention)
                        .unwrap_or(false);
                    let mut sub_right = mem_btn_rect.map(|r| r.min.x).unwrap_or(snap_rect.min.x) - 8.0;
                    if needs_attn {
                        let b_galley = ui.painter().layout_no_wrap(
                            i18n::t(self.lang, "activityDone").to_string(),
                            FontId::monospace(9.5),
                            tok.ink,
                        );
                        let bw = b_galley.size().x + 12.0;
                        let br = Rect::from_min_size(
                            Pos2::new(sub_right - bw, bar_rect.min.y + 5.0),
                            Vec2::new(bw, 18.0),
                        );
                        ui.painter().rect_filled(br, CornerRadius::same(3), tok.warn);
                        ui.painter().rect_stroke(br, CornerRadius::same(3), Stroke::new(1.5_f32, tok.ink), StrokeKind::Inside);
                        ui.painter().galley(br.center() - b_galley.size() / 2.0, b_galley, tok.ink);
                        sub_right = br.min.x - 6.0;
                    }
                    let sub_left = plaque_rect.max.x + 8.0;
                    if sub_right > sub_left + 30.0 {
                        let sub_rect = Rect::from_min_max(
                            Pos2::new(sub_left, bar_rect.min.y + 5.0),
                            Pos2::new(sub_right, bar_rect.max.y - 5.0),
                        );
                        ui.painter().rect_filled(sub_rect, CornerRadius::same(3), theme::with_alpha(tok.surface, 205));
                        let clipped = ui.painter().with_clip_rect(sub_rect.shrink2(Vec2::new(6.0, 0.0)));
                        clipped.text(
                            Pos2::new(sub_rect.min.x + 6.0, sub_rect.center().y),
                            Align2::LEFT_CENTER,
                            &self.wins[idx].sub_label,
                            FontId::monospace(10.0),
                            theme::with_alpha(tok.ink, 200),
                        );
                    }

                    // Pintar botones Snap y Close (iconos vectoriales nitidos)
                    paint_win_btn(ui.painter(), snap_rect, VectorIcon::SnapGrid, snap_resp.hovered(), tok.accent, tok.ink, &tok);
                    paint_win_btn(ui.painter(), x_rect, VectorIcon::CloseX, x_resp.hovered(), tok.bad, Color32::WHITE, &tok);
                    snap_resp.clone().on_hover_text(i18n::t(self.lang, "snapWin"));
                    x_resp.clone().on_hover_text(i18n::t(self.lang, "closeWin"));

                    if snap_resp.clicked() {
                        open_picker_req = Some((win_id, Pos2::new(snap_rect.min.x - 60.0, snap_rect.max.y + 6.0)));
                    }
                    if x_resp.clicked() {
                        to_close = Some(win_id);
                    }

                    // Cuerpo: terminal nativo
                    let allow_keys = is_active
                        && self.drag.is_none()
                        && !self.agent_modal_open
                        && !self.memory_modal_open
                        && self.pending_install.is_none()
                        && !ctx.wants_keyboard_input();
                    let term_clicked = if let Some(ref mut term) = self.wins[idx].term {
                        term.ui(ui, body_rect, &ttheme, &tok, self.lang, allow_keys, time)
                    } else {
                        ui.painter().rect_filled(body_rect, 0.0, ttheme.bg);
                        if let Some(ref err) = self.wins[idx].spawn_error {
                            ui.painter().text(
                                body_rect.min + Vec2::new(10.0, 10.0),
                                Align2::LEFT_TOP,
                                err,
                                FontId::monospace(12.5),
                                tok.bad,
                            );
                        }
                        ui.interact(body_rect, ui.id().with(("win_body", win_id)), Sense::click())
                            .clicked()
                    };
                    if term_clicked {
                        to_focus = Some(win_id);
                    }

                    // Esquina de redimensionado (win-grip)
                    let grip_rect = Rect::from_min_size(
                        Pos2::new(win_rect.max.x - 17.0, win_rect.max.y - 17.0),
                        Vec2::new(17.0, 17.0),
                    );
                    let grip_resp = ui.interact(grip_rect, ui.id().with(("win_grip", win_id)), Sense::drag());
                    if grip_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::ResizeNwSe);
                    }
                    if grip_resp.drag_started() {
                        to_focus = Some(win_id);
                        self.wins[idx].zone = None;
                        self.wins[idx].float_rect = win_rect.translate(-desk.min.to_vec2());
                        if let Some(pos) = grip_resp.interact_pointer_pos() {
                            self.drag = Some(DragState::ResizeWin {
                                win_id,
                                start_pos: pos,
                                start_size: win_rect.size(),
                            });
                        }
                    }
                    paint_resize_grip(ui.painter(), grip_rect, grip_resp.hovered(), &tok);

                    // Borde exterior de la ventana
                    ui.painter().rect_stroke(win_rect, rounding, Stroke::new(2.0_f32, tok.ink), StrokeKind::Inside);
                }

                // Divisores compartidos entre zonas acopladas
                let used: HashSet<usize> = self.wins.iter().filter_map(|w| w.zone).collect();
                let dividers = layout::compute_dividers(&self.zones, &used, desk);
                for (di, div) in dividers.into_iter().enumerate() {
                    let resp = ui.interact(div.rect, ui.id().with(("div", di)), Sense::drag());
                    if resp.hovered() || resp.dragged() {
                        ctx.set_cursor_icon(if div.vertical {
                            CursorIcon::ResizeHorizontal
                        } else {
                            CursorIcon::ResizeVertical
                        });
                        ui.painter().rect_filled(div.rect, 0.0, theme::with_alpha(tok.accent_strong, 170));
                    }
                    if resp.drag_started() {
                        self.drag = Some(DragState::Divider {
                            vertical: div.vertical,
                            before: div.before,
                            after: div.after,
                        });
                    }
                }

                // Preview de acople al arrastrar cerca de los bordes
                if let Some(DragState::MoveWin {
                    snap_target: Some((preset, zidx)),
                    ..
                }) = &self.drag
                {
                    if let Some(&z) = preset.zones().get(*zidx) {
                        let prect = layout::zone_rect(z, desk);
                        ui.painter().rect_filled(prect, CornerRadius::same(7), tok.preview);
                        ui.painter().rect_stroke(prect, CornerRadius::same(7), Stroke::new(3.0_f32, tok.ink), StrokeKind::Inside);
                    }
                }

                if let Some(wid) = to_focus {
                    self.focus_win(wid);
                }
                if let Some(wid) = dbl_clicked {
                    let is_full = self.zones.len() == 1
                        && self.wins.iter().find(|w| w.id == wid).and_then(|w| w.zone) == Some(0);
                    if is_full {
                        self.auto_grid = true;
                        self.regrid();
                        self.say(i18n::t(self.lang, "restored"), false);
                    } else {
                        self.set_layout(LayoutPreset::Full, wid, 0);
                    }
                }
                if let Some((wid, pos)) = open_picker_req {
                    if self.picker_for_win.map(|(id, _)| id) == Some(wid) {
                        self.picker_for_win = None;
                    } else {
                        self.picker_for_win = Some((wid, pos));
                    }
                }
                if let Some(wid) = to_inject_mem {
                    self.focus_win(wid);
                    self.inject_memory_into(Some(wid));
                }
                if let Some(wid) = to_close {
                    self.close_win(wid);
                }
            });

        // Selector de plantillas (snap picker) flotante
        if let Some((wid, pos)) = self.picker_for_win {
            self.show_snap_picker(ctx, wid, pos, &tok);
        }

        // Modal para agregar/editar agentes propios
        if self.agent_modal_open {
            self.show_agent_modal(ctx, &tok);
        }

        // Modal editor de memoria .md
        if self.memory_modal_open {
            self.show_memory_modal(ctx, &tok);
        }

        // Modal de confirmacion para instalar un agente
        if self.pending_install.is_some() {
            self.show_install_modal(ctx, &tok);
        }

        // Mantener animacion suave del cursor parpadeante y LED
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

impl AiDeckApp {
    fn handle_active_drag(&mut self, ctx: &egui::Context, desk: Rect) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        let pointer = ctx.input(|i| i.pointer.interact_pos());
        let released = ctx.input(|i| !i.pointer.primary_down());

        match drag {
            DragState::MoveWin {
                win_id,
                offset,
                mut snap_target,
            } => {
                if let Some(pos) = pointer {
                    snap_target = layout::edge_target(pos, desk);
                    if let Some(w) = self.wins.iter_mut().find(|w| w.id == win_id) {
                        let nx = (pos.x - desk.min.x - offset.x).clamp(-20.0, (desk.width() - 60.0).max(0.0));
                        let ny = (pos.y - desk.min.y - offset.y).clamp(0.0, (desk.height() - 30.0).max(0.0));
                        w.float_rect = Rect::from_min_size(Pos2::new(nx, ny), w.float_rect.size());
                        // Mientras se arrastra, mostrar flotante
                        if w.zone.is_some() {
                            w.zone = None;
                            self.auto_grid = false;
                        }
                    }
                }
                if released {
                    if let Some((preset, zidx)) = snap_target {
                        self.set_layout(preset, win_id, zidx);
                    } else {
                        self.mark_layout_dirty();
                    }
                } else {
                    self.drag = Some(DragState::MoveWin {
                        win_id,
                        offset,
                        snap_target,
                    });
                }
            }
            DragState::ResizeWin {
                win_id,
                start_pos,
                start_size,
            } => {
                if let Some(pos) = pointer {
                    if let Some(w) = self.wins.iter_mut().find(|w| w.id == win_id) {
                        let nw = (start_size.x + pos.x - start_pos.x)
                            .clamp(280.0, (desk.width() - w.float_rect.min.x).max(280.0));
                        let nh = (start_size.y + pos.y - start_pos.y)
                            .clamp(160.0, (desk.height() - w.float_rect.min.y).max(160.0));
                        w.float_rect = Rect::from_min_size(w.float_rect.min, Vec2::new(nw, nh));
                    }
                }
                if released {
                    self.mark_layout_dirty();
                } else {
                    self.drag = Some(DragState::ResizeWin {
                        win_id,
                        start_pos,
                        start_size,
                    });
                }
            }
            DragState::Divider {
                vertical,
                before,
                after,
            } => {
                if let Some(pos) = pointer {
                    let key = if vertical { 0 } else { 1 };
                    let size = if vertical { 2 } else { 3 };
                    let f = if vertical {
                        (pos.x - desk.min.x) / desk.width().max(1.0)
                    } else {
                        (pos.y - desk.min.y) / desk.height().max(1.0)
                    };
                    let lo = before
                        .iter()
                        .filter_map(|&i| self.zones.get(i))
                        .map(|z| z[key])
                        .fold(0.0f32, f32::max)
                        + 0.12;
                    let hi = after
                        .iter()
                        .filter_map(|&i| self.zones.get(i))
                        .map(|z| z[key] + z[size])
                        .fold(1.0f32, f32::min)
                        - 0.12;
                    if lo < hi {
                        let nf = f.clamp(lo, hi);
                        for &i in &before {
                            if let Some(z) = self.zones.get_mut(i) {
                                z[size] = nf - z[key];
                            }
                        }
                        for &i in &after {
                            if let Some(z) = self.zones.get_mut(i) {
                                z[size] += z[key] - nf;
                                z[key] = nf;
                            }
                        }
                    }
                }
                if released {
                    self.mark_layout_dirty();
                } else {
                    self.drag = Some(DragState::Divider {
                        vertical,
                        before,
                        after,
                    });
                }
            }
        }
    }

    fn show_palette_popup(&mut self, ctx: &egui::Context, pos: Pos2, tok: &UiTokens) {
        let area_resp = egui::Area::new(egui::Id::new("palette_popup"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let frame_rect = ui.available_rect_before_wrap();
                let _ = frame_rect;
                egui::Frame::NONE
                    .fill(tok.surface)
                    .stroke(Stroke::new(2.0_f32, tok.ink))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.set_min_width(145.0);
                        for &pal in &ALL_PALETTES {
                            let [light_sw, dark_sw] = pal.swatches();
                            let active = pal == self.palette;
                            let name = i18n::t(self.lang, pal.label_key());
                            let label = name.to_string();
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(140.0, 26.0), Sense::click());
                            if resp.hovered() {
                                ui.painter().rect_filled(r, CornerRadius::same(4), tok.accent);
                                ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.5_f32, tok.ink), StrokeKind::Inside);
                            } else if active {
                                ui.painter().rect_filled(r, CornerRadius::same(4), tok.surface_2);
                                ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.5_f32, tok.ink), StrokeKind::Inside);
                            }
                            let sw1 = Rect::from_min_size(Pos2::new(r.min.x + 8.0, r.center().y - 6.0), Vec2::splat(12.0));
                            let sw2 = Rect::from_min_size(Pos2::new(r.min.x + 25.0, r.center().y - 6.0), Vec2::splat(12.0));
                            ui.painter().rect_filled(sw1, CornerRadius::same(2), light_sw);
                            ui.painter().rect_stroke(sw1, CornerRadius::same(2), Stroke::new(1.5_f32, tok.ink), StrokeKind::Inside);
                            ui.painter().rect_filled(sw2, CornerRadius::same(2), dark_sw);
                            ui.painter().rect_stroke(sw2, CornerRadius::same(2), Stroke::new(1.5_f32, tok.ink), StrokeKind::Inside);
                            ui.painter().text(
                                Pos2::new(r.min.x + 44.0, r.center().y),
                                Align2::LEFT_CENTER,
                                label,
                                FontId::monospace(12.0),
                                tok.ink,
                            );
                            if active {
                                ui.painter().circle_filled(
                                    Pos2::new(r.max.x - 12.0, r.center().y),
                                    3.5,
                                    tok.accent_strong,
                                );
                            }
                            if resp.clicked() {
                                self.palette = pal;
                                self.palette_open = false;
                                self.save_prefs();
                                self.say(i18n::t(self.lang, pal.label_key()), false);
                            }
                        }
                    });
            });

        if ctx.input(|i| i.pointer.any_click())
            && !area_resp.response.contains_pointer()
            && ctx.input(|i| i.pointer.interact_pos()).map(|p| p.y > 46.0).unwrap_or(false)
        {
            self.palette_open = false;
        }
    }

    fn show_snap_picker(&mut self, ctx: &egui::Context, win_id: usize, pos: Pos2, tok: &UiTokens) {
        let clamped_pos = Pos2::new(
            pos.x.clamp(8.0, (self.last_desk_rect.max.x - 236.0).max(8.0)),
            pos.y.clamp(self.last_desk_rect.min.y + 4.0, (self.last_desk_rect.max.y - 130.0).max(8.0)),
        );
        let mut chosen: Option<(LayoutPreset, usize)> = None;
        let area_resp = egui::Area::new(egui::Id::new("snap_picker"))
            .order(Order::Foreground)
            .fixed_pos(clamped_pos)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(tok.surface)
                    .stroke(Stroke::new(2.0_f32, tok.ink))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.set_width(214.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                            for preset in ALL_PRESETS {
                                let (box_rect, _) =
                                    ui.allocate_exact_size(Vec2::new(64.0, 44.0), Sense::hover());
                                ui.painter().rect_filled(box_rect, CornerRadius::same(3), tok.surface_2);
                                ui.painter().rect_stroke(box_rect, CornerRadius::same(3), Stroke::new(2.0_f32, tok.ink), StrokeKind::Inside);

                                for (zi, z) in preset.zones().into_iter().enumerate() {
                                    let cr = Rect::from_min_size(
                                        Pos2::new(
                                            box_rect.min.x + z[0] * box_rect.width() + 3.0,
                                            box_rect.min.y + z[1] * box_rect.height() + 3.0,
                                        ),
                                        Vec2::new(
                                            (z[2] * box_rect.width() - 6.0).max(6.0),
                                            (z[3] * box_rect.height() - 6.0).max(6.0),
                                        ),
                                    );
                                    let c_resp = ui.interact(
                                        cr,
                                        ui.id().with(("ptpl", preset.i18n_key(), zi)),
                                        Sense::click(),
                                    );
                                    let bg = if c_resp.hovered() {
                                        tok.accent_mid
                                    } else {
                                        tok.surface
                                    };
                                    ui.painter().rect_filled(cr, CornerRadius::same(2), bg);
                                    ui.painter().rect_stroke(cr, CornerRadius::same(2), Stroke::new(1.5_f32, tok.ink), StrokeKind::Inside);
                                    c_resp.clone().on_hover_text(i18n::t(self.lang, preset.i18n_key()));
                                    if c_resp.clicked() {
                                        chosen = Some((preset, zi));
                                    }
                                }
                            }
                        });
                    });
            });

        if let Some((preset, zi)) = chosen {
            self.picker_for_win = None;
            self.set_layout(preset, win_id, zi);
        } else if ctx.input(|i| i.pointer.any_click()) && !area_resp.response.contains_pointer() {
            self.picker_for_win = None;
        }
    }

    fn show_workspaces_popup(&mut self, ctx: &egui::Context, pos: Pos2, width: f32, tok: &UiTokens) {
        let mut picked: Option<String> = None;
        let area_resp = egui::Area::new(egui::Id::new("workspaces_popup"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(tok.surface)
                    .stroke(Stroke::new(2.0_f32, tok.ink))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.set_min_width(width);
                        for f in self.recent_folders.clone() {
                            let active = f == self.folder;
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
                            if resp.hovered() {
                                ui.painter().rect_filled(r, CornerRadius::same(4), tok.accent);
                                ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.5_f32, tok.ink), StrokeKind::Inside);
                            } else if active {
                                ui.painter().rect_filled(r, CornerRadius::same(4), tok.surface_2);
                            }
                            let clipped = ui.painter().with_clip_rect(r.shrink2(Vec2::new(8.0, 0.0)));
                            clipped.text(
                                Pos2::new(r.min.x + 8.0, r.center().y),
                                Align2::LEFT_CENTER,
                                &f,
                                FontId::monospace(11.5),
                                tok.ink,
                            );
                            if resp.clicked() {
                                picked = Some(f);
                            }
                        }
                    });
            });

        if let Some(f) = picked {
            self.workspaces_open = false;
            if f != self.folder {
                self.switch_workspace(f, ctx);
            }
        } else if ctx.input(|i| i.pointer.any_click())
            && !area_resp.response.contains_pointer()
            && ctx.input(|i| i.pointer.interact_pos()).map(|p| p.y > 46.0).unwrap_or(false)
        {
            self.workspaces_open = false;
        }
    }

    fn show_agent_modal(&mut self, ctx: &egui::Context, tok: &UiTokens) {
        let mut open = self.agent_modal_open;
        let mut close_clicked = false;
        let custom_list = config::read_config().agents;
        let mut saved_now = false;
        let mut deleted_id: Option<String> = None;

        egui::Window::new(i18n::t(self.lang, "agentModalTitle"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::NONE
                    .fill(tok.surface)
                    .stroke(Stroke::new(2.0_f32, tok.ink))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(14.0),
            )
            .show(ctx, |ui| {
                ui.set_min_width(420.0);
                if !custom_list.is_empty() {
                    for ca in &custom_list {
                        ui.horizontal(|ui| {
                            let lbl = format!("{} ({})", ca.title.as_deref().unwrap_or(&ca.id), ca.exe);
                            if ui.button(&lbl).clicked() {
                                self.agent_form = AgentForm {
                                    id: ca.id.clone(),
                                    title: ca.title.clone().unwrap_or_default(),
                                    exe: ca.exe.clone(),
                                    tag: ca.tag.clone().unwrap_or_default(),
                                    resume: ca.resume.clone().unwrap_or_default(),
                                    command: ca.command.clone().unwrap_or_default(),
                                };
                            }
                            if ui.small_button(i18n::t(self.lang, "delete")).clicked() {
                                deleted_id = Some(ca.id.clone());
                            }
                        });
                    }
                    ui.separator();
                }

                egui::Grid::new("agent_form_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("ID:");
                    ui.add(egui::TextEdit::singleline(&mut self.agent_form.id).hint_text("codex").desired_width(280.0));
                    ui.end_row();
                    ui.label("Title:");
                    ui.add(egui::TextEdit::singleline(&mut self.agent_form.title).hint_text("CODEX").desired_width(280.0));
                    ui.end_row();
                    ui.label("Exe:");
                    ui.add(egui::TextEdit::singleline(&mut self.agent_form.exe).hint_text("codex").desired_width(280.0));
                    ui.end_row();
                    ui.label("Tag:");
                    ui.add(egui::TextEdit::singleline(&mut self.agent_form.tag).hint_text("OpenAI").desired_width(280.0));
                    ui.end_row();
                    ui.label("Resume:");
                    ui.add(egui::TextEdit::singleline(&mut self.agent_form.resume).hint_text("--continue").desired_width(280.0));
                    ui.end_row();
                    ui.label("Command:");
                    ui.add(egui::TextEdit::singleline(&mut self.agent_form.command).hint_text("{exe} (opcional)").desired_width(280.0));
                    ui.end_row();
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if retro_button(ui, i18n::t(self.lang, "save"), tok, false, false, None).clicked() {
                        let id = self.agent_form.id.trim().to_string();
                        let exe = self.agent_form.exe.trim().to_string();
                        if id.is_empty() || exe.is_empty() {
                            self.say(i18n::t(self.lang, "agentNeedIdExe"), true);
                        } else {
                            let opt = |s: &str| {
                                let t = s.trim();
                                if t.is_empty() { None } else { Some(t.to_string()) }
                            };
                            config::save_custom_agent(CustomAgentConfig {
                                id,
                                title: opt(&self.agent_form.title),
                                exe,
                                tag: opt(&self.agent_form.tag),
                                command: opt(&self.agent_form.command),
                                install: None,
                                note: None,
                                resume: opt(&self.agent_form.resume),
                            });
                            self.agent_form = AgentForm::default();
                            saved_now = true;
                        }
                    }
                    if retro_button(ui, i18n::t(self.lang, "close"), tok, false, false, None).clicked() {
                        close_clicked = true;
                    }
                });
            });

        self.agent_modal_open = open && !close_clicked;
        if let Some(id) = deleted_id {
            config::delete_custom_agent(&id);
            self.say(i18n::t(self.lang, "agentDeleted"), false);
            self.trigger_detect(None, true, ctx);
        }
        if saved_now {
            self.say(i18n::t(self.lang, "agentSaved"), false);
            self.trigger_detect(None, true, ctx);
        }
    }

    fn show_memory_modal(&mut self, ctx: &egui::Context, tok: &UiTokens) {
        let mut open = self.memory_modal_open;
        let mut close_clicked = false;
        let mut pick_clicked = false;
        let mut save_clicked = false;
        let mut inject_clicked = false;

        egui::Window::new(i18n::t(self.lang, "memoryModalTitle"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([640.0, 440.0])
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::NONE
                    .fill(tok.surface)
                    .stroke(Stroke::new(2.0_f32, tok.ink))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(14.0),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&self.memory_editor_path)
                            .monospace()
                            .size(10.5)
                            .color(tok.muted),
                    );
                });
                ui.add_space(6.0);

                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.memory_editor_text)
                                .font(FontId::monospace(12.0))
                                .desired_width(f32::INFINITY)
                                .desired_rows(18),
                        );
                    });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if retro_button(ui, i18n::t(self.lang, "memoryPick"), tok, false, false, None).clicked() {
                        pick_clicked = true;
                    }
                    if retro_button(ui, i18n::t(self.lang, "save"), tok, false, false, None).clicked() {
                        save_clicked = true;
                    }
                    if retro_button(ui, i18n::t(self.lang, "memoryInject"), tok, false, true, None).clicked() {
                        inject_clicked = true;
                    }
                    if retro_button(ui, i18n::t(self.lang, "close"), tok, false, false, None).clicked() {
                        close_clicked = true;
                    }
                });
            });

        self.memory_modal_open = open && !close_clicked;
        if pick_clicked {
            self.pick_memory_file();
        }
        if save_clicked && !self.memory_editor_path.is_empty() {
            if std::fs::write(&self.memory_editor_path, &self.memory_editor_text).is_ok() {
                self.workspace_memories
                    .insert(self.folder.clone(), self.memory_editor_path.clone());
                self.memory_file = Some(self.memory_editor_path.clone());
                config::update_workspace_memory(&self.folder, Some(self.memory_editor_path.clone()));
                self.say(i18n::t(self.lang, "memorySaved"), false);
            }
        }
        if inject_clicked {
            self.memory_modal_open = false;
            self.inject_memory_into(None);
        }
    }

    fn show_install_modal(&mut self, ctx: &egui::Context, tok: &UiTokens) {
        let Some(agent) = self.pending_install.clone() else {
            return;
        };
        let Some(ref inst) = agent.install else {
            self.pending_install = None;
            return;
        };
        let how = {
            let tr = i18n::t(self.lang, &inst.how_key);
            if tr.is_empty() {
                inst.how_key.as_str()
            } else {
                tr
            }
        };
        let (title, body) = i18n::t_install_dialog(self.lang, &agent.title, how, &inst.cmd);
        let mut open = true;
        let mut confirmed = false;
        let mut cancelled = ctx.input(|i| i.key_pressed(Key::Escape));

        egui::Window::new(title.to_uppercase())
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::NONE
                    .fill(tok.surface)
                    .stroke(Stroke::new(2.0_f32, tok.ink))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(16.0),
            )
            .show(ctx, |ui| {
                ui.set_max_width(480.0);
                let intro = body.split(&inst.cmd).next().unwrap_or(&body).trim();
                ui.label(
                    egui::RichText::new(intro)
                        .monospace()
                        .size(12.0)
                        .color(tok.ink),
                );
                ui.add_space(10.0);
                egui::Frame::NONE
                    .fill(tok.surface_2)
                    .stroke(Stroke::new(1.5_f32, tok.ink))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.set_min_width(440.0);
                        ui.label(
                            egui::RichText::new(&inst.cmd)
                                .monospace()
                                .size(11.5)
                                .strong()
                                .color(tok.ink),
                        );
                    });
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if retro_button(
                        ui,
                        &i18n::t(self.lang, "install").to_uppercase(),
                        tok,
                        false,
                        true,
                        None,
                    )
                    .clicked()
                    {
                        confirmed = true;
                    }
                    if retro_button(
                        ui,
                        &i18n::t(self.lang, "cancel").to_uppercase(),
                        tok,
                        false,
                        false,
                        None,
                    )
                    .clicked()
                    {
                        cancelled = true;
                    }
                });
            });

        if confirmed {
            self.pending_install = None;
            self.confirm_install_agent(agent, ctx);
        } else if cancelled || !open {
            self.pending_install = None;
            config::log_info(&format!("confirmacion instalar {}: no", agent.id));
            self.say(i18n::t(self.lang, "installCancelled"), false);
        }
    }
}

/// Carga una fuente monospace del sistema con buen soporte Unicode/box-drawing para las TUI de agentes.
fn install_system_mono_font(ctx: &egui::Context) {
    #[cfg(windows)]
    let candidates = [
        "C:\\Windows\\Fonts\\CascadiaMono.ttf",
        "C:\\Windows\\Fonts\\CascadiaCode.ttf",
        "C:\\Windows\\Fonts\\consola.ttf",
        "C:\\Windows\\Fonts\\lucon.ttf",
    ];
    #[cfg(target_os = "linux")]
    let mut candidates: Vec<String> = vec![
        "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf".into(),
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf".into(),
        "/usr/share/fonts/TTF/LiberationMono-Regular.ttf".into(),
        "/usr/share/fonts/noto/NotoSansMono-Regular.ttf".into(),
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf".into(),
        "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf".into(),
        "/usr/share/fonts/truetype/ubuntu/UbuntuMono-R.ttf".into(),
    ];
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = std::process::Command::new("fc-match")
            .args(["monospace", "-f", "%{file}"])
            .output()
        {
            let fc_path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !fc_path.is_empty() && !candidates.contains(&fc_path) {
                candidates.push(fc_path);
            }
        }
    }
    #[cfg(target_os = "macos")]
    let candidates = [
        "/System/Library/Fonts/Menlo.ttc",
        "/System/Library/Fonts/SFNSMono.ttf",
    ];

    for path in candidates {
        if let Ok(bytes) = std::fs::read(&path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "sys_mono".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .insert(0, "sys_mono".to_owned());
            ctx.set_fonts(fonts);
            config::log_info(&format!("fuente monospace cargada: {}", path));
            return;
        }
    }
}

// ---------- helpers de pintado retro ----------

fn paint_scanlines(painter: &egui::Painter, rect: Rect, color: Color32, step: f32, thick: f32) {
    let mut y = rect.min.y + step - thick;
    while y < rect.max.y {
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(rect.min.x, y), Vec2::new(rect.width(), thick)),
            0.0,
            color,
        );
        y += step;
    }
}

fn paint_halftone_desk(painter: &egui::Painter, desk: Rect, bg: Color32, dot: Color32) {
    painter.rect_filled(desk, 0.0, bg);
    let step = 20.0;
    let mut y = desk.min.y;
    let mut row = 0;
    while y < desk.max.y {
        let x_off = if row % 2 == 0 { 0.0 } else { 10.0 };
        let mut x = desk.min.x + x_off;
        while x < desk.max.x {
            painter.circle_filled(Pos2::new(x, y), 1.25, dot);
            x += step;
        }
        y += step / 2.0;
        row += 1;
    }
}

fn paint_hint_card(painter: &egui::Painter, desk: Rect, text: &str, tok: &UiTokens, time: f64) {
    let float_y = (time * 1.4).sin() as f32 * 3.0;
    let galley = painter.layout_no_wrap(text.to_string(), FontId::monospace(12.0), tok.ink);
    let size = galley.size() + Vec2::new(42.0, 26.0);
    let rect = Rect::from_center_size(desk.center() + Vec2::new(0.0, float_y), size);
    painter.rect_filled(rect.translate(Vec2::splat(6.0)), CornerRadius::same(7), tok.shadow);
    painter.rect_filled(rect, CornerRadius::same(7), tok.surface);
    painter.rect_stroke(rect, CornerRadius::same(7), Stroke::new(2.0_f32, tok.ink), StrokeKind::Inside);
    painter.galley(rect.center() - galley.size() / 2.0, galley, tok.ink);
}

fn paint_brand_badge(ui: &mut egui::Ui, tok: &UiTokens, time: f64) {
    let galley = ui.painter().layout_no_wrap(
        "[ AI DECK ]".into(),
        FontId::monospace(16.0),
        tok.ink,
    );
    let size = Vec2::new(galley.size().x + 42.0, 32.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(r.translate(Vec2::splat(3.0)), CornerRadius::same(4), tok.shadow);
    ui.painter().rect_filled(r, CornerRadius::same(4), tok.surface);
    ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(2.0_f32, tok.ink), StrokeKind::Inside);

    // Square LED icon
    let sq = Rect::from_min_size(Pos2::new(r.min.x + 8.0, r.center().y - 8.0), Vec2::splat(16.0));
    ui.painter().rect_stroke(sq, 0.0, Stroke::new(2.0_f32, tok.ink), StrokeKind::Inside);
    let pulse = 3.2 + 0.8 * (time * 1.6).sin() as f32;
    ui.painter().circle_filled(sq.center(), pulse, tok.ink);

    ui.painter().galley(
        Pos2::new(sq.max.x + 8.0, r.center().y - galley.size().y / 2.0),
        galley,
        tok.ink,
    );
}

fn paint_section_lbl(ui: &mut egui::Ui, text: &str, tok: &UiTokens) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::monospace(10.5), tok.ink);
    let size = Vec2::new(galley.size().x + 24.0, 22.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(r.translate(Vec2::splat(2.0)), CornerRadius::same(3), tok.shadow);
    ui.painter().rect_filled(r, CornerRadius::same(3), tok.surface);
    ui.painter().rect_stroke(r, CornerRadius::same(3), Stroke::new(1.5_f32, tok.ink), StrokeKind::Inside);

    let dot = Rect::from_min_size(Pos2::new(r.min.x + 6.0, r.center().y - 2.5), Vec2::splat(5.0));
    ui.painter().rect_filled(dot, 0.0, tok.accent_strong);
    ui.painter().rect_stroke(dot, 0.0, Stroke::new(1.0_f32, tok.ink), StrokeKind::Inside);

    ui.painter().galley(
        Pos2::new(dot.max.x + 6.0, r.center().y - galley.size().y / 2.0),
        galley,
        tok.ink,
    );
}

fn retro_button(
    ui: &mut egui::Ui,
    label: &str,
    tok: &UiTokens,
    dashed: bool,
    install_bg: bool,
    tooltip: Option<&str>,
) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::monospace(11.5), tok.ink);
    let size = Vec2::new((galley.size().x + 20.0).max(30.0), 28.0);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let down = resp.is_pointer_button_down_on();
    let shift = if down {
        Vec2::splat(2.0)
    } else if hovered {
        Vec2::new(-1.0, -1.0)
    } else {
        Vec2::ZERO
    };
    let draw_r = r.translate(shift);
    let sh = if down { 1.0 } else if hovered { 4.0 } else { 3.0 };

    let bg = if hovered {
        tok.accent
    } else if install_bg {
        tok.install
    } else {
        tok.surface
    };
    let border_col = if dashed && !hovered { tok.muted } else { tok.ink };
    ui.painter().rect_filled(draw_r.translate(Vec2::splat(sh)), CornerRadius::same(4), tok.shadow);
    ui.painter().rect_filled(draw_r, CornerRadius::same(4), bg);
    ui.painter().rect_stroke(draw_r, CornerRadius::same(4), Stroke::new(2.0_f32, border_col), StrokeKind::Inside);
    ui.painter().galley(draw_r.center() - galley.size() / 2.0, galley, tok.ink);

    if let Some(tip) = tooltip {
        resp.clone().on_hover_text(tip);
    }
    resp
}

#[derive(Clone, Copy)]
enum VectorIcon {
    CloseX,
    SnapGrid,
    Refresh,
    Sun,
    Moon,
    Sidebar,
}

fn paint_vector_icon(painter: &egui::Painter, center: Pos2, icon: VectorIcon, col: Color32) {
    match icon {
        VectorIcon::CloseX => {
            let d = 4.0;
            let s = Stroke::new(1.8_f32, col);
            painter.line_segment([center + Vec2::new(-d, -d), center + Vec2::new(d, d)], s);
            painter.line_segment([center + Vec2::new(d, -d), center + Vec2::new(-d, d)], s);
        }
        VectorIcon::SnapGrid => {
            let s = Stroke::new(1.3_f32, col);
            let outer = Rect::from_center_size(center, Vec2::splat(10.0));
            painter.rect_stroke(outer, CornerRadius::same(1), s, StrokeKind::Inside);
            painter.line_segment(
                [Pos2::new(center.x, outer.min.y), Pos2::new(center.x, outer.max.y)],
                s,
            );
            painter.line_segment(
                [Pos2::new(outer.min.x, center.y), Pos2::new(outer.max.x, center.y)],
                s,
            );
        }
        VectorIcon::Refresh => {
            let r = 5.2_f32;
            let s = Stroke::new(1.7_f32, col);
            let steps = 16;
            let start = -0.3_f32;
            let end = std::f32::consts::TAU * 0.78;
            let pts: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let a = start + (end - start) * (i as f32 / steps as f32);
                    Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r)
                })
                .collect();
            painter.add(egui::Shape::line(pts, s));
            // Punta de flecha al final del arco
            let tip = Pos2::new(center.x + start.cos() * r, center.y + start.sin() * r);
            painter.line_segment([tip, tip + Vec2::new(-4.0, -1.5)], s);
            painter.line_segment([tip, tip + Vec2::new(0.5, -4.2)], s);
        }
        VectorIcon::Sun => {
            painter.circle_filled(center, 3.3, col);
            let s = Stroke::new(1.4_f32, col);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(a.cos(), a.sin());
                painter.line_segment([center + dir * 4.8, center + dir * 6.8], s);
            }
        }
        VectorIcon::Moon => {
            // Media luna formada por arco grueso
            let r = 5.2_f32;
            let s = Stroke::new(2.0_f32, col);
            let steps = 12;
            let start = 0.7_f32;
            let end = 4.6_f32;
            let pts: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let a = start + (end - start) * (i as f32 / steps as f32);
                    Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r)
                })
                .collect();
            painter.add(egui::Shape::line(pts, s));
        }
        VectorIcon::Sidebar => {
            let s = Stroke::new(1.5_f32, col);
            let outer = Rect::from_center_size(center, Vec2::new(13.0, 11.0));
            painter.rect_stroke(outer, CornerRadius::same(1), s, StrokeKind::Inside);
            let div_x = outer.min.x + 4.5;
            painter.line_segment([Pos2::new(div_x, outer.min.y), Pos2::new(div_x, outer.max.y)], s);
            for dy in [3.0, 5.5, 8.0] {
                painter.line_segment(
                    [Pos2::new(outer.min.x + 1.5, outer.min.y + dy), Pos2::new(div_x - 1.2, outer.min.y + dy)],
                    Stroke::new(1.0_f32, col),
                );
            }
        }
    }
}

fn retro_icon_button(
    ui: &mut egui::Ui,
    icon: VectorIcon,
    tok: &UiTokens,
    tooltip: &str,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(30.0, 28.0), Sense::click());
    let hovered = resp.hovered();
    let down = resp.is_pointer_button_down_on();
    let shift = if down {
        Vec2::splat(2.0)
    } else if hovered {
        Vec2::new(-1.0, -1.0)
    } else {
        Vec2::ZERO
    };
    let draw_r = r.translate(shift);
    let sh = if down { 1.0 } else if hovered { 4.0 } else { 3.0 };
    let bg = if hovered { tok.accent } else { tok.surface };
    ui.painter().rect_filled(draw_r.translate(Vec2::splat(sh)), CornerRadius::same(4), tok.shadow);
    ui.painter().rect_filled(draw_r, CornerRadius::same(4), bg);
    ui.painter().rect_stroke(draw_r, CornerRadius::same(4), Stroke::new(2.0_f32, tok.ink), StrokeKind::Inside);
    paint_vector_icon(ui.painter(), draw_r.center(), icon, tok.ink);
    resp.clone().on_hover_text(tooltip);
    resp
}

fn retro_palette_button(
    ui: &mut egui::Ui,
    name: &str,
    swatch: Color32,
    tok: &UiTokens,
    tooltip: &str,
) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(name.to_string(), FontId::monospace(11.5), tok.ink);
    let size = Vec2::new(galley.size().x + 44.0, 28.0);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let bg = if hovered { tok.accent } else { tok.surface };
    ui.painter().rect_filled(r.translate(Vec2::splat(3.0)), CornerRadius::same(4), tok.shadow);
    ui.painter().rect_filled(r, CornerRadius::same(4), bg);
    ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(2.0_f32, tok.ink), StrokeKind::Inside);

    let sw = Rect::from_min_size(Pos2::new(r.min.x + 8.0, r.center().y - 6.0), Vec2::splat(12.0));
    ui.painter().rect_filled(sw, CornerRadius::same(2), swatch);
    ui.painter().rect_stroke(sw, CornerRadius::same(2), Stroke::new(1.8_f32, tok.ink), StrokeKind::Inside);
    ui.painter().galley(
        Pos2::new(sw.max.x + 7.0, r.center().y - galley.size().y / 2.0),
        galley,
        tok.ink,
    );
    // Caret vectorial (triangulo hacia abajo)
    let cx = r.max.x - 11.0;
    let cy = r.center().y;
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(cx - 3.5, cy - 2.0),
            Pos2::new(cx + 3.5, cy - 2.0),
            Pos2::new(cx, cy + 2.5),
        ],
        tok.ink,
        Stroke::NONE,
    ));
    resp.clone().on_hover_text(tooltip);
    resp
}

fn retro_agent_button(
    ui: &mut egui::Ui,
    title: &str,
    tag: &str,
    available: bool,
    installable: bool,
    tok: &UiTokens,
    tooltip: &str,
) -> egui::Response {
    let fg = if available || installable { tok.ink } else { tok.muted };
    let t_galley = ui.painter().layout_no_wrap(title.to_string(), FontId::monospace(11.5), fg);
    let tag_galley = ui.painter().layout_no_wrap(tag.to_uppercase(), FontId::monospace(8.5), fg);
    let w = t_galley.size().x.max(tag_galley.size().x + 8.0) + 22.0;
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 38.0), Sense::click());
    let hovered = resp.hovered();
    let down = resp.is_pointer_button_down_on();
    let shift = if down {
        Vec2::splat(2.0)
    } else if hovered {
        Vec2::new(-1.0, -1.0)
    } else {
        Vec2::ZERO
    };
    let dr = r.translate(shift);

    let bg = if hovered {
        if available || installable { tok.accent } else { tok.surface }
    } else if installable {
        tok.install
    } else if available {
        tok.surface
    } else {
        tok.surface_2
    };
    let border = if available || installable || hovered { tok.ink } else { tok.muted };
    let shadow = if available || installable { tok.shadow } else { tok.dim };

    ui.painter().rect_filled(dr.translate(Vec2::splat(if down { 1.0 } else { 3.0 })), CornerRadius::same(4), shadow);
    ui.painter().rect_filled(dr, CornerRadius::same(4), bg);
    ui.painter().rect_stroke(dr, CornerRadius::same(4), Stroke::new(2.0_f32, border), StrokeKind::Inside);

    ui.painter().galley(
        Pos2::new(dr.center().x - t_galley.size().x / 2.0, dr.min.y + 4.0),
        t_galley,
        fg,
    );
    let pill = Rect::from_center_size(
        Pos2::new(dr.center().x, dr.max.y - 9.0),
        Vec2::new(tag_galley.size().x + 8.0, 12.0),
    );
    ui.painter().rect_filled(pill, CornerRadius::same(2), theme::with_alpha(tok.ink, 24));
    ui.painter().galley(pill.center() - tag_galley.size() / 2.0, tag_galley, fg);

    resp.clone().on_hover_text(tooltip);
    resp
}

fn paint_win_btn(
    painter: &egui::Painter,
    r: Rect,
    icon: VectorIcon,
    hovered: bool,
    hover_bg: Color32,
    hover_fg: Color32,
    tok: &UiTokens,
) {
    let dr = if hovered { r.translate(Vec2::splat(-1.0)) } else { r };
    painter.rect_filled(dr.translate(Vec2::splat(2.0)), CornerRadius::same(3), tok.shadow);
    painter.rect_filled(dr, CornerRadius::same(3), if hovered { hover_bg } else { tok.surface });
    painter.rect_stroke(dr, CornerRadius::same(3), Stroke::new(1.5_f32, tok.ink), StrokeKind::Inside);
    paint_vector_icon(painter, dr.center(), icon, if hovered { hover_fg } else { tok.ink });
}

fn paint_resize_grip(painter: &egui::Painter, r: Rect, hovered: bool, tok: &UiTokens) {
    painter.rect_filled(r, CornerRadius { nw: 3, ne: 0, sw: 0, se: 0 }, if hovered { tok.accent } else { tok.surface });
    painter.line_segment([r.min, Pos2::new(r.max.x, r.min.y)], Stroke::new(1.5_f32, tok.ink));
    painter.line_segment([r.min, Pos2::new(r.min.x, r.max.y)], Stroke::new(1.5_f32, tok.ink));
    for d in [4.0, 8.0, 12.0] {
        painter.line_segment(
            [Pos2::new(r.max.x - d, r.max.y), Pos2::new(r.max.x, r.max.y - d)],
            Stroke::new(1.5_f32, tok.ink),
        );
    }
}

fn paint_usage_card_wait(ui: &mut egui::Ui, text: &str, tok: &UiTokens) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::monospace(11.0), tok.muted);
    let (r, _) = ui.allocate_exact_size(galley.size() + Vec2::new(20.0, 12.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(4), tok.surface);
    ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.5_f32, tok.muted), StrokeKind::Inside);
    ui.painter().galley(r.center() - galley.size() / 2.0, galley, tok.muted);
}

fn paint_usage_card(ui: &mut egui::Ui, row: &usage::UsageRow, lang: Lang, tok: &UiTokens) {
    let err_txt = row
        .error_key
        .as_deref()
        .map(|k| i18n::t(lang, k).to_string())
        .or_else(|| row.error_raw.clone());

    let pct: Option<f32> = if err_txt.is_some() {
        Some(100.0)
    } else if row.unit == "used" {
        row.parts
            .iter()
            .filter_map(|p| p.value.trim_end_matches('%').parse::<f32>().ok())
            .reduce(f32::max)
    } else {
        None
    };

    let (bar_col, border_col, num_col) = if err_txt.is_some() || pct.map(|p| p >= 90.0).unwrap_or(false) {
        (tok.bad, tok.bad, tok.bad)
    } else if pct.map(|p| p >= 75.0).unwrap_or(false) {
        (tok.warn, tok.ink, tok.warn_ink)
    } else {
        (tok.accent_strong, tok.ink, tok.accent_strong)
    };

    let body_text = if let Some(ref e) = err_txt {
        e.clone()
    } else {
        let joined = row
            .parts
            .iter()
            .map(|p| {
                let lbl = p
                    .raw_label
                    .as_deref()
                    .or_else(|| p.key.as_deref().map(|k| i18n::t(lang, k)))
                    .unwrap_or("");
                format!("{} {}", lbl.to_uppercase(), p.value)
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let unit = i18n::t(lang, &row.unit);
        if unit.is_empty() {
            joined
        } else {
            format!("{} {}", joined, unit.to_uppercase())
        }
    };

    let who_g = ui.painter().layout_no_wrap(row.title.clone(), FontId::monospace(11.0), tok.ink);
    let body_g = ui.painter().layout_no_wrap(body_text, FontId::monospace(11.5), num_col);
    let w = who_g.size().x + body_g.size().x + 30.0;
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::hover());

    ui.painter().rect_filled(r.translate(Vec2::splat(3.0)), CornerRadius::same(4), tok.shadow);
    ui.painter().rect_filled(r, CornerRadius::same(4), tok.surface);

    if let Some(p) = pct {
        let frac = (p / 100.0).clamp(0.0, 1.0);
        let fill_r = Rect::from_min_size(r.min, Vec2::new(r.width() * frac, r.height()));
        ui.painter().rect_filled(fill_r, CornerRadius::same(4), theme::with_alpha(bar_col, 56));
        let bar_r = Rect::from_min_size(
            Pos2::new(r.min.x, r.max.y - 3.0),
            Vec2::new(r.width() * frac, 3.0),
        );
        ui.painter().rect_filled(bar_r, 0.0, bar_col);
    }

    ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(2.0_f32, border_col), StrokeKind::Inside);

    ui.painter().galley(Pos2::new(r.min.x + 9.0, r.center().y - who_g.size().y / 2.0), who_g, tok.ink);
    let sep_x = r.min.x + 15.0 + ui.painter().layout_no_wrap(row.title.clone(), FontId::monospace(11.0), tok.ink).size().x;
    ui.painter().line_segment(
        [Pos2::new(sep_x, r.min.y + 5.0), Pos2::new(sep_x, r.max.y - 5.0)],
        Stroke::new(1.5_f32, tok.muted),
    );
    ui.painter().galley(Pos2::new(sep_x + 7.0, r.center().y - body_g.size().y / 2.0), body_g, num_col);

    if let Some(ref det) = row.detail {
        let tip = match det {
            UsageDetail::Balance { currency, granted, topped } => {
                i18n::t_balance_detail(lang, currency, granted, topped)
            }
            UsageDetail::Spent { total } => i18n::t_spent_detail(lang, total),
            UsageDetail::Raw(s) => s.clone(),
        };
        if !tip.is_empty() {
            resp.on_hover_text(tip);
        }
    }
}
