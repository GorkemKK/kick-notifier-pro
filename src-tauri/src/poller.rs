use crate::config::{
    log_line, merge_views, now_unix, save_state, AppConfig, Language, RuntimeState, StreamerState,
    StreamerView,
};
use crate::i18n::t;
use crate::kick::{self, KickError};
use crate::{notify, sound};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::menu::MenuItem;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Copy)]
pub enum PollerCommand {
    CheckNow,
    Reload,
    Quit,
}

pub struct AppShared {
    pub cfg: AppConfig,
    pub state: RuntimeState,
    pub poller_tx: Sender<PollerCommand>,
    pub tray_open_item: Option<MenuItem<tauri::Wry>>,
    pub tray_check_item: Option<MenuItem<tauri::Wry>>,
    pub tray_quit_item: Option<MenuItem<tauri::Wry>>,
}

pub fn format_tooltip(lang: Language, live_count: usize) -> String {
    if live_count == 0 {
        t(lang, "tooltip_idle").to_string()
    } else {
        format!("Kick Notifier — {live_count} {}", t(lang, "tooltip_live_suffix"))
    }
}

pub fn update_tray_ui(app: &AppHandle, shared: &AppShared) {
    let live_count = shared
        .cfg
        .streamers
        .iter()
        .filter(|s| {
            shared
                .state
                .get(&s.slug.to_lowercase())
                .is_some_and(|st| st.is_live)
        })
        .count();
    let lang = shared.cfg.settings.language;
    let tip = format_tooltip(lang, live_count);

    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some(&tip));
    }
    if let Some(item) = &shared.tray_open_item {
        let _ = item.set_text(t(lang, "open_manager"));
    }
    if let Some(item) = &shared.tray_check_item {
        let _ = item.set_text(t(lang, "check_now"));
    }
    if let Some(item) = &shared.tray_quit_item {
        let _ = item.set_text(t(lang, "quit"));
    }
}

/// Runs a single poll cycle against all tracked streamers without holding the mutex across I/O.
pub fn run_poll_cycle(app: &AppHandle, shared_arc: &Arc<Mutex<AppShared>>) -> (bool, Vec<StreamerView>) {
    let (cfg_snapshot, prev_state_snapshot) = {
        let guard = shared_arc.lock().unwrap();
        (guard.cfg.clone(), guard.state.clone())
    };

    let mut blocked = false;
    let mut updates: Vec<(String, kick::ChannelInfo)> = Vec::new();

    for (idx, s) in cfg_snapshot.streamers.iter().enumerate() {
        if idx > 0 {
            std::thread::sleep(Duration::from_millis(300));
        }

        let slug_key = s.slug.to_lowercase();
        match kick::fetch_channel(&slug_key) {
            Ok(info) => {
                updates.push((slug_key, info));
            }
            Err(KickError::Blocked(m)) => {
                log_line(&format!("poller: blocked on {slug_key}: {m}"));
                blocked = true;
                break;
            }
            Err(err) => {
                log_line(&format!("poller: error fetching {slug_key}: {err}"));
            }
        }
    }

    let mut notifications: Vec<(String, String, String, String, String)> = Vec::new();
    let (views, state_to_save, notify_enabled, sound_enabled, notif_style, lang, sound_file) = {
        let mut guard = shared_arc.lock().unwrap();
        let active_slugs: std::collections::HashSet<String> = guard
            .cfg
            .streamers
            .iter()
            .map(|s| s.slug.to_lowercase())
            .collect();
        guard.state.retain(|k, _| active_slugs.contains(k));

        for (slug_key, info) in updates {
            if !active_slugs.contains(&slug_key) {
                continue; // removed while polling
            }
            let is_muted = guard
                .cfg
                .streamers
                .iter()
                .find(|s| s.slug.eq_ignore_ascii_case(&slug_key))
                .is_some_and(|s| s.is_muted);

            // Also update latest username / profile_pic in memory
            if let Some(sc) = guard
                .cfg
                .streamers
                .iter_mut()
                .find(|s| s.slug.eq_ignore_ascii_case(&slug_key))
            {
                if !info.username.is_empty() {
                    sc.username = info.username.clone();
                }
                if !info.profile_pic.is_empty() {
                    sc.profile_pic = info.profile_pic.clone();
                }
            }

            let prev = guard
                .state
                .get(&slug_key)
                .cloned()
                .or_else(|| prev_state_snapshot.get(&slug_key).cloned());
            let should_notify = match prev {
                None => false,
                Some(p) => !p.is_live && info.is_live && !is_muted,
            };

            guard.state.insert(
                slug_key,
                StreamerState {
                    is_live: info.is_live,
                    viewers: info.viewers,
                    title: info.title.clone(),
                    category: info.category.clone(),
                    followers: info.followers,
                    is_verified: info.is_verified,
                    last_checked: now_unix(),
                },
            );

            if should_notify {
                notifications.push((
                    info.slug,
                    info.username,
                    info.title,
                    info.category,
                    info.profile_pic,
                ));
            }
        }

        update_tray_ui(app, &guard);
        let views = merge_views(&guard.cfg, &guard.state);
        (
            views,
            guard.state.clone(),
            guard.cfg.settings.notifications_enabled,
            guard.cfg.settings.sound_enabled,
            guard.cfg.settings.notification_style,
            guard.cfg.settings.language,
            guard.cfg.settings.sound_file.clone(),
        )
    };

    if let Err(e) = save_state(&state_to_save) {
        log_line(&format!("poller: failed to save state.json: {e}"));
    }

    for (slug, username, title, category, profile_pic) in notifications {
        log_line(&format!("poller: {username} went live!"));
        if notify_enabled {
            notify::show_live_notification(
                app,
                &slug,
                &username,
                &title,
                &category,
                &profile_pic,
                notif_style,
                lang,
            );
        }
        if sound_enabled {
            let _ = sound::play_async(&sound_file);
        }
    }

    // No-op if the main WebView2 window is currently destroyed (in tray)
    let _ = app.emit("streamers-updated", &views);

    (blocked, views)
}

