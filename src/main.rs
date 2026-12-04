#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agents;
mod app;
mod config;
mod i18n;
mod layout;
mod terminal;
mod theme;
mod updater;
mod usage;

use std::net::TcpListener;

const ICON_PNG: &[u8] = include_bytes!("../build/logo.png");

fn load_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(ICON_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    // Una sola instancia: evita que dos copias pisen config.json.
    let _single_instance_guard = match TcpListener::bind("127.0.0.1:47621") {
        Ok(listener) => listener,
        Err(_) => {
            config::log_info("segunda instancia detectada; saliendo");
            return Ok(());
        }
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("AI DECK")
        .with_inner_size([1200.0, 780.0])
        .with_min_inner_size([860.0, 560.0]);

    if let Some(icon) = load_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "AI DECK",
        options,
        Box::new(|cc| Ok(Box::new(app::AiDeckApp::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::io::Read;
    use std::path::Path;

    #[test]
    fn shell_path_exists_and_env_expanded() {
        let shell = agents::default_shell();
        assert!(
            Path::new(&shell).is_file(),
            "default_shell should exist on disk: {}",
            shell
        );
        let detected = agents::detect_agents(None);
        assert!(
            detected.iter().any(|a| a.id == "shell" && a.available),
            "shell agent must be available"
        );
        let p = agents::current_path();
        assert!(
            !p.contains("%SystemRoot%") && !p.contains("%SYSTEMROOT%"),
            "PATH must expand %SystemRoot%, got: {}",
            p
        );
    }

    #[test]
    fn real_pty_spawn_and_output() {
        let pty_system = portable_pty::native_pty_system();
        let pair = pty_system
            .openpty(portable_pty::PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .expect("openpty failed");

        let shell = agents::default_shell();
        let mut cmd = portable_pty::CommandBuilder::new(&shell);
        #[cfg(windows)]
        cmd.args(["-NoLogo", "-NoProfile", "-Command", "Write-Host AI_DECK_PTY_OK"]);
        #[cfg(not(windows))]
        cmd.args(["-c", "echo AI_DECK_PTY_OK"]);

        cmd.env_clear();
        for (k, v) in agents::shell_env() {
            cmd.env(k, v);
        }

        let mut child = pair.slave.spawn_command(cmd).expect("spawn_command failed");
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader().expect("clone_reader failed");
        let _master = pair.master; // Mantener vivo el ConPTY mientras leemos salida

        let mut output = String::new();
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    output.push_str(&String::from_utf8_lossy(&buf[..n]));
                    if output.contains("AI_DECK_PTY_OK") {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let _ = child.kill();
        assert!(
            output.contains("AI_DECK_PTY_OK"),
            "Expected AI_DECK_PTY_OK in PTY output, got: {:?}",
            output
        );
    }

    #[test]
    fn layout_grid_and_dividers() {
        let z4 = layout::grid_zones(4);
        assert_eq!(z4.len(), 4);
        let desk = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(1000.0, 600.0));
        let used: HashSet<usize> = [0, 1, 2, 3].into_iter().collect();
        let divs = layout::compute_dividers(&z4, &used, desk);
        assert_eq!(divs.len(), 2, "2x2 grid must have 1 vertical + 1 horizontal divider");

        let mut z2 = layout::LayoutPreset::TwoCol.zones();
        let new_idx = layout::grow_zones(&mut z2, desk).unwrap();
        assert_eq!(new_idx, 2);
        assert_eq!(z2.len(), 3);
    }

    #[test]
    fn url_extraction_and_semver() {
        let line = "Open https://platform.deepseek.com/api_keys. to get a key";
        assert_eq!(
            terminal::extract_url_at_col(line, 10).as_deref(),
            Some("https://platform.deepseek.com/api_keys")
        );
        assert_eq!(terminal::extract_url_at_col(line, 0), None);

        assert!(updater::is_newer("v2.1.0", "2.0.0"));
        assert!(updater::is_newer("2.0.1", "2.0.0"));
        assert!(!updater::is_newer("v2.0.0", "2.0.0"));
        assert!(!updater::is_newer("v1.1.0", "2.0.0"));
    }
}
