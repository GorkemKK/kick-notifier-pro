use crate::config::log_line;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const REPO: &str = "GorkemKK/kick-notifier-pro";
const ALLOWED_DOWNLOAD_PREFIX: &str =
    "https://github.com/GorkemKK/kick-notifier-pro/releases/download/";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

static DOWNLOADED_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub asset_size: u64,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub percent: u8,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
}

pub fn parse_semver(tag: &str) -> Option<(u64, u64, u64)> {
    let trimmed = tag.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

pub fn select_windows_asset(assets: &[Value]) -> Option<(String, String, u64)> {
    let mut fallback: Option<(String, String, u64)> = None;

    for asset in assets {
        let Some(name) = asset.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(url) = asset.get("browser_download_url").and_then(Value::as_str) else {
            continue;
        };
        let size = asset.get("size").and_then(Value::as_u64).unwrap_or(0);

        let lower = name.to_lowercase();
        if !lower.ends_with(".exe") || lower.contains("blockmap") {
            continue;
        }
        if !url.starts_with(ALLOWED_DOWNLOAD_PREFIX) {
            continue;
        }
        if lower.contains("setup") || lower.contains("nsis") || lower.contains("installer") {
            return Some((name.to_string(), url.to_string(), size));
        }
        if fallback.is_none() {
            fallback = Some((name.to_string(), url.to_string(), size));
        }
    }

    fallback
}

pub fn parse_release_json(body: &[u8], current_version: &str) -> Result<UpdateInfo, String> {
    let v: Value =
        serde_json::from_slice(body).map_err(|e| format!("Invalid GitHub JSON: {e}"))?;

    let tag = v
        .get("tag_name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Missing tag_name in release response".to_string())?;

    let latest_version = tag.trim().trim_start_matches(['v', 'V']).to_string();
    let update_available = is_newer(&latest_version, current_version);

    let release_url = v
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let notes = v
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let (asset_name, download_url, asset_size) = v
        .get("assets")
        .and_then(Value::as_array)
        .and_then(|arr| select_windows_asset(arr))
        .map(|(n, u, s)| (Some(n), Some(u), s))
        .unwrap_or((None, None, 0));

    Ok(UpdateInfo {
        current_version: current_version.to_string(),
        latest_version,
        update_available,
        release_url,
        asset_name,
        download_url,
        asset_size,
        notes,
    })
}

pub fn check_latest() -> Result<UpdateInfo, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let ua = format!("User-Agent: KickNotifier/{CURRENT_VERSION}");

    let mut cmd = Command::new("curl.exe");
    cmd.args([
        "-s",
        "--compressed",
        "--max-time",
        "15",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        &ua,
        "-w",
        "\n%{http_code}",
        &url,
    ]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .map_err(|e| format!("Failed to launch curl.exe: {e}"))?;

    if !output.status.success() {
        return Err(format!("Network error (curl exit {:?})", output.status.code()));
    }

    let raw = output.stdout;
    let Some(pos) = raw.iter().rposition(|&b| b == b'\n') else {
        return Err("Missing HTTP status line".to_string());
    };
    let status_str = String::from_utf8_lossy(&raw[pos + 1..]).trim().to_string();
    let status = status_str
        .parse::<u16>()
        .map_err(|_| format!("Invalid HTTP status: {status_str}"))?;
    let body = &raw[..pos];

    match status {
        404 => Err("No published release found on GitHub".to_string()),
        403 | 429 => Err("GitHub API rate limit reached, try again later".to_string()),
        200..=299 => parse_release_json(body, CURRENT_VERSION),
        other => Err(format!("GitHub API returned HTTP {other}")),
    }
}

fn sanitize_asset_name(name: &str) -> Result<String, String> {
    let base = std::path::Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "Invalid asset filename".to_string())?;
    let clean: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    if !clean.to_lowercase().ends_with(".exe") || clean.len() < 5 {
        return Err("Asset must be a valid .exe file".to_string());
    }
    Ok(clean)
}

pub fn download_update(
    app: &AppHandle,
    download_url: &str,
    asset_name: &str,
    total_bytes: u64,
) -> Result<PathBuf, String> {
    if !download_url.starts_with(ALLOWED_DOWNLOAD_PREFIX) {
        return Err("Untrusted download URL".to_string());
    }
    let clean_name = sanitize_asset_name(asset_name)?;
    let target = std::env::temp_dir().join(format!("kick-notifier-update-{clean_name}"));
    let _ = std::fs::remove_file(&target);

    let _ = app.emit(
        "update-progress",
        DownloadProgress {
            percent: 0,
            downloaded_bytes: 0,
            total_bytes,
        },
    );

    let done = Arc::new(AtomicBool::new(false));
    let done_poll = Arc::clone(&done);
    let target_poll = target.clone();
    let app_poll = app.clone();

    let progress_thread = std::thread::spawn(move || {
        while !done_poll.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(250));
            let downloaded = std::fs::metadata(&target_poll).map(|m| m.len()).unwrap_or(0);
            let percent = if total_bytes > 0 {
                ((downloaded.saturating_mul(100)) / total_bytes).min(99) as u8
            } else {
                0
            };
            let _ = app_poll.emit(
                "update-progress",
                DownloadProgress {
                    percent,
                    downloaded_bytes: downloaded,
                    total_bytes,
                },
            );
        }
    });

    let target_str = target.to_string_lossy().to_string();
    let mut cmd = Command::new("curl.exe");
    cmd.args([
        "-fSL",
        "--max-time",
        "300",
        "-o",
        &target_str,
        download_url,
    ]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let result = cmd.status();
    done.store(true, Ordering::SeqCst);
    let _ = progress_thread.join();

    match result {
        Ok(status) if status.success() => {}
        Ok(status) => {
            let _ = std::fs::remove_file(&target);
            return Err(format!("Download failed (curl exit {:?})", status.code()));
        }
        Err(e) => {
            let _ = std::fs::remove_file(&target);
            return Err(format!("Failed to start download: {e}"));
        }
    }

    let final_size = std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
    if final_size == 0 {
        let _ = std::fs::remove_file(&target);
        return Err("Downloaded file is empty".to_string());
    }

    if let Ok(mut slot) = DOWNLOADED_PATH.lock() {
        *slot = Some(target.clone());
    }

    let _ = app.emit(
        "update-progress",
        DownloadProgress {
            percent: 100,
            downloaded_bytes: final_size,
            total_bytes: final_size,
        },
    );

    log_line(&format!("updater: downloaded update to {}", target.display()));
    Ok(target)
}