pub fn spawn_poller(
    app: AppHandle,
    shared_arc: Arc<Mutex<AppShared>>,
    rx: Receiver<PollerCommand>,
) {
    std::thread::spawn(move || {
        let mut backoff_secs: u64 = 0;

        let initial_interval = {
            let guard = shared_arc.lock().unwrap();
            let iv = u64::from(guard.cfg.settings.clamped_interval()) * 60;
            update_tray_ui(&app, &guard);
            if guard.cfg.streamers.is_empty() {
                iv
            } else {
                2
            }
        };

        let mut next_poll = Instant::now() + Duration::from_secs(initial_interval);

        loop {
            match rx.recv_timeout(Duration::from_secs(2)) {
                Ok(PollerCommand::Quit) => {
                    log_line("poller: exiting");
                    break;
                }
                Ok(PollerCommand::CheckNow) => {
                    backoff_secs = 0;
                    next_poll = Instant::now();
                }
                Ok(PollerCommand::Reload) => {
                    let guard = shared_arc.lock().unwrap();
                    update_tray_ui(&app, &guard);
                    let iv = u64::from(guard.cfg.settings.clamped_interval()) * 60;
                    let candidate = Instant::now() + Duration::from_secs(iv);
                    if candidate < next_poll {
                        next_poll = candidate;
                    }
                    continue;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            }

            if Instant::now() < next_poll {
                continue;
            }

            let (is_empty, base_secs) = {
                let guard = shared_arc.lock().unwrap();
                (
                    guard.cfg.streamers.is_empty(),
                    u64::from(guard.cfg.settings.clamped_interval()) * 60,
                )
            };

            if is_empty {
                next_poll = Instant::now() + Duration::from_secs(base_secs);
                continue;
            }

            let (blocked, _) = run_poll_cycle(&app, &shared_arc);

            if blocked {
                backoff_secs = if backoff_secs == 0 {
                    60
                } else {
                    (backoff_secs * 2).min(600)
                };
                log_line(&format!("poller: backing off for {backoff_secs}s"));
                next_poll = Instant::now() + Duration::from_secs(backoff_secs);
            } else {
                backoff_secs = 0;
                next_poll = Instant::now() + Duration::from_secs(base_secs);
            }
        }
    });
}
