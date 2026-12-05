// Catalogo de agentes y deteccion en caliente (3 capas), multiplataforma (Windows + Linux/macOS).
use crate::config::{self, CustomInstall};
use crate::i18n::{self, Lang};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct AgentDef {
    pub id: String,
    pub title: String,
    pub exe: Option<String>,
    pub tag_key: Option<String>,
    pub tag: Option<String>,
    pub resume: Option<String>,
    pub command: Option<String>,
    pub install: Option<CustomInstall>,
    pub note: Option<String>,
    pub path: Option<String>,
    pub available: bool,
}

static CURRENT_PATH: Mutex<Option<String>> = Mutex::new(None);
static DETECT_CACHE: Mutex<Option<(Instant, HashMap<String, String>)>> = Mutex::new(None);

pub fn default_shell() -> String {
    #[cfg(windows)]
    {
        let sys_root = std::env::var("SystemRoot")
            .or_else(|_| std::env::var("SYSTEMROOT"))
            .unwrap_or_else(|_| "C:\\Windows".to_string());
        let full = PathBuf::from(sys_root)
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        if full.is_file() {
            return full.to_string_lossy().into_owned();
        }
        "powershell.exe".to_string()
    }
    #[cfg(not(windows))]
    {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string())
    }
}

pub fn current_path() -> String {
    if let Ok(guard) = CURRENT_PATH.lock() {
        if let Some(ref p) = *guard {
            if !p.is_empty() {
                return p.clone();
            }
        }
    }
    std::env::var("PATH").unwrap_or_default()
}

pub fn set_current_path(p: String) {
    if p.is_empty() {
        return;
    }
    if let Ok(mut guard) = CURRENT_PATH.lock() {
        *guard = Some(p);
    }
}

#[cfg(not(windows))]
fn posix_shell() -> &'static str {
    if Path::new("/bin/bash").is_file() {
        "/bin/bash"
    } else {
        "/bin/sh"
    }
}

#[cfg(not(windows))]
fn merge_unix_paths(sources: &[String]) -> String {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for src in sources {
        for part in src.split(':') {
            let p = part.trim();
            if !p.is_empty() && seen.insert(p.to_string()) {
                out.push(p.to_string());
            }
        }
    }
    out.join(":")
}

#[cfg(not(windows))]
fn refresh_unix_path() -> String {
    let mut sources = Vec::new();
    if let Ok(env_p) = std::env::var("PATH") {
        sources.push(env_p);
    }
    let user_shell = default_shell();
    let is_fish = Path::new(&user_shell)
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case("fish"))
        .unwrap_or(false);

    if is_fish {
        if let Ok(out) = Command::new(&user_shell)
            .args(["-lc", "string join : $PATH"])
            .output()
        {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                sources.push(s);
            }
        }
    } else if let Ok(out) = Command::new(&user_shell)
        .args(["-lc", "printf '%s' \"$PATH\""])
        .output()
    {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() {
            sources.push(s);
        }
    }

    if let Ok(out) = Command::new(posix_shell())
        .args(["-lc", "printf '%s' \"$PATH\""])
        .output()
    {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() {
            sources.push(s);
        }
    }

    if let Some(home) = dirs::home_dir() {
        for rel in [
            ".local/bin",
            ".opencode/bin",
            ".deepseek/bin",
            ".cargo/bin",
            ".npm-global/bin",
            ".bun/bin",
            ".volta/bin",
            ".asdf/shims",
            ".mise/shims",
        ] {
            let dir = home.join(rel);
            if dir.is_dir() {
                sources.push(dir.to_string_lossy().into_owned());
            }
        }
    }
    sources.push("/usr/local/bin:/usr/bin:/bin".to_string());

    let merged = merge_unix_paths(&sources);
    if !merged.is_empty() {
        set_current_path(merged.clone());
    }
    merged
}

