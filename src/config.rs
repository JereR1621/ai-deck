// Configuracion persistente y log rotativo.
// Conserva la carpeta ~/.config/ai-hub para compatibilidad directa con v1.x.
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

static LOG_LOCK: Mutex<()> = Mutex::new(());

pub fn config_dir() -> PathBuf {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = home.join(".config").join("ai-hub");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn config_file() -> PathBuf {
    config_dir().join("config.json")
}

pub fn log_file() -> PathBuf {
    config_dir().join("ai-hub.log")
}

pub fn deepseek_key_file() -> PathBuf {
    config_dir().join("deepseek.key")
}

pub fn read_deepseek_key() -> Option<String> {
    let raw = fs::read_to_string(deepseek_key_file()).ok()?;
    let trimmed = raw.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub fn log(msg: &str, level: &str) {
    let line = format!("{} [{}] {}\n", Utc::now().to_rfc3339(), level, msg);
    if let Ok(_g) = LOG_LOCK.lock() {
        let path = log_file();
        if let Ok(meta) = fs::metadata(&path) {
            if meta.len() > 1024 * 1024 {
                let old = path.with_extension("log.old");
                let _ = fs::rename(&path, old);
            }
        }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
            let _ = f.write_all(line.as_bytes());
        }
    }
    print!("{}", line);
}

pub fn log_info(msg: &str) {
    log(msg, "INFO");
}

pub fn log_warn(msg: &str) {
    log(msg, "WARN");
}

pub fn log_err(msg: &str) {
    log(msg, "ERROR");
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomInstall {
    #[serde(rename = "howKey")]
    pub how_key: String,
    pub cmd: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomAgentConfig {
    pub id: String,
    pub title: Option<String>,
    pub exe: String,
    pub tag: Option<String>,
    pub command: Option<String>,
    pub install: Option<CustomInstall>,
    pub note: Option<String>,
    pub resume: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedWin {
    #[serde(rename = "agentId")]
    pub agent_id: String,
    pub zone: Option<usize>,
    pub rect: Option<[f32; 4]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedLayout {
    #[serde(rename = "autoGrid", default = "default_true")]
    pub auto_grid: bool,
    #[serde(default)]
    pub zones: Vec<[f32; 4]>,
    #[serde(default)]
    pub wins: Vec<SavedWin>,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
    #[serde(rename = "lastFolder")]
    pub last_folder: Option<String>,
    pub layout: Option<SavedLayout>,
    pub theme: Option<String>,
    pub palette: Option<String>,
    pub lang: Option<String>,
    #[serde(default)]
    pub agents: Vec<CustomAgentConfig>,
    #[serde(rename = "recentFolders", default)]
    pub recent_folders: Vec<String>,
    #[serde(default)]
    pub workspaces: std::collections::HashMap<String, SavedLayout>,
    #[serde(rename = "sidebarOpen", default)]
    pub sidebar_open: Option<bool>,
    #[serde(rename = "memoryFile", default)]
    pub memory_file: Option<String>,
    #[serde(rename = "workspaceMemories", default)]
    pub workspace_memories: std::collections::HashMap<String, String>,
}

pub fn read_config() -> Config {
    let path = config_file();
    match fs::read_to_string(&path) {
        Ok(raw) => {
            // Notepad y PowerShell guardan con BOM UTF-8; serde_json falla con el.
            let clean = raw.trim_start_matches('\u{feff}');
            match serde_json::from_str::<Config>(clean) {
                Ok(cfg) => cfg,
                Err(e) => {
                    log_warn(&format!("config.json ilegible: {}", e));
                    default_config()
                }
            }
        }
        Err(_) => default_config(),
    }
}

fn default_config() -> Config {
    Config {
        last_folder: dirs::home_dir().map(|p| p.to_string_lossy().into_owned()),
        ..Default::default()
    }
}

pub fn write_config(cfg: &Config) {
    let path = config_file();
    match serde_json::to_string_pretty(cfg) {
        Ok(json) => {
            if let Err(e) = fs::write(&path, json) {
                log_warn(&format!("no se pudo guardar config: {}", e));
            }
        }
        Err(e) => log_warn(&format!("error serializando config: {}", e)),
    }
}

pub fn update_prefs(theme: &str, palette: &str, lang: &str) {
    let mut cfg = read_config();
    cfg.theme = Some(theme.to_string());
    cfg.palette = Some(palette.to_string());
    cfg.lang = Some(lang.to_string());
    write_config(&cfg);
    log_info(&format!(
        "preferencias: {{\"theme\":\"{}\",\"palette\":\"{}\",\"lang\":\"{}\"}}",
        theme, palette, lang
    ));
}

pub fn update_folder(folder: &str) {
    let mut cfg = read_config();
    cfg.last_folder = Some(folder.to_string());
    cfg.recent_folders.retain(|f| f != folder);
    cfg.recent_folders.insert(0, folder.to_string());
    cfg.recent_folders.truncate(10);
    write_config(&cfg);
    log_info(&format!("carpeta elegida: {}", folder));
}

pub fn update_layout(folder: &str, layout: SavedLayout) {
    let mut cfg = read_config();
    cfg.workspaces.insert(folder.to_string(), layout.clone());
    cfg.layout = Some(layout);
    write_config(&cfg);
}

pub fn save_custom_agent(agent: CustomAgentConfig) {
    let mut cfg = read_config();
    if let Some(existing) = cfg.agents.iter_mut().find(|a| a.id == agent.id) {
        *existing = agent;
    } else {
        cfg.agents.push(agent);
    }
    write_config(&cfg);
}

pub fn delete_custom_agent(id: &str) {
    let mut cfg = read_config();
    cfg.agents.retain(|a| a.id != id);
    write_config(&cfg);
}

pub fn update_sidebar_open(open: bool) {
    let mut cfg = read_config();
    cfg.sidebar_open = Some(open);
    write_config(&cfg);
}

pub fn remove_recent_folder(folder: &str) {
    let mut cfg = read_config();
    cfg.recent_folders.retain(|f| f != folder);
    cfg.workspaces.remove(folder);
    write_config(&cfg);
}

pub fn update_workspace_memory(folder: &str, path: Option<String>) {
    let mut cfg = read_config();
    if let Some(p) = path {
        cfg.workspace_memories.insert(folder.to_string(), p.clone());
        cfg.memory_file = Some(p);
    } else {
        cfg.workspace_memories.remove(folder);
    }
    write_config(&cfg);
}
