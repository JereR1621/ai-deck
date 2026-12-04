# CLAUDE.md

Guidance for AI coding agents working in this repository (AI DECK v2 — native Rust).

## Commands

```powershell
# Set CARGO_TARGET_DIR outside OneDrive on Windows:
$env:CARGO_TARGET_DIR = "C:\AI-DECK\target"

cargo test              # unit + real PTY integration tests
cargo run               # run debug build
cargo build --release   # optimized LTO binary (~5.7 MB)
```

## Architecture

100% native Rust desktop app using `eframe` / `egui` (GPU-rendered UI), `portable-pty` (ConPTY on Windows, POSIX PTY on Linux/macOS), and `vt100` (terminal emulation).

- `src/main.rs` — entry point, single-instance TCP lock (`127.0.0.1:47621`), window icon, tests.
- `src/config.rs` — `~/.config/ai-hub/config.json` (strips UTF-8 BOM, backwards-compatible with v1.x, stores `workspaces`, `recentFolders`, `agents`, prefs) and rotating `ai-hub.log` (1 MB).
- `src/i18n.rs` — complete ES / EN translation tables.
- `src/theme.rs` — 6 palettes (`sky`, `matrix`, `neon`, `amber`, `paper`, `mono`) x light/dark UI tokens + 16 ANSI terminal colors.
- `src/agents.rs` — `BASE_AGENTS` + custom agents from `config.json`, 3-layer hot CLI detection (Windows registry PATH expansion + PowerShell `Get-Command` / Unix `$SHELL -lc command -v` + `which_exe`), spawn command builder with `resume` 15 s fallback.
- `src/usage.rs` — parallel usage probes (`claude`, `agy`, `deepseek`, `opencode`) running with `cwd = CONFIG_DIR`.
- `src/terminal.rs` — `PtyTerminal` (`portable-pty` + `vt100::Parser` 5000 scrollback), keyboard-to-VT100 encoder, font zoom (`Ctrl+/-`), `Ctrl+Click` URLs, `Ctrl+Shift+F` search, scrollback jump pill, background activity/bell detection.
- `src/layout.rs` — Windows 11-style zone manager (`zones`, `auto_grid`, 6 presets, `grid_zones`, `grow_zones`, `edge_target`, shared `Divider`s).
- `src/updater.rs` — non-blocking GitHub Releases semver check.
- `src/app.rs` — `AiDeckApp` (`eframe::App`), Retro-OS vector icons & styling, Workspaces dropdown, `+ AGENTE` modal, Broadcast bar.
- `build.rs` — embeds `build/icon.ico` into Windows `.exe` via `winresource`.

## Conventions

- Code comments and Spanish UI strings are written without accents (`instalacion`, `carpeta`, `tamano`).
- All user-visible text must be added to both `Lang::Es` and `Lang::En` in `src/i18n.rs`.
- Do not rely on rare Unicode glyphs in UI chrome; draw crisp vector icons in `src/app.rs`.
- Keep `CARGO_TARGET_DIR` outside OneDrive when compiling locally on Windows.