pub fn install_and_restart(app: &AppHandle) -> Result<(), String> {
    let downloaded = DOWNLOADED_PATH
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .ok_or_else(|| "No downloaded update found".to_string())?;

    if !downloaded.exists() {
        return Err("Downloaded update file is missing".to_string());
    }

    let lower_name = downloaded
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    if lower_name.contains("setup") || lower_name.contains("installer") || lower_name.contains("nsis") {
        Command::new(&downloaded)
            .spawn()
            .map_err(|e| format!("Failed to launch installer: {e}"))?;
        app.exit(0);
        return Ok(());
    }

    // Portable single-exe replacement: wait for current PID, overwrite exe, relaunch
    let current_exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
    let pid = std::process::id();
    let src_escaped = downloaded.to_string_lossy().replace('\'', "''");
    let dst_escaped = current_exe.to_string_lossy().replace('\'', "''");
    let script = format!(
        "Wait-Process -Id {pid} -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 400; Copy-Item -LiteralPath '{src_escaped}' -Destination '{dst_escaped}' -Force; Start-Process -FilePath '{dst_escaped}'"
    );

    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    cmd.spawn()
        .map_err(|e| format!("Failed to launch updater helper: {e}"))?;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison() {
        assert_eq!(parse_semver("v2.0.1"), Some((2, 0, 1)));
        assert_eq!(parse_semver("2.1.0-beta.1"), Some((2, 1, 0)));
        assert_eq!(parse_semver("invalid"), None);
        assert_eq!(parse_semver("1.2"), None);
        assert!(is_newer("v2.0.1", "2.0.0"));
        assert!(is_newer("v2.1.0-beta", "2.0.0"));
        assert!(!is_newer("v1.1.8", "2.0.0"));
        assert!(!is_newer("v2.0.0", "2.0.0"));
    }

    #[test]
    fn asset_selection() {
        let assets = vec![
            serde_json::json!({
                "name": "Kick-Notifier-Setup-2.0.1.exe.blockmap",
                "browser_download_url": "https://github.com/GorkemKK/kick-notifier-pro/releases/download/v2.0.1/Kick-Notifier-Setup-2.0.1.exe.blockmap",
                "size": 100
            }),
            serde_json::json!({
                "name": "evil.exe",
                "browser_download_url": "https://evil.example/evil.exe",
                "size": 500
            }),
            serde_json::json!({
                "name": "Kick-Notifier-Setup-2.0.1.exe",
                "browser_download_url": "https://github.com/GorkemKK/kick-notifier-pro/releases/download/v2.0.1/Kick-Notifier-Setup-2.0.1.exe",
                "size": 6500000
            }),
        ];
        let picked = select_windows_asset(&assets).unwrap();
        assert_eq!(picked.0, "Kick-Notifier-Setup-2.0.1.exe");
        assert_eq!(picked.2, 6500000);

        let portable = vec![serde_json::json!({
            "name": "kick-notifier.exe",
            "browser_download_url": "https://github.com/GorkemKK/kick-notifier-pro/releases/download/v2.0.1/kick-notifier.exe",
            "size": 6200000
        })];
        assert_eq!(select_windows_asset(&portable).unwrap().0, "kick-notifier.exe");
    }

    #[test]
    fn parses_github_release_json() {
        let json = br#"{
            "tag_name": "v2.0.1",
            "html_url": "https://github.com/GorkemKK/kick-notifier-pro/releases/tag/v2.0.1",
            "body": "Bug fixes",
            "assets": [
                {
                    "name": "kick-notifier.exe",
                    "browser_download_url": "https://github.com/GorkemKK/kick-notifier-pro/releases/download/v2.0.1/kick-notifier.exe",
                    "size": 6400000
                }
            ]
        }"#;
        let info = parse_release_json(json, "2.0.0").unwrap();
        assert!(info.update_available);
        assert_eq!(info.latest_version, "2.0.1");
        assert_eq!(info.asset_name.as_deref(), Some("kick-notifier.exe"));
        assert_eq!(info.asset_size, 6400000);
    }
}
