use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MIN_INTERVAL_MIN: u32 = 1;
pub const MAX_INTERVAL_MIN: u32 = 60;
const MAX_LOG_BYTES: u64 = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Tr,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum NotificationStyle {
    #[default]
    Transient,
    Persistent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamerConfig {
    pub slug: String,
    pub username: String,
    #[serde(default)]
    pub profile_pic: String,
    #[serde(default)]
    pub is_muted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub check_interval_min: u32,
    pub notifications_enabled: bool,
    pub notification_style: NotificationStyle,
    pub sound_enabled: bool,
    pub sound_file: String,
    pub start_at_login: bool,
    pub language: Language,
    pub muted_history: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            check_interval_min: 2,
            notifications_enabled: true,
            notification_style: NotificationStyle::Transient,
            sound_enabled: true,
            sound_file: "1.mp3".to_string(),
            start_at_login: false,
            language: Language::Tr,
            muted_history: Vec::new(),
        }
    }
}

impl Settings {
    pub fn clamped_interval(&self) -> u32 {
        self.check_interval_min
            .clamp(MIN_INTERVAL_MIN, MAX_INTERVAL_MIN)
    }

    pub fn to_frontend(&self) -> FrontendSettings {
        FrontendSettings {
            check_interval: self.clamped_interval(),
            notifications_enabled: self.notifications_enabled,
            notification_style: self.notification_style,
            sound_enabled: self.sound_enabled,
            notification_sound: self.sound_file.clone(),
            start_at_login: self.start_at_login,
            language: self.language,
            muted_history: self.muted_history.clone(),
        }
    }

    pub fn apply_frontend(&mut self, dto: FrontendSettings) {
        self.check_interval_min = dto.check_interval.clamp(MIN_INTERVAL_MIN, MAX_INTERVAL_MIN);
        self.notifications_enabled = dto.notifications_enabled;
        self.notification_style = dto.notification_style;
        self.sound_enabled = dto.sound_enabled;
        if is_valid_sound_file(&dto.notification_sound) {
            self.sound_file = dto.notification_sound;
        }
        self.start_at_login = dto.start_at_login;
        self.language = dto.language;
        self.muted_history = dto
            .muted_history
            .into_iter()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
    }
}

/// camelCase DTO matching the React SettingsModal contract.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontendSettings {
    #[serde(default = "default_interval")]
    pub check_interval: u32,
    #[serde(default = "default_true")]
    pub notifications_enabled: bool,
    #[serde(default)]
    pub notification_style: NotificationStyle,
    #[serde(default = "default_true")]
    pub sound_enabled: bool,
    #[serde(default = "default_sound")]
    pub notification_sound: String,
    #[serde(default)]
    pub start_at_login: bool,
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub muted_history: Vec<String>,
}

fn default_interval() -> u32 {
    2
}
fn default_true() -> bool {
    true
}
fn default_sound() -> String {
    "1.mp3".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub streamers: Vec<StreamerConfig>,
    pub settings: Settings,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StreamerState {
    pub is_live: bool,
    pub viewers: u64,
    pub title: String,
    pub category: String,
    pub followers: u64,
    pub is_verified: bool,
    pub last_checked: u64,
}

/// Merged DTO sent to the React frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamerView {
    pub slug: String,
    pub username: String,
    pub profile_pic: String,
    pub is_live: bool,
    pub viewers: u64,
    pub title: String,
    pub category: String,
    pub followers: u64,
    pub is_verified: bool,
    pub is_muted: bool,
}

pub type RuntimeState = HashMap<String, StreamerState>;

