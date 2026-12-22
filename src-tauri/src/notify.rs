use crate::config::{log_line, Language, NotificationStyle};
use crate::i18n::t;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, SetWindowLongPtrW, ShowWindow, GWL_EXSTYLE, SW_SHOWNOACTIVATE,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

const TOAST_W: f64 = 340.0;
const TOAST_H: f64 = 104.0;
const MARGIN: f64 = 20.0;
const TRANSIENT_SECS: u64 = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingNotification {
    pub title: String,
    pub body: String,
    pub icon: String,
    pub slug: String,
    pub style: NotificationStyle,
    pub lang: Language,
}

static PENDING: Mutex<Option<PendingNotification>> = Mutex::new(None);
static NOTIF_GEN: AtomicU64 = AtomicU64::new(0);

pub fn get_pending() -> Option<PendingNotification> {
    PENDING.lock().ok().and_then(|g| g.clone())
}

pub fn show_live_notification(
    app: &AppHandle,
    slug: &str,
    username: &str,
    title: &str,
    category: &str,
    icon: &str,
    style: NotificationStyle,
    lang: Language,
) {
    let heading = format!("{username} {}", t(lang, "live_suffix"));
    let line1 = if title.trim().is_empty() {
        category.to_string()
    } else if category.trim().is_empty() {
        title.to_string()
    } else {
        format!("{title} - {category}")
    };
    let body = if line1.trim().is_empty() {
        t(lang, "just_chatting").to_string()
    } else {
        line1
    };

    show_toast_window(
        app,
        PendingNotification {
            title: heading,
            body,
            icon: icon.to_string(),
            slug: slug.to_string(),
            style,
            lang,
        },
    );
}

fn show_toast_window(app: &AppHandle, notif: PendingNotification) {
    let gen = NOTIF_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let is_transient = notif.style == NotificationStyle::Transient;

    if let Ok(mut slot) = PENDING.lock() {
        *slot = Some(notif);
    }

    // Spawn a worker thread: calling WebviewWindowBuilder::build() synchronously on the Windows UI
    // thread can deadlock WebView2's CreateCoreWebView2Controller.
    let app_clone = app.clone();
    std::thread::spawn(move || {
        if let Some(existing) = app_clone.get_webview_window("notification") {
            let _ = existing.close();
            std::thread::sleep(Duration::from_millis(120));
        }

        if NOTIF_GEN.load(Ordering::SeqCst) != gen {
            return;
        }

        let (x, y) = compute_bottom_right(&app_clone);

        let builder = WebviewWindowBuilder::new(
            &app_clone,
            "notification",
            WebviewUrl::App("index.html?mode=notification".into()),
        )
        .title("Kick Notifier Toast")
        .inner_size(TOAST_W, TOAST_H)
        .position(x, y)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .background_color(tauri::window::Color(0, 0, 0, 0))
        .resizable(false)
        .skip_taskbar(true)
        .focused(false)
        .always_on_top(is_transient)
        .visible(false);

        match builder.build() {
            Ok(win) => {
                // Make the window non-activating and hidden from Alt+Tab so fullscreen games are NEVER disturbed
                if let Ok(hwnd_raw) = win.hwnd() {
                    let hwnd = hwnd_raw.0 as HWND;
                    unsafe {
                        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                        let new_style =
                            ex_style | (WS_EX_NOACTIVATE as isize) | (WS_EX_TOOLWINDOW as isize);
                        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);
                    }
                }
            }
            Err(e) => {
                log_line(&format!("notify: failed to create toast window: {e}"));
                return;
            }
        }

        if is_transient {
            std::thread::sleep(Duration::from_secs(TRANSIENT_SECS));
            if NOTIF_GEN.load(Ordering::SeqCst) != gen {
                return;
            }
            if let Some(win) = app_clone.get_webview_window("notification") {
                let _ = win.close();
            }
        }
    });
}

/// Reveals the notification window WITHOUT activating it or stealing focus.
pub fn reveal_without_focus(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("notification") {
        if let Ok(hwnd_raw) = win.hwnd() {
            let hwnd = hwnd_raw.0 as HWND;
            unsafe {
                let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                let new_style =
                    ex_style | (WS_EX_NOACTIVATE as isize) | (WS_EX_TOOLWINDOW as isize);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }
}

fn compute_bottom_right(app: &AppHandle) -> (f64, f64) {
    if let Ok(Some(monitor)) = app.primary_monitor() {
        let scale = monitor.scale_factor();
        let wa = monitor.work_area();
        let wx = wa.position.x as f64 / scale;
        let wy = wa.position.y as f64 / scale;
        let ww = wa.size.width as f64 / scale;
        let wh = wa.size.height as f64 / scale;
        return (
            (wx + ww - TOAST_W - MARGIN).max(wx),
            (wy + wh - TOAST_H - MARGIN).max(wy),
        );
    }
    (1540.0, 920.0)
}
