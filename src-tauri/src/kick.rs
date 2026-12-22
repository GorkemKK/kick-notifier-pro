use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const USER_AGENT: &str = "User-Agent: Chatterino7";
const KICK_CHANNEL_URL: &str = "https://kick.com/api/v2/channels";
const KICK_SEARCH_URL: &str = "https://kick.com/api/search?searched_word=";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelInfo {
    pub slug: String,
    pub username: String,
    pub profile_pic: String,
    pub is_live: bool,
    pub viewers: u64,
    pub title: String,
    pub category: String,
    pub followers: u64,
    pub is_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub slug: String,
    pub username: String,
    pub profile_pic: String,
}

#[derive(Debug, Clone)]
pub enum KickError {
    InvalidSlug,
    NotFound,
    Blocked(String),
    Network(String),
    Parse(String),
}

impl std::fmt::Display for KickError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KickError::InvalidSlug => write!(f, "Invalid slug"),
            KickError::NotFound => write!(f, "Channel not found"),
            KickError::Blocked(m) => write!(f, "Blocked: {m}"),
            KickError::Network(m) => write!(f, "Network error: {m}"),
            KickError::Parse(m) => write!(f, "Parse error: {m}"),
        }
    }
}

pub fn is_valid_slug(slug: &str) -> bool {
    let s = slug.trim();
    !s.is_empty()
        && s.len() <= 40
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn curl_get(url: &str) -> Result<(u16, Vec<u8>), KickError> {
    let mut cmd = Command::new("curl.exe");
    cmd.args([
        "-s",
        "--compressed",
        "--max-time",
        "15",
        "-H",
        "Accept: application/json",
        "-H",
        USER_AGENT,
        "-w",
        "\n%{http_code}",
        url,
    ]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .map_err(|e| KickError::Network(format!("curl failed to start: {e}")))?;

    if !output.status.success() {
        return Err(KickError::Network(format!(
            "curl exited with {:?}",
            output.status.code()
        )));
    }

    let raw = output.stdout;
    let Some(pos) = raw.iter().rposition(|&b| b == b'\n') else {
        return Err(KickError::Parse("missing HTTP status line".to_string()));
    };
    let status_str = String::from_utf8_lossy(&raw[pos + 1..]).trim().to_string();
    let status = status_str
        .parse::<u16>()
        .map_err(|_| KickError::Parse(format!("bad HTTP status: {status_str}")))?;
    let body = raw[..pos].to_vec();
    Ok((status, body))
}

pub fn fetch_channel(slug: &str) -> Result<ChannelInfo, KickError> {
    let clean = slug.trim().to_lowercase();
    if !is_valid_slug(&clean) {
        return Err(KickError::InvalidSlug);
    }
    let url = format!("{KICK_CHANNEL_URL}/{clean}");
    let (status, body) = curl_get(&url)?;

    match status {
        404 => return Err(KickError::NotFound),
        403 | 429 => {
            return Err(KickError::Blocked(format!("HTTP {status}")));
        }
        200..=299 => {}
        other => {
            return Err(KickError::Network(format!("HTTP {other}")));
        }
    }

    parse_channel_json(&body)
}

pub fn parse_channel_json(body: &[u8]) -> Result<ChannelInfo, KickError> {
    let trimmed = String::from_utf8_lossy(body);
    let t = trimmed.trim_start();
    if t.starts_with('<') {
        return Err(KickError::Blocked("HTML challenge page returned".to_string()));
    }

    let v: Value =
        serde_json::from_slice(body).map_err(|e| KickError::Parse(format!("invalid JSON: {e}")))?;

    let slug = v
        .get("slug")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| KickError::Parse("missing slug".to_string()))?
        .to_lowercase();

    let user = v.get("user");
    let username = user
        .and_then(|u| u.get("username"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(&slug)
        .to_string();

    let profile_pic = user
        .and_then(|u| u.get("profile_pic").or_else(|| u.get("profilePic")))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let livestream = v.get("livestream").filter(|ls| !ls.is_null());
    let is_live = livestream.is_some();
    let viewers = livestream
        .and_then(|ls| ls.get("viewer_count"))
        .and_then(value_as_u64)
        .unwrap_or(0);
    let title = livestream
        .and_then(|ls| ls.get("session_title"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let category = livestream
        .and_then(|ls| ls.get("categories"))
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|c| c.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let followers = v
        .get("followers_count")
        .and_then(value_as_u64)
        .or_else(|| v.get("followersCount").and_then(value_as_u64))
        .or_else(|| {
            user.and_then(|u| u.get("followers_count"))
                .and_then(value_as_u64)
        })
        .unwrap_or(0);

    let is_verified = is_verified_value(v.get("verified"))
        || v.get("is_verified").and_then(Value::as_bool).unwrap_or(false)
        || user
            .and_then(|u| u.get("is_verified"))
            .and_then(Value::as_bool)
            .unwrap_or(false);

    Ok(ChannelInfo {
        slug,
        username,
        profile_pic,
        is_live,
        viewers,
        title,
        category,
        followers,
        is_verified,
    })
}

fn value_as_u64(val: &Value) -> Option<u64> {
    match val {
        Value::Number(n) => n.as_u64().or_else(|| n.as_f64().map(|f| f.max(0.0) as u64)),
        Value::String(s) => s.trim().parse::<u64>().ok(),
        _ => None,
    }
}

fn is_verified_value(val: Option<&Value>) -> bool {
    match val {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Object(map)) => {
            if map
                .get("status")
                .and_then(Value::as_str)
                .is_some_and(|s| s.eq_ignore_ascii_case("approved"))
            {
                return true;
            }
            map.get("id").is_some_and(|id| !id.is_null())
        }
        Some(_) => false,
    }
}

pub fn search_channels(query: &str) -> Result<Vec<SearchResult>, KickError> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let url = format!("{KICK_SEARCH_URL}{}", percent_encode(q));
    let (status, body) = curl_get(&url)?;
    match status {
        403 | 429 => return Err(KickError::Blocked(format!("HTTP {status}"))),
        200..=299 => {}
        other => return Err(KickError::Network(format!("HTTP {other}"))),
    }

    let t = String::from_utf8_lossy(&body);
    if t.trim_start().starts_with('<') {
        return Err(KickError::Blocked("HTML challenge page returned".to_string()));
    }

    let v: Value =
        serde_json::from_slice(&body).map_err(|e| KickError::Parse(format!("invalid JSON: {e}")))?;

    let mut results = Vec::new();
    if let Some(arr) = v.get("channels").and_then(Value::as_array) {
        for c in arr.iter().take(8) {
            let inner = c.get("channel").unwrap_or(c);
            let Some(slug) = inner.get("slug").and_then(Value::as_str) else {
                continue;
            };
            if !is_valid_slug(slug) {
                continue;
            }
            let user = inner.get("user").or_else(|| c.get("user"));
            let username = user
                .and_then(|u| u.get("username"))
                .and_then(Value::as_str)
                .unwrap_or(slug)
                .to_string();
            let profile_pic = user
                .and_then(|u| u.get("profile_pic").or_else(|| u.get("profilePic")))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            results.push(SearchResult {
                slug: slug.to_lowercase(),
                username,
                profile_pic,
            });
        }
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_validation() {
        assert!(is_valid_slug("xqc"));
        assert!(is_valid_slug("my_channel-01"));
        assert!(!is_valid_slug(""));
        assert!(!is_valid_slug("a/b"));
        assert!(!is_valid_slug("a b"));
        assert!(!is_valid_slug("a'b"));
    }

    #[test]
    fn parses_live_with_verified_object() {
        let json = br#"{
            "slug": "TestUser",
            "followers_count": 12345,
            "verified": { "id": 99, "status": "approved" },
            "user": { "username": "TestUser", "profile_pic": "https://img/p.png" },
            "livestream": {
                "viewer_count": 4321,
                "session_title": "Playing Games",
                "categories": [{ "name": "Valorant" }]
            }
        }"#;
        let info = parse_channel_json(json).unwrap();
        assert_eq!(info.slug, "testuser");
        assert!(info.is_live);
        assert_eq!(info.viewers, 4321);
        assert_eq!(info.title, "Playing Games");
        assert_eq!(info.category, "Valorant");
        assert_eq!(info.followers, 12345);
        assert!(info.is_verified);
    }

    #[test]
    fn parses_offline_with_null_verified() {
        let json = br#"{
            "slug": "offline_guy",
            "followers_count": "50",
            "verified": null,
            "user": { "username": "OfflineGuy" },
            "livestream": null
        }"#;
        let info = parse_channel_json(json).unwrap();
        assert!(!info.is_live);
        assert_eq!(info.viewers, 0);
        assert_eq!(info.followers, 50);
        assert!(!info.is_verified);
    }

    #[test]
    fn parses_live_with_missing_categories_and_bool_verified() {
        let json = br#"{
            "slug": "nocat",
            "verified": true,
            "user": { "username": "NoCat" },
            "livestream": { "viewer_count": 7, "session_title": "Hi" }
        }"#;
        let info = parse_channel_json(json).unwrap();
        assert!(info.is_live);
        assert_eq!(info.category, "");
        assert!(info.is_verified);
    }

    #[test]
    fn detects_html_block() {
        let html = b"<!DOCTYPE html><html>Cloudflare</html>";
        assert!(matches!(parse_channel_json(html), Err(KickError::Blocked(_))));
    }
}