pub fn merge_views(cfg: &AppConfig, state: &RuntimeState) -> Vec<StreamerView> {
    cfg.streamers
        .iter()
        .map(|s| {
            let st = state
                .get(&s.slug.to_lowercase())
                .cloned()
                .unwrap_or_default();
            StreamerView {
                slug: s.slug.clone(),
                username: s.username.clone(),
                profile_pic: s.profile_pic.clone(),
                is_live: st.is_live,
                viewers: st.viewers,
                title: st.title,
                category: st.category,
                followers: st.followers,
                is_verified: st.is_verified,
                is_muted: s.is_muted,
            }
        })
        .collect()
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("AppData").join("Roaming"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("kick-notifier");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn state_path() -> PathBuf {
    data_dir().join("state.json")
}

pub fn log_path() -> PathBuf {
    data_dir().join("log.txt")
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn log_line(msg: &str) {
    let path = log_path();
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > MAX_LOG_BYTES {
            let _ = fs::write(&path, "");
        }
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{}] {}", now_unix(), msg);
    }
}

fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| format!("serialize failed: {e}"))?;
    fs::write(&tmp, &bytes).map_err(|e| format!("write tmp failed: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| format!("rename failed: {e}"))?;
    Ok(())
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let mut normalized = cfg.clone();
    normalized.settings.check_interval_min = normalized.settings.clamped_interval();
    atomic_write_json(&config_path(), &normalized)
}

pub fn load_state() -> RuntimeState {
    let path = state_path();
    let Ok(bytes) = fs::read(&path) else {
        return HashMap::new();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

pub fn save_state(state: &RuntimeState) -> Result<(), String> {
    atomic_write_json(&state_path(), state)
}

/// Loads config.json; if missing, attempts one-time import from the Electron app config.
pub fn load_or_import_config() -> (AppConfig, Option<String>) {
    let path = config_path();
    if path.exists() {
        match fs::read(&path).and_then(|b| {
            serde_json::from_slice::<AppConfig>(&b)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
        }) {
            Ok(mut cfg) => {
                cfg.settings.check_interval_min = cfg.settings.clamped_interval();
                return (cfg, None);
            }
            Err(e) => {
                log_line(&format!("Failed to parse config.json, using defaults: {e}"));
                return (AppConfig::default(), None);
            }
        }
    }

    if let Some((imported, source)) = try_import_electron_config() {
        if let Err(e) = save_config(&imported) {
            log_line(&format!("Failed to save imported config: {e}"));
        } else {
            log_line(&format!(
                "Imported {} streamer(s) from Electron config: {}",
                imported.streamers.len(),
                source
            ));
        }
        return (imported, Some(source));
    }

    let defaults = AppConfig::default();
    let _ = save_config(&defaults);
    (defaults, None)
}

fn try_import_electron_config() -> Option<(AppConfig, String)> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from)?;
    let candidates = [
        appdata.join("Kick Notifier Pro").join("config.json"),
        appdata.join("kick-notifier-pro").join("config.json"),
    ];

    for candidate in candidates {
        if !candidate.exists() {
            continue;
        }
        let Ok(bytes) = fs::read(&candidate) else {
            continue;
        };
        let Ok(val) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        let cfg = parse_electron_config(&val);
        return Some((cfg, candidate.to_string_lossy().to_string()));
    }
    None
}

fn parse_electron_config(val: &Value) -> AppConfig {
    let mut cfg = AppConfig::default();
    let mut seen = std::collections::HashSet::new();

    if let Some(arr) = val.get("streamers").and_then(Value::as_array) {
        for item in arr {
            let Some(slug_raw) = item.get("slug").and_then(Value::as_str) else {
                continue;
            };
            let slug = slug_raw.trim().to_lowercase();
            if slug.is_empty() || !seen.insert(slug.clone()) {
                continue;
            }
            let username = item
                .get("username")
                .and_then(Value::as_str)
                .map(|s| s.to_string())
                .unwrap_or_else(|| slug.clone());
            let profile_pic = item
                .get("profile_pic")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let is_muted = item
                .get("is_muted")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            cfg.streamers.push(StreamerConfig {
                slug,
                username,
                profile_pic,
                is_muted,
            });
        }
    }

    if let Some(s) = val.get("settings").and_then(Value::as_object) {
        if let Some(interval) = s.get("checkInterval").and_then(Value::as_u64) {
            cfg.settings.check_interval_min =
                (interval as u32).clamp(MIN_INTERVAL_MIN, MAX_INTERVAL_MIN);
        }
        if let Some(v) = s.get("notificationsEnabled").and_then(Value::as_bool) {
            cfg.settings.notifications_enabled = v;
        }
        if let Some(style) = s.get("notificationStyle").and_then(Value::as_str) {
            cfg.settings.notification_style = if style.eq_ignore_ascii_case("persistent") {
                NotificationStyle::Persistent
            } else {
                NotificationStyle::Transient
            };
        }
        if let Some(v) = s.get("soundEnabled").and_then(Value::as_bool) {
            cfg.settings.sound_enabled = v;
        }
        if let Some(sound) = s.get("notificationSound").and_then(Value::as_str) {
            if is_valid_sound_file(sound) {
                cfg.settings.sound_file = sound.to_string();
            }
        }
        if let Some(v) = s.get("startAtLogin").and_then(Value::as_bool) {
            cfg.settings.start_at_login = v;
        }
        if let Some(lang) = s.get("language").and_then(Value::as_str) {
            cfg.settings.language = match lang {
                "en" => Language::En,
                _ => Language::Tr,
            };
        }
        if let Some(arr) = s.get("mutedHistory").and_then(Value::as_array) {
            cfg.settings.muted_history = arr
                .iter()
                .filter_map(Value::as_str)
                .map(|m| m.trim().to_lowercase())
                .filter(|m| !m.is_empty())
                .collect();
        }
    }

    cfg
}

pub fn is_valid_sound_file(name: &str) -> bool {
    matches!(
        name,
        "1.mp3"
            | "2.mp3"
            | "3.mp3"
            | "4.mp3"
            | "5.mp3"
            | "6.mp3"
            | "7.mp3"
            | "8.mp3"
            | "9.mp3"
            | "10.mp3"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_electron_config_leniently() {
        let json = serde_json::json!({
            "streamers": [
                { "slug": "xQc", "username": "xQc", "profile_pic": "https://a/b.png", "is_muted": true },
                { "slug": "xqc", "username": "duplicate" }
            ],
            "settings": {
                "checkInterval": 999,
                "notificationsEnabled": false,
                "notificationStyle": "native",
                "soundEnabled": true,
                "notificationSound": "5.mp3",
                "startAtLogin": true,
                "language": "en",
                "mutedHistory": ["xQc"]
            }
        });
        let cfg = parse_electron_config(&json);
        assert_eq!(cfg.streamers.len(), 1);
        assert_eq!(cfg.streamers[0].slug, "xqc");
        assert!(cfg.streamers[0].is_muted);
        assert_eq!(cfg.settings.check_interval_min, 60);
        assert!(!cfg.settings.notifications_enabled);
        assert_eq!(cfg.settings.notification_style, NotificationStyle::Transient);
        assert_eq!(cfg.settings.sound_file, "5.mp3");
        assert!(cfg.settings.start_at_login);
        assert_eq!(cfg.settings.language, Language::En);
        assert_eq!(cfg.settings.muted_history, vec!["xqc"]);
    }
}