pub fn shell_env() -> Vec<(String, String)> {
    let mut has_ds_key = false;
    let mut env: Vec<(String, String)> = std::env::vars()
        .filter(|(k, v)| {
            if k.eq_ignore_ascii_case("DEEPSEEK_API_KEY") && !v.trim().is_empty() {
                has_ds_key = true;
            }
            !k.eq_ignore_ascii_case("path") && !k.eq_ignore_ascii_case("term")
        })
        .collect();
    if !has_ds_key {
        if let Some(saved_key) = config::read_deepseek_key() {
            env.push(("DEEPSEEK_API_KEY".to_string(), saved_key));
        }
    }
    env.push(("TERM".to_string(), "xterm-256color".to_string()));
    #[cfg(windows)]
    env.push(("Path".to_string(), current_path()));
    #[cfg(not(windows))]
    env.push(("PATH".to_string(), current_path()));
    env
}

pub fn base_agents() -> Vec<AgentDef> {
    #[cfg(windows)]
    let (claude_install, agy_install, opencode_install, deepseek_cmd, shell_title) = (
        Some(CustomInstall {
            how_key: "winget".into(),
            cmd: "winget install --id Anthropic.ClaudeCode -e --accept-package-agreements --accept-source-agreements".into(),
        }),
        Some(CustomInstall {
            how_key: "officialInstaller".into(),
            cmd: "irm https://antigravity.google/cli/install.ps1 | iex".into(),
        }),
        Some(CustomInstall {
            how_key: "winget".into(),
            cmd: "winget install --id SST.opencode -e --accept-package-agreements --accept-source-agreements".into(),
        }),
        Some(
            [
                "if (-not $env:DEEPSEEK_API_KEY) {",
                " Write-Host '{dsNeedKey}' -ForegroundColor Yellow;",
                " Write-Host '{dsGetKey}' -ForegroundColor DarkGray;",
                " $sec = Read-Host '{dsPrompt}' -AsSecureString;",
                " $bstr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($sec);",
                " $k = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr);",
                " [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr);",
                " if ($k) { [Environment]::SetEnvironmentVariable('DEEPSEEK_API_KEY', $k, 'User'); $env:DEEPSEEK_API_KEY = $k; Write-Host '{dsSaved}' -ForegroundColor Green }",
                "};",
                "if (-not $env:DEEPSEEK_API_KEY) { Write-Host '{dsNoKey}' -ForegroundColor Red } else {",
                " Write-Host '{dsOpening}' -ForegroundColor Cyan;",
                " {exe} --model deepseek/deepseek-flash",
                "}",
            ]
            .join(" "),
        ),
        "POWERSHELL",
    );

    #[cfg(not(windows))]
    let (claude_install, agy_install, opencode_install, deepseek_cmd, shell_title) = (
        Some(CustomInstall {
            how_key: "officialInstaller".into(),
            cmd: "curl -fsSL https://claude.ai/install.sh | bash".into(),
        }),
        Some(CustomInstall {
            how_key: "officialInstaller".into(),
            cmd: "curl -fsSL https://antigravity.google/cli/install.sh | bash".into(),
        }),
        Some(CustomInstall {
            how_key: "officialInstaller".into(),
            cmd: "curl -fsSL https://opencode.ai/install | bash".into(),
        }),
        Some(
            [
                "if [ -z \"$DEEPSEEK_API_KEY\" ] && [ -f \"$HOME/.config/ai-hub/deepseek.key\" ]; then",
                " export DEEPSEEK_API_KEY=\"$(cat \"$HOME/.config/ai-hub/deepseek.key\")\";",
                "fi;",
                "if [ -z \"$DEEPSEEK_API_KEY\" ]; then",
                " echo '{dsNeedKey}';",
                " echo '{dsGetKey}';",
                " read -r -s -p '{dsPrompt}: ' k; echo '';",
                " if [ -n \"$k\" ]; then",
                "  mkdir -p \"$HOME/.config/ai-hub\";",
                "  (umask 077 && printf '%s' \"$k\" > \"$HOME/.config/ai-hub/deepseek.key\");",
                "  export DEEPSEEK_API_KEY=\"$k\"; echo '{dsSaved}';",
                " fi;",
                "fi;",
                "if [ -z \"$DEEPSEEK_API_KEY\" ]; then echo '{dsNoKey}'; else",
                " echo '{dsOpening}';",
                " {exe} --model deepseek/deepseek-flash;",
                "fi",
            ]
            .join(" "),
        ),
        "TERMINAL",
    );

    vec![
        AgentDef {
            id: "claude".into(),
            title: "CLAUDE".into(),
            exe: Some("claude".into()),
            tag_key: Some("anthropic".into()),
            tag: None,
            resume: Some("--continue".into()),
            command: None,
            install: claude_install,
            note: None,
            path: None,
            available: false,
        },
        AgentDef {
            id: "agy".into(),
            title: "ANTIGRAVITY".into(),
            exe: Some("agy".into()),
            tag_key: Some("google".into()),
            tag: None,
            resume: Some("--continue".into()),
            command: None,
            install: agy_install,
            note: None,
            path: None,
            available: false,
        },
        AgentDef {
            id: "deepseek".into(),
            title: "DEEPSEEK".into(),
            exe: Some("opencode".into()),
            tag_key: Some("viaOpenCode".into()),
            tag: None,
            resume: Some("--continue".into()),
            command: deepseek_cmd,
            install: opencode_install.clone(),
            note: None,
            path: None,
            available: false,
        },
        AgentDef {
            id: "opencode".into(),
            title: "OPENCODE".into(),
            exe: Some("opencode".into()),
            tag_key: Some("openSource".into()),
            tag: None,
            resume: Some("--continue".into()),
            command: None,
            install: opencode_install,
            note: None,
            path: None,
            available: false,
        },
        AgentDef {
            id: "shell".into(),
            title: shell_title.into(),
            exe: None,
            tag_key: Some("terminal".into()),
            tag: None,
            resume: None,
            command: None,
            install: None,
            note: None,
            path: Some(default_shell()),
            available: true,
        },
    ]
}

