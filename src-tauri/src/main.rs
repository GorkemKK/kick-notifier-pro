#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod config;
mod i18n;
mod kick;
mod notify;
mod poller;
mod sound;
mod updater;

use config::{
    load_or_import_config, load_state, log_line, merge_views, now_unix, save_config, save_state,
    FrontendSettings, StreamerConfig, StreamerState, StreamerView,
};
use i18n::t;
use kick::SearchResult;
use poller::{run_poll_cycle, spawn_poller, update_tray_ui, AppShared, PollerCommand};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder};

type SharedState = Arc<Mutex<AppShared>>;
const LOGO_BYTES: &[u8] = include_bytes!("../assets/logo.png");
static CREATING_MAIN: AtomicBool = AtomicBool::new(false);

fn open_or_create_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return;
    }

    if CREATING_MAIN
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    // Create the WebView2 window off the UI event handler thread to avoid COM STA deadlocks on Windows
    let app_clone = app.clone();
    std::thread::spawn(move || {
        let builder =
            WebviewWindowBuilder::new(&app_clone, "main", WebviewUrl::App("index.html".into()))
                .title("Kick Notifier")
                .inner_size(1000.0, 700.0)
                .min_inner_size(820.0, 560.0)
                .decorations(false)
                .center();

        match builder.build() {
            Ok(win) => {
                let _ = win.set_focus();
            }
            Err(e) => {
                log_line(&format!("window: failed to create main window: {e}"));
            }
        }
        CREATING_MAIN.store(false, Ordering::SeqCst);
    });
}

fn load_tray_image() -> Image<'static> {
    let img = image::load_from_memory(LOGO_BYTES)
        .expect("embedded logo.png must decode")
        .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let (w, h) = img.dimensions();
    Image::new_owned(img.into_raw(), w, h)
}

#[tauri::command]
fn get_streamers(shared: State<'_, SharedState>) -> Vec<StreamerView> {
    let guard = shared.lock().unwrap();
    merge_views(&guard.cfg, &guard.state)
}

