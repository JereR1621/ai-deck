// Sondeo de consumo / cuota por agente, ejecutado en paralelo con cwd = CONFIG_DIR.
use crate::agents::{self, AgentDef};
use crate::config;
use chrono::Local;
use regex::Regex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct UsagePart {
    pub key: Option<String>,
    pub raw_label: Option<String>,
    pub value: String,
}

#[derive(Debug, Clone)]
pub enum UsageDetail {
    Balance {
        currency: String,
        granted: String,
        topped: String,
    },
    Spent {
        total: String,
    },
    Raw(String),
}

#[derive(Debug, Clone)]
pub struct UsageRow {
    pub id: String,
    pub title: String,
    pub unit: String,
    pub parts: Vec<UsagePart>,
    pub detail: Option<UsageDetail>,
    pub error_key: Option<String>,
    pub error_raw: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UsageReport {
    pub rows: Vec<UsageRow>,
    pub hhmm: String,
}

pub fn has_usage_probe(id: &str) -> bool {
    matches!(id, "claude" | "agy" | "deepseek" | "opencode")
}

fn probe_claude() -> UsageRow {
    let out = agents::run_shell_capture("claude -p \"/usage\"");
    let re_ses = Regex::new(r"(?i)Current session:\s*(\d+)%\s*used").unwrap();
    let re_wk = Regex::new(r"(?i)Current week[^:]*:\s*(\d+)%\s*used").unwrap();
    let ses = re_ses.captures(&out).and_then(|c| c.get(1)).map(|m| m.as_str().to_string());
    let wk = re_wk.captures(&out).and_then(|c| c.get(1)).map(|m| m.as_str().to_string());

    if ses.is_none() && wk.is_none() {
        return err_row("claude", "CLAUDE", "noUsageData");
    }
    let mut parts = Vec::new();
    if let Some(s) = ses {
        parts.push(UsagePart {
            key: Some("session".into()),
            raw_label: None,
            value: format!("{}%", s),
        });
    }
    if let Some(w) = wk {
        parts.push(UsagePart {
            key: Some("week".into()),
            raw_label: None,
            value: format!("{}%", w),
        });
    }
    let raw = out
        .trim()
        .lines()
        .take(3)
        .collect::<Vec<_>>()
        .join(" · ");
    UsageRow {
        id: "claude".into(),
        title: "CLAUDE".into(),
        unit: "used".into(),
        parts,
        detail: Some(UsageDetail::Raw(raw)),
        error_key: None,
        error_raw: None,
    }
}

fn probe_agy() -> UsageRow {
    let out = agents::run_shell_capture("agy -p \"/usage\"");
    let rows: Vec<Vec<String>> = out
        .lines()
        .map(|l| l.split('\t').map(|s| s.trim().to_string()).collect::<Vec<_>>())
        .filter(|r| r.len() >= 3)
        .collect();
    if rows.is_empty() {
        return err_row("agy", "ANTIGRAVITY", "noUsageData");
    }
    let re_wk = Regex::new(r"(?i)weekly").unwrap();
    let re_hr = Regex::new(r"(?i)five hour|5 hour").unwrap();
    let wk = rows.iter().find(|r| re_wk.is_match(&r[1]));
    let hr = rows.iter().find(|r| re_hr.is_match(&r[1]));

    let invert = |row: &Vec<String>| -> String {
        let rem: f64 = row[2]
            .trim_end_matches('%')
            .trim()
            .parse()
            .unwrap_or(0.0);
        format!("{:.0}%", (100.0 - rem).clamp(0.0, 100.0))
    };

    let mut parts = Vec::new();
    if let Some(r) = wk {
        parts.push(UsagePart {
            key: Some("week".into()),
            raw_label: None,
            value: invert(r),
        });
    }
    if let Some(r) = hr {
        parts.push(UsagePart {
            key: Some("fiveHour".into()),
            raw_label: None,
            value: invert(r),
        });
    }
    let raw = rows
        .iter()
        .map(|r| r.iter().take(3).cloned().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join(" · ");
    UsageRow {
        id: "agy".into(),
        title: "ANTIGRAVITY".into(),
        unit: "used".into(),
        parts,
        detail: Some(UsageDetail::Raw(raw)),
        error_key: None,
        error_raw: None,
    }
}

fn probe_deepseek() -> UsageRow {
    #[cfg(windows)]
    let script = "$k = $env:DEEPSEEK_API_KEY; \
        if (-not $k) { $k = [Environment]::GetEnvironmentVariable('DEEPSEEK_API_KEY','User') }; \
        if (-not $k) { 'NOKEY' } else { try { (Invoke-RestMethod -Uri 'https://api.deepseek.com/user/balance' \
        -Headers @{ Authorization = \"Bearer $k\" } -TimeoutSec 20) | ConvertTo-Json -Compress -Depth 5 } \
        catch { 'ERR ' + $_.Exception.Message } }";

    #[cfg(not(windows))]
    let script = "if [ -z \"$DEEPSEEK_API_KEY\" ]; then echo NOKEY; else \
        curl -fsS --max-time 20 -H \"Authorization: Bearer $DEEPSEEK_API_KEY\" \
        https://api.deepseek.com/user/balance || echo 'ERR request failed'; fi";

    let out = agents::run_shell_capture(script);
    let t = out.trim();
    if t == "NOKEY" || t.is_empty() {
        return err_row("deepseek", "DEEPSEEK", "missingKey");
    }
    if let Some(rest) = t.strip_prefix("ERR") {
        let msg: String = rest.trim().chars().take(80).collect();
        return UsageRow {
            id: "deepseek".into(),
            title: "DEEPSEEK".into(),
            unit: "balance".into(),
            parts: Vec::new(),
            detail: None,
            error_key: None,
            error_raw: Some(msg),
        };
    }

    let parsed: serde_json::Value = match serde_json::from_str(t) {
        Ok(v) => v,
        Err(_) => return err_row("deepseek", "DEEPSEEK", "badResponse"),
    };
    let info = parsed
        .get("balance_infos")
        .and_then(|v| {
            if let Some(arr) = v.as_array() {
                arr.first()
            } else if v.is_object() {
                Some(v)
            } else {
                None
            }
        });
    let Some(info) = info else {
        return err_row("deepseek", "DEEPSEEK", "noBalance");
    };
    let currency = info
        .get("currency")
        .and_then(|v| v.as_str())
        .unwrap_or("USD")
        .to_string();
    let total = val_to_string(info.get("total_balance"));
    let granted = val_to_string(info.get("granted_balance"));
    let topped = val_to_string(info.get("topped_up_balance"));

    UsageRow {
        id: "deepseek".into(),
        title: "DEEPSEEK".into(),
        unit: "balance".into(),
        parts: vec![UsagePart {
            key: None,
            raw_label: Some(currency.clone()),
            value: total,
        }],
        detail: Some(UsageDetail::Balance {
            currency,
            granted,
            topped,
        }),
        error_key: None,
        error_raw: None,
    }
}

fn val_to_string(v: Option<&serde_json::Value>) -> String {
    match v {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
        None => "0".into(),
    }
}

fn probe_opencode() -> UsageRow {
    let out = agents::run_shell_capture("opencode stats");
    let re_cost = Regex::new(r"(?i)Total Cost\s*\|?\s*\$?([\d.,]+)").unwrap();
    let re_sess = Regex::new(r"(?i)Sessions\s*\|?\s*([\d.,]+)").unwrap();
    let Some(cost) = re_cost
        .captures(&out)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
    else {
        return err_row("opencode", "OPENCODE", "noStats");
    };
    let sess = re_sess
        .captures(&out)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string());

    let mut parts = vec![UsagePart {
        key: Some("spent".into()),
        raw_label: None,
        value: format!("${}", cost),
    }];
    if let Some(s) = sess {
        parts.push(UsagePart {
            key: Some("sessions".into()),
            raw_label: None,
            value: s,
        });
    }
    UsageRow {
        id: "opencode".into(),
        title: "OPENCODE".into(),
        unit: "accumulated".into(),
        parts,
        detail: Some(UsageDetail::Spent {
            total: format!("${}", cost),
        }),
        error_key: None,
        error_raw: None,
    }
}

fn err_row(id: &str, title: &str, key: &str) -> UsageRow {
    UsageRow {
        id: id.into(),
        title: title.into(),
        unit: String::new(),
        parts: Vec::new(),
        detail: None,
        error_key: Some(key.into()),
        error_raw: None,
    }
}

pub fn read_usage_all() -> UsageReport {
    let list: Vec<AgentDef> = agents::detect_agents(Some(Duration::from_secs(60)))
        .into_iter()
        .filter(|a| a.available && has_usage_probe(&a.id))
        .collect();

    let handles: Vec<_> = list
        .into_iter()
        .map(|a| {
            std::thread::spawn(move || {
                let t0 = Instant::now();
                let row = match a.id.as_str() {
                    "claude" => probe_claude(),
                    "agy" => probe_agy(),
                    "deepseek" => probe_deepseek(),
                    "opencode" => probe_opencode(),
                    _ => err_row(&a.id, &a.title, "noUsageData"),
                };
                let what = if let Some(ref ek) = row.error_key {
                    format!("ERROR {}", ek)
                } else if let Some(ref er) = row.error_raw {
                    format!("ERROR {}", er)
                } else {
                    row.parts
                        .iter()
                        .map(|p| {
                            format!(
                                "{} {}",
                                p.key.as_deref().or(p.raw_label.as_deref()).unwrap_or(""),
                                p.value
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                config::log_info(&format!(
                    "consumo {}: {} ({}ms)",
                    a.id,
                    what,
                    t0.elapsed().as_millis()
                ));
                row
            })
        })
        .collect();

    let rows = handles
        .into_iter()
        .filter_map(|h| h.join().ok())
        .collect();

    let hhmm = Local::now().format("%H:%M").to_string();
    UsageReport { rows, hhmm }
}