pub fn all_agents() -> Vec<AgentDef> {
    let cfg = config::read_config();
    let mut list = base_agents();
    for custom in cfg.agents {
        if custom.id.is_empty() || custom.exe.is_empty() {
            continue;
        }
        let def = AgentDef {
            id: custom.id.clone(),
            title: custom
                .title
                .unwrap_or_else(|| custom.id.clone())
                .to_uppercase(),
            exe: Some(custom.exe),
            tag_key: None,
            tag: Some(custom.tag.unwrap_or_else(|| "custom".into())),
            resume: custom.resume,
            command: custom.command,
            install: custom.install,
            note: custom.note,
            path: None,
            available: false,
        };
        if let Some(pos) = list.iter().position(|a| a.id == def.id) {
            list[pos] = def;
        } else {
            list.push(def);
        }
    }
    list
}

/// Busca un ejecutable en PATH + carpetas habituales de instaladores.
pub fn which_exe(name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    let path_str = current_path();
    let sep = if cfg!(windows) { ';' } else { ':' };
    let mut dirs_to_search: Vec<PathBuf> = path_str
        .split(sep)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect();

    if let Some(home) = dirs::home_dir() {
        #[cfg(windows)]
        let extras = [
            ".opencode\\bin",
            ".deepseek\\bin",
            "scoop\\shims",
            "AppData\\Local\\Programs",
        ];
        #[cfg(not(windows))]
        let extras = [
            ".local/bin",
            ".opencode/bin",
            ".deepseek/bin",
            ".cargo/bin",
            ".npm-global/bin",
            ".bun/bin",
            ".volta/bin",
            ".asdf/shims",
            ".mise/shims",
        ];
        for e in extras {
            dirs_to_search.push(home.join(e));
        }
    }

    #[cfg(windows)]
    let exts: Vec<String> = {
        let pe = std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT;.PS1".into());
        let mut v = vec![String::new()];
        v.extend(pe.split(';').filter(|s| !s.is_empty()).map(|s| s.to_string()));
        v
    };
    #[cfg(not(windows))]
    let exts: Vec<String> = vec![String::new()];

    for dir in dirs_to_search {
        for ext in &exts {
            let full = dir.join(format!("{}{}", name, ext));
            if full.is_file() {
                return Some(full.to_string_lossy().into_owned());
            }
        }
    }
    None
}