#[tauri::command]
async fn refresh_now(
    app: AppHandle,
    shared: State<'_, SharedState>,
) -> Result<Vec<StreamerView>, String> {
    let shared_arc = Arc::clone(shared.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let (_, views) = run_poll_cycle(&app, &shared_arc);
        views
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn add_streamer(
    app: AppHandle,
    shared: State<'_, SharedState>,
    slug: String,
    is_muted: Option<bool>,
) -> Result<StreamerView, String> {
    let clean = slug.trim().to_lowercase();
    if !kick::is_valid_slug(&clean) {
        return Err("Invalid slug".to_string());
    }

    let info = tauri::async_runtime::spawn_blocking(move || kick::fetch_channel(&clean))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;

    let (view, cfg_to_save, state_to_save, should_notify, sound_enabled, notif_style, lang, sound_file) = {
        let mut guard = shared.lock().unwrap();
        let slug_key = info.slug.to_lowercase();

        if let Some(existing) = guard
            .cfg
            .streamers
            .iter()
            .find(|s| s.slug.eq_ignore_ascii_case(&slug_key))
        {
            let st = guard.state.get(&slug_key).cloned().unwrap_or_default();
            return Ok(StreamerView {
                slug: existing.slug.clone(),
                username: existing.username.clone(),
                profile_pic: existing.profile_pic.clone(),
                is_live: st.is_live,
                viewers: st.viewers,
                title: st.title,
                category: st.category,
                followers: st.followers,
                is_verified: st.is_verified,
                is_muted: existing.is_muted,
            });
        }

        let muted = is_muted.unwrap_or(false)
            || guard
                .cfg
                .settings
                .muted_history
                .iter()
                .any(|m| m.eq_ignore_ascii_case(&slug_key));

        guard.cfg.streamers.push(StreamerConfig {
            slug: slug_key.clone(),
            username: info.username.clone(),
            profile_pic: info.profile_pic.clone(),
            is_muted: muted,
        });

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

        update_tray_ui(&app, &guard);

        let view = StreamerView {
            slug: info.slug.clone(),
            username: info.username.clone(),
            profile_pic: info.profile_pic.clone(),
            is_live: info.is_live,
            viewers: info.viewers,
            title: info.title.clone(),
            category: info.category.clone(),
            followers: info.followers,
            is_verified: info.is_verified,
            is_muted: muted,
        };

        (
            view,
            guard.cfg.clone(),
            guard.state.clone(),
            info.is_live && !muted && guard.cfg.settings.notifications_enabled,
            guard.cfg.settings.sound_enabled,
            guard.cfg.settings.notification_style,
            guard.cfg.settings.language,
            guard.cfg.settings.sound_file.clone(),
        )
    };

    save_config(&cfg_to_save)?;
    save_state(&state_to_save)?;

    if should_notify {
        notify::show_live_notification(
            &app,
            &view.slug,
            &view.username,
            &view.title,
            &view.category,
            &view.profile_pic,
            notif_style,
            lang,
        );
        if sound_enabled {
            let _ = sound::play_async(&sound_file);
        }
    }

    Ok(view)
}

#[tauri::command]
fn remove_streamer(
    app: AppHandle,
    shared: State<'_, SharedState>,
    slug: String,
) -> Result<Vec<StreamerView>, String> {
    let key = slug.trim().to_lowercase();
    let (views, cfg_to_save, state_to_save, play_sfx) = {
        let mut guard = shared.lock().unwrap();
        guard.cfg.streamers.retain(|s| !s.slug.eq_ignore_ascii_case(&key));
        guard.state.remove(&key);
        update_tray_ui(&app, &guard);
        (
            merge_views(&guard.cfg, &guard.state),
            guard.cfg.clone(),
            guard.state.clone(),
            guard.cfg.settings.sound_enabled,
        )
    };

    save_config(&cfg_to_save)?;
    save_state(&state_to_save)?;

    if play_sfx {
        let _ = sound::play_async("macemptytrash.mp3");
    }

    Ok(views)
}

#[tauri::command]
fn toggle_mute(
    shared: State<'_, SharedState>,
    slug: String,
) -> Result<Vec<StreamerView>, String> {
    let key = slug.trim().to_lowercase();
    let (views, cfg_to_save) = {
        let mut guard = shared.lock().unwrap();
        let mut new_muted = None;
        for s in &mut guard.cfg.streamers {
            if s.slug.eq_ignore_ascii_case(&key) {
                s.is_muted = !s.is_muted;
                new_muted = Some(s.is_muted);
                break;
            }
        }
        if let Some(m) = new_muted {
            guard
                .cfg
                .settings
                .muted_history
                .retain(|h| !h.eq_ignore_ascii_case(&key));
            if m {
                guard.cfg.settings.muted_history.push(key);
            }
        }
        (merge_views(&guard.cfg, &guard.state), guard.cfg.clone())
    };
    save_config(&cfg_to_save)?;
    Ok(views)
}

#[tauri::command]
async fn search_streamers(query: String) -> Result<Vec<SearchResult>, String> {
    let q = query.trim().to_string();
    if q.len() < 2 {
        return Ok(Vec::new());
    }
    tauri::async_runtime::spawn_blocking(move || kick::search_channels(&q))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_settings(shared: State<'_, SharedState>) -> FrontendSettings {
    let guard = shared.lock().unwrap();
    guard.cfg.settings.to_frontend()
}

#[tauri::command]
fn set_settings(
    app: AppHandle,
    shared: State<'_, SharedState>,
    settings: FrontendSettings,
) -> Result<(), String> {
    let (cfg_to_save, autostart_enabled, tx) = {
        let mut guard = shared.lock().unwrap();
        guard.cfg.settings.apply_frontend(settings);
        update_tray_ui(&app, &guard);
        (
            guard.cfg.clone(),
            guard.cfg.settings.start_at_login,
            guard.poller_tx.clone(),
        )
    };
    save_config(&cfg_to_save)?;
    autostart::apply(autostart_enabled);
    let _ = tx.send(PollerCommand::Reload);
    Ok(())
}

#[tauri::command]
fn open_external(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") {
        return Err("Only https:// URLs are allowed".to_string());
    }
    open::that(trimmed).map_err(|e| e.to_string())
}

#[tauri::command]
fn play_sound(sound_file: String) {
    let _ = sound::play_async(&sound_file);
}

#[tauri::command]
fn get_pending_notification() -> Option<notify::PendingNotification> {
    notify::get_pending()
}

#[tauri::command]
fn notification_ready(app: AppHandle) {
    notify::reveal_without_focus(&app);
}

#[tauri::command]
async fn check_for_updates() -> Result<updater::UpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(updater::check_latest)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn download_update(
    app: AppHandle,
    download_url: String,
    asset_name: String,
    asset_size: u64,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        updater::download_update(&app, &download_url, &asset_name, asset_size).map(|_| ())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn install_update(app: AppHandle) -> Result<(), String> {
    updater::install_and_restart(&app)
}

fn main() {
    if std::env::args().any(|a| a == "--check-update") {
        match updater::check_latest() {
            Ok(info) => {
                if let Ok(json) = serde_json::to_string_pretty(&info) {
                    println!("{json}");
                }
            }
            Err(e) => {
                println!("ERROR: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    let start_in_tray = std::env::args().any(|a| a == "--tray");

    let (cfg, _) = load_or_import_config();
    let initial_state = load_state();
    let (poller_tx, poller_rx) = mpsc::channel::<PollerCommand>();

    let shared: SharedState = Arc::new(Mutex::new(AppShared {
        cfg,
        state: initial_state,
        poller_tx,
        tray_open_item: None,
        tray_check_item: None,
        tray_quit_item: None,
    }));

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            open_or_create_main_window(app);
        }))
        .manage(Arc::clone(&shared))
        .invoke_handler(tauri::generate_handler![
            get_streamers,
            refresh_now,
            add_streamer,
            remove_streamer,
            toggle_mute,
            search_streamers,
            get_settings,
            set_settings,
            open_external,
            play_sound,
            get_pending_notification,
            notification_ready,
            check_for_updates,
            download_update,
            install_update,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            let (lang, start_at_login) = {
                let guard = shared.lock().unwrap();
                (
                    guard.cfg.settings.language,
                    guard.cfg.settings.start_at_login,
                )
            };

            autostart::apply(start_at_login);

            let item_open = MenuItem::with_id(app, "open", t(lang, "open_manager"), true, None::<&str>)?;
            let item_check = MenuItem::with_id(app, "check", t(lang, "check_now"), true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let item_quit = MenuItem::with_id(app, "quit", t(lang, "quit"), true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&item_open, &item_check, &sep, &item_quit])?;

            {
                let mut guard = shared.lock().unwrap();
                guard.tray_open_item = Some(item_open);
                guard.tray_check_item = Some(item_check);
                guard.tray_quit_item = Some(item_quit);
            }

            let shared_for_menu = Arc::clone(&shared);
            TrayIconBuilder::with_id("main-tray")
                .icon(load_tray_image())
                .menu(&menu)
                .tooltip("Kick Notifier")
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "open" => open_or_create_main_window(app),
                    "check" => {
                        if let Ok(guard) = shared_for_menu.lock() {
                            let _ = guard.poller_tx.send(PollerCommand::CheckNow);
                        }
                    }
                    "quit" => {
                        if let Ok(guard) = shared_for_menu.lock() {
                            let _ = guard.poller_tx.send(PollerCommand::Quit);
                        }
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                    | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } => {
                        open_or_create_main_window(tray.app_handle());
                    }
                    _ => {}
                })
                .build(app)?;

            spawn_poller(handle.clone(), Arc::clone(&shared), poller_rx);

            // Background update check shortly after launch (non-blocking)
            let handle_upd = handle.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(10));
                if let Ok(info) = updater::check_latest() {
                    if info.update_available {
                        log_line(&format!("updater: new version available: v{}", info.latest_version));
                        use tauri::Emitter;
                        let _ = handle_upd.emit("update-available", &info);
                    }
                }
            });

            if !start_in_tray {
                open_or_create_main_window(&handle);
            }

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Tauri application");

    app.run(|_app_handle, event| {
        if let RunEvent::ExitRequested { api, code, .. } = event {
            // Keep tray + poller alive when the WebView2 window is destroyed
            if code.is_none() {
                api.prevent_exit();
            }
        }
    });
}
