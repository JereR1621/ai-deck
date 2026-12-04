<p align="center"><img src="build/logo.png" width="160" alt="AI DECK"></p>

<h1 align="center">AI DECK v2 (Rust Nativo)</h1>

App de escritorio **100% nativa en Rust** para **Windows, Linux y macOS** que abre una consola real
por cada CLI de IA (Claude Code, Antigravity, DeepSeek via OpenCode, OpenCode, PowerShell/Terminal
y agentes propios) dentro de una sola ventana, con gestor de ventanas estilo Windows 11 y panel de
consumo / cuota en tiempo real.

- **Binario unico y liviano (~6 MB):** sin Electron, sin WebView, arranque instantaneo y bajo consumo de RAM.
- **Terminal PTY real multiplataforma:** `portable-pty` (ConPTY en Windows, PTY POSIX en Linux/macOS) + emulador `vt100` renderizado en GPU con `egui`, fuente monospace del sistema, scrollback de 5000 lineas, zoom (`Ctrl +`/`-`/`0`), busqueda (`Ctrl+Shift+F`) y `Ctrl+Clic` en URLs.
- **Gestor de ventanas estilo Windows 11:** mosaico automatico, cascada, selector de 6 plantillas, acople a bordes/esquinas con vista previa, divisores arrastrables y atajos `Ctrl+Alt+Flechas`.
- **Workspaces por carpeta:** historial de proyectos recientes; cada carpeta recuerda su propio layout y consolas, retomando la ultima conversacion (`--continue`) al volver.
- **Agentes personalizados desde la UI (`+`):** agrega, edita o borra cualquier CLI (Codex, Gemini CLI, Aider, etc.) sin editar JSON a mano.
- **Modo Difusion (`DIFUNDIR` / `BROADCAST`):** envia el mismo prompt o comando a varias consolas seleccionadas a la vez.
- **Avisos de actividad:** badge `LISTO` / `READY` cuando una consola en segundo plano termina una tarea larga o dispara bell.
- **Deteccion en caliente e instalacion asistida:** detecta CLIs recien instalados sin reiniciar y siempre pide confirmacion mostrando el comando exacto antes de instalar.
- **Aviso de actualizaciones:** comprueba discretamente si existe una nueva version en GitHub Releases.
- **Espanol / ingles, 6 paletas en modo claro y oscuro.**

## Requisitos para compilar

- [Rust](https://rustup.rs) (edition 2021)
- En Linux: `libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev libwayland-dev`

## Desarrollo y compilacion

```powershell
cargo test
cargo run
cargo build --release
```

En Windows con el repositorio bajo OneDrive, define `CARGO_TARGET_DIR=C:\AI-DECK\target` para que
OneDrive no sincronice los artefactos de compilacion.

## Datos locales

Configuracion y log en `~/.config/ai-hub/` (`config.json`, `ai-hub.log`), 100% compatible con
instalaciones previas de v1.x.

## Descarga

Los ejecutables nativos para **Windows x64**, **Linux x64** y **macOS arm64** se compilan en
GitHub Actions ([`.github/workflows/build.yml`](.github/workflows/build.yml)) y se publican en
[Releases](../../releases).

## Privacidad

AI DECK no recopila telemetria, analitica ni reportes de fallos. Las unicas peticiones de red
propias son:
- Consulta de saldo de DeepSeek (`https://api.deepseek.com/user/balance`) si `DEEPSEEK_API_KEY` esta definida.
- Comprobacion de ultima release en `https://api.github.com/repos/JereR1621/ai-deck/releases/latest`.
- Instalacion de un CLI faltante solo tras confirmacion explicita del usuario.

## Licencia

[MIT](LICENSE)
