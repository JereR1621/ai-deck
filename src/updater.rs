// Comprobacion ligera de nuevas versiones en GitHub Releases (sin crates TLS extra).
use crate::agents;

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub tag: String,
    pub url: String,
}

pub fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let clean = s.trim().trim_start_matches('v').trim_start_matches('V');
    let base = clean.split('-').next()?;
    let mut parts = base.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(remote_tag: &str, current_version: &str) -> bool {
    match (parse_semver(remote_tag), parse_semver(current_version)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

pub fn check_latest_release() -> Option<UpdateInfo> {
    let current = env!("CARGO_PKG_VERSION");

    #[cfg(windows)]
    let script = "try { \
        $r = Invoke-RestMethod -Uri 'https://api.github.com/repos/JereR1621/ai-deck/releases/latest' \
        -Headers @{ 'User-Agent' = 'ai-deck' } -TimeoutSec 10; \
        if ($r.tag_name) { \"$($r.tag_name)`t$($r.html_url)\" } \
        } catch {}";

    #[cfg(not(windows))]
    let script = "curl -fsS --max-time 10 -H 'User-Agent: ai-deck' \
        https://api.github.com/repos/JereR1621/ai-deck/releases/latest 2>/dev/null";

    let out = agents::run_shell_capture(script);
    let trimmed = out.trim();
    if trimmed.is_empty() {
        return None;
    }

    #[cfg(windows)]
    let (tag, url) = trimmed.split_once('\t')?;

    #[cfg(not(windows))]
    let (tag_owned, url_owned) = {
        let v: serde_json::Value = serde_json::from_str(trimmed).ok()?;
        let t = v.get("tag_name")?.as_str()?.to_string();
        let u = v.get("html_url")?.as_str()?.to_string();
        (t, u)
    };
    #[cfg(not(windows))]
    let (tag, url) = (tag_owned.as_str(), url_owned.as_str());

    if is_newer(tag, current) {
        Some(UpdateInfo {
            tag: tag.trim().to_string(),
            url: url.trim().to_string(),
        })
    } else {
        None
    }
}