#[cfg(windows)]
fn expand_env_vars(input: &str) -> String {
    let vars: Vec<(String, String)> = std::env::vars().collect();
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            let mut name = String::new();
            let mut closed = false;
            while let Some(&nc) = chars.peek() {
                chars.next();
                if nc == '%' {
                    closed = true;
                    break;
                }
                name.push(nc);
            }
            if closed && !name.is_empty() {
                if let Some((_, val)) = vars.iter().find(|(k, _)| k.eq_ignore_ascii_case(&name)) {
                    out.push_str(val);
                } else {
                    out.push('%');
                    out.push_str(&name);
                    out.push('%');
                }
            } else {
                out.push('%');
                out.push_str(&name);
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(windows)]
fn refresh_registry_path() {
    use winreg::enums::*;
    use winreg::RegKey;

    let mut parts = Vec::new();
    if let Ok(hklm) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment")
    {
        if let Ok(p) = hklm.get_value::<String, _>("Path") {
            if !p.is_empty() {
                parts.push(expand_env_vars(&p));
            }
        }
    }
    if let Ok(hkcu) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Environment") {
        if let Ok(p) = hkcu.get_value::<String, _>("Path") {
            if !p.is_empty() {
                parts.push(expand_env_vars(&p));
            }
        }
    }
    if !parts.is_empty() {
        set_current_path(parts.join(";"));
    }
}

/// Deteccion autoritativa via el mismo shell que abrira el agente.
pub fn detect_with_shell(names: &[String]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if names.is_empty() {
        return map;
    }

    #[cfg(windows)]
    {
        refresh_registry_path();
        let quoted: Vec<String> = names
            .iter()
            .map(|n| format!("'{}'", n.replace('\'', "''")))
            .collect();
        let script = format!(
            "$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + \
             [Environment]::GetEnvironmentVariable('Path','User'); \
             @({}) | ForEach-Object {{ \
             $c = Get-Command $_ -ErrorAction SilentlyContinue | Select-Object -First 1; \
             if ($c) {{ $p = if ($c.Source) {{ $c.Source }} else {{ $c.Name }}; \"$_`t$p\" }} }}",
            quoted.join(",")
        );
        let mut cmd = Command::new("powershell.exe");
        cmd.args(["-NoLogo", "-NonInteractive", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW);
        if let Ok(out) = cmd.output() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines() {
                if let Some((n, p)) = line.split_once('\t') {
                    let p = p.trim();
                    if !p.is_empty() {
                        map.insert(n.trim().to_string(), p.to_string());
                    }
                }
            }
        }
    }

    #[cfg(not(windows))]
    {
        let merged_path = refresh_unix_path();
        let script = names
            .iter()
            .map(|n| {
                format!(
                    "p=$(command -v '{}' 2>/dev/null); [ -n \"$p\" ] && printf '{}\\t%s\\n' \"$p\"",
                    n.replace('\'', "'\\''"),
                    n
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
        let mut cmd = Command::new(posix_shell());
        cmd.args(["-c", &script]);
        if !merged_path.is_empty() {
            cmd.env("PATH", &merged_path);
        }
        if let Ok(out) = cmd.output() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines() {
                if let Some((n, p)) = line.split_once('\t') {
                    let p = p.trim();
                    if !p.is_empty() {
                        map.insert(n.trim().to_string(), p.to_string());
                    }
                }
            }
        }
    }

    map
}

pub fn detect_agents(max_age: Option<Duration>) -> Vec<AgentDef> {
    let mut list = all_agents();
    let names: Vec<String> = list
        .iter()
        .filter_map(|a| a.exe.clone())
        .collect();

    let found = {
        let use_cache = if let Some(ma) = max_age {
            if let Ok(guard) = DETECT_CACHE.lock() {
                if let Some((at, ref cached)) = *guard {
                    if at.elapsed() < ma {
                        Some(cached.clone())
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        if let Some(cached) = use_cache {
            cached
        } else {
            let fresh = detect_with_shell(&names);
            if let Ok(mut guard) = DETECT_CACHE.lock() {
                *guard = Some((Instant::now(), fresh.clone()));
            }
            fresh
        }
    };

    for a in &mut list {
        if let Some(ref exe) = a.exe {
            let p = found.get(exe).cloned().or_else(|| which_exe(exe));
            a.available = p.is_some();
            a.path = p;
        } else {
            a.path = Some(default_shell());
            a.available = true;
        }
    }
    list
}

pub fn resolve_exe_for_spawn(exe: &str) -> Option<String> {
    if let Ok(guard) = DETECT_CACHE.lock() {
        if let Some((_, ref cached)) = *guard {
            if let Some(p) = cached.get(exe) {
                let path = Path::new(p);
                if !path.is_absolute() || path.exists() {
                    return Some(p.clone());
                }
            }
        }
    }
    let fresh = detect_with_shell(&[exe.to_string()]);
    fresh.get(exe).cloned().or_else(|| which_exe(exe))
}

/// Construye los argumentos para el shell que abre el PTY y la etiqueta de subtitulo.
pub fn build_spawn_command(
    agent: &AgentDef,
    install: bool,
    resume: bool,
    lang: Lang,
) -> (String, Vec<String>, String) {
    let shell = default_shell();
    let exe_path = if !install {
        agent.exe.as_deref().and_then(resolve_exe_for_spawn)
    } else {
        None
    };

    #[cfg(windows)]
    {
        if agent.exe.is_none() && !install {
            return (shell.clone(), vec!["-NoLogo".into()], shell);
        }

        let invoke = if install {
            let cmd = agent.install.as_ref().map(|i| i.cmd.as_str()).unwrap_or("");
            format!(
                "Write-Host '> {}' -ForegroundColor Cyan; {}",
                cmd.replace('\'', "''"),
                cmd
            )
        } else {
            let exe_name = agent.exe.as_deref().unwrap_or("");
            let run = match &exe_path {
                Some(p) => format!("& '{}'", p.replace('\'', "''")),
                None => exe_name.to_string(),
            };
            let cont = if resume {
                agent
                    .resume
                    .as_deref()
                    .map(|r| format!(" {}", r))
                    .unwrap_or_default()
            } else {
                String::new()
            };
            if let Some(ref template) = agent.command {
                let mut s = template.replace("{exe}", &format!("{}{}", run, cont));
                for key in [
                    "dsNeedKey",
                    "dsGetKey",
                    "dsPrompt",
                    "dsSaved",
                    "dsNoKey",
                    "dsOpening",
                ] {
                    s = s.replace(&format!("{{{}}}", key), i18n::t(lang, key));
                }
                s
            } else if !cont.is_empty() {
                format!(
                    "$t0 = Get-Date; {}{}; if ($LASTEXITCODE -and ((Get-Date) - $t0).TotalSeconds -lt 15) {{ {} }}",
                    run, cont, run
                )
            } else {
                run
            }
        };

        let label = if install {
            agent
                .install
                .as_ref()
                .map(|i| i.cmd.clone())
                .unwrap_or_default()
        } else {
            let base = exe_path
                .clone()
                .or_else(|| agent.exe.clone())
                .unwrap_or_else(|| shell.clone());
            let mut l = base;
            if agent.command.is_some() {
                if let Some(ref tag) = agent.tag {
                    l.push_str(&format!(" · {}", tag));
                } else if let Some(ref tk) = agent.tag_key {
                    l.push_str(&format!(" · {}", i18n::t(lang, tk)));
                }
            }
            if resume {
                if let Some(ref r) = agent.resume {
                    l.push_str(&format!(" {}", r));
                }
            }
            l
        };

        (
            shell,
            vec!["-NoLogo".into(), "-NoExit".into(), "-Command".into(), invoke],
            label,
        )
    }

    #[cfg(not(windows))]
    {
        if agent.exe.is_none() && !install {
            return (shell.clone(), vec!["-i".into()], shell);
        }

        let quoted_shell = format!("'{}'", shell.replace('\'', "'\\''"));
        let invoke = if install {
            let cmd = agent.install.as_ref().map(|i| i.cmd.as_str()).unwrap_or("");
            format!(
                "printf '\\033[36m> %s\\033[0m\\n' '{}'; {}; exec {} -i",
                cmd.replace('\'', "'\\''"),
                cmd,
                quoted_shell
            )
        } else {
            let exe_name = agent.exe.as_deref().unwrap_or("");
            let run = match &exe_path {
                Some(p) => format!("'{}'", p.replace('\'', "'\\''")),
                None => exe_name.to_string(),
            };
            let cont = if resume {
                agent
                    .resume
                    .as_deref()
                    .map(|r| format!(" {}", r))
                    .unwrap_or_default()
            } else {
                String::new()
            };
            let body = if let Some(ref template) = agent.command {
                let mut s = template.replace("{exe}", &format!("{}{}", run, cont));
                for key in [
                    "dsNeedKey",
                    "dsGetKey",
                    "dsPrompt",
                    "dsSaved",
                    "dsNoKey",
                    "dsOpening",
                ] {
                    s = s.replace(&format!("{{{}}}", key), i18n::t(lang, key));
                }
                s
            } else if !cont.is_empty() {
                format!(
                    "t0=$(date +%s); {}{}; rc=$?; t1=$(date +%s); if [ $rc -ne 0 ] && [ $((t1 - t0)) -lt 15 ]; then {}; fi",
                    run, cont, run
                )
            } else {
                run
            };
            format!("{}; exec {} -i", body, quoted_shell)
        };

        let label = if install {
            agent
                .install
                .as_ref()
                .map(|i| i.cmd.clone())
                .unwrap_or_default()
        } else {
            let base = exe_path
                .clone()
                .or_else(|| agent.exe.clone())
                .unwrap_or_else(|| shell.clone());
            let mut l = base;
            if resume {
                if let Some(ref r) = agent.resume {
                    l.push_str(&format!(" {}", r));
                }
            }
            l
        };

        (posix_shell().to_string(), vec!["-c".into(), invoke], label)
    }
}

pub fn run_shell_capture(cmd_str: &str) -> String {
    let cwd = config::config_dir();
    #[cfg(windows)]
    {
        let mut cmd = Command::new("powershell.exe");
        cmd.args(["-NoLogo", "-NonInteractive", "-Command", cmd_str])
            .current_dir(&cwd)
            .env_clear()
            .envs(shell_env())
            .creation_flags(CREATE_NO_WINDOW);
        match cmd.output() {
            Ok(out) => String::from_utf8_lossy(&out.stdout).into_owned(),
            Err(_) => String::new(),
        }
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new(posix_shell());
        cmd.args(["-c", cmd_str])
            .current_dir(&cwd)
            .env_clear()
            .envs(shell_env());
        match cmd.output() {
            Ok(out) => String::from_utf8_lossy(&out.stdout).into_owned(),
            Err(_) => String::new(),
        }
    }
}
