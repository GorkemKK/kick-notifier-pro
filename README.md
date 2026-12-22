<div align="center">
  <img src="public/logo.png" alt="Kick Notifier Pro Logo" width="120" />

  # Kick Notifier Pro

  *Lightweight Windows desktop app that monitors Kick streamers and sends instant, focus-safe notifications when they go live.*

  [Download Latest Release](https://github.com/GorkemKK/kick-notifier-pro/releases/latest) | [Report Bug](https://github.com/GorkemKK/kick-notifier-pro/issues) | [Request Feature](https://github.com/GorkemKK/kick-notifier-pro/issues)

  <br />

  ![Tauri v2](https://img.shields.io/badge/Tauri_v2-24C8DB?style=for-the-badge&logo=tauri&logoColor=white)
  ![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
  ![React](https://img.shields.io/badge/React_18-20232A?style=for-the-badge&logo=react&logoColor=61DAFB)
  ![Platform](https://img.shields.io/badge/Platform-Windows-0078D6?style=for-the-badge&logo=windows&logoColor=white)
  ![License](https://img.shields.io/badge/License-MIT-yellow?style=for-the-badge)
</div>

---

## v2.0.0 Performance & Architecture Leap

Migrated from **Electron** to **Tauri v2 + Native Rust** while preserving the exact React + Tailwind + Framer Motion UI.

| Metric | Electron (v1.1.8) | Tauri v2 + Rust (v2.0.0) |
| :--- | :---: | :---: |
| **Idle RAM (in system tray)** | ~150–300+ MB | **~12.8 MB Working Set** (**~2.6 MB Private**) |
| **WebView2 processes in tray** | 4–5 Chromium processes | **0** *(window destroyed on close)* |
| **Executable / Disk size** | ~372 MB unpacked / ~100 MB setup | **~6.6 MB single `.exe`** |
| **Hidden browser workers** | 3 always-open `BrowserWindow`s | **0** *(native Rust `curl.exe` HTTP/JSON)* |

---

## Why?

Many Kick users miss streams from their favorite creators because they either forget to check or don't want to rely on bloated browser extensions or heavy Electron apps.

**Kick Notifier Pro v2** sits quietly in your system tray consuming **~12.8 MB RAM**, monitors your tracked channels in Rust, and alerts you the instant a streamer goes live — **without ever Alt+Tabbing or stealing focus from fullscreen games**.

---

## Features

| Feature | Status |
| :--- | :---: |
| **Live Stream Detection (Rust background poller)** | ✅ |
| **Zero-Focus-Steal Transparent Toast (Fullscreen/Game-Safe)** | ✅ |
| **Transient (5s, Top-Most) & Persistent Notification Styles** | ✅ |
| **10 Custom Embedded Notification Sounds + Trash SFX (`rodio`)** | ✅ |
| **GitHub Releases Auto-Updater (Background + Manual)** | ✅ |
| **System Tray Integration (Destroys WebView2 on Close)** | ✅ |
| **Glassmorphism UI & Dynamic Sorting** | ✅ |
| **Verified Channel Badges & Follower Counts** | ✅ |
| **Live Search Auto-Suggestions (with stale-request guard)** | ✅ |
| **Streamer Muting & Remembered Mute History** | ✅ |
| **Single-Instance Protection** | ✅ |
| **Automatic Config Migration from v1.x (Electron)** | ✅ |
| **Windows Startup (`--tray` silent launch)** | ✅ |
| **Bilingual Support** | EN / TR |

---

## Download

Get the latest version and start tracking your favorite streamers immediately!

[**Download Latest Windows Release (.exe)**](https://github.com/GorkemKK/kick-notifier-pro/releases/latest)

> [!NOTE]
> **Windows SmartScreen Warning**
> Since this is an open-source project without a paid code signing certificate, Windows Defender SmartScreen might show a blue warning saying "Windows protected your PC" on the first launch. Simply click **More info** -> **Run anyway**. This is completely normal for indie open-source apps.

---

## What Changed in v2.0.0

### Removed Unnecessary Code
- Removed broken **Kick account linking / OAuth / CDP debugger network interception / following-page DOM scraping** (`kick-login-sync`, `kick-logout`, `kick-sync-results`).
- Removed **3 always-open hidden Chromium worker `BrowserWindow`s** and renderer-side `setInterval` polling.
- Removed Electron IPC/preload boilerplate, `electron-builder`, `electron-store`, and `electron-updater` dependencies.

### Bug Fixes & Hardening
- **Wrong streamer race fixed:** Eliminated reused hidden `BrowserWindow` reading stale JSON from previous channels.
- **Search JS injection fixed:** Replaced `executeJavaScript('fetch(...${query}...)')` with native Rust HTTP requests and strict slug/URL validation.
- **IPC listener leak fixed:** Replaced Electron's broken `on()`/`off()` wrapper with Tauri event `listen()` + proper `unlisten()` cleanup.
- **Polling overwrite race fixed:** Rust owns `config.json` and `state.json` atomically; adding, muting, or removing a channel during a poll cycle can no longer be overwritten.
- **`checkInterval` 32-bit overflow fixed:** Clamped polling interval to `1–60` minutes.
- **`followers_count` string parsing fixed:** Handles Kick v2 returning numeric fields as JSON strings.
- **Delete sound (`macemptytrash.mp3`) fixed:** Re-encoded the mislabeled MP4/AAC file to a genuine MP3 and added a unit test decoding all 11 embedded sounds.
- **Tray reopen / WebView2 deadlock fixed:** Created windows off the UI event handler thread with atomic guards and natural `close()` teardown.
- **Transparent toast background fixed:** Enabled `.transparent(true)`, `.shadow(false)`, and RGBA `(0,0,0,0)` background on the toast window.
- **Game-safe notifications:** Applied Win32 `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` + `SW_SHOWNOACTIVATE` so fullscreen apps and games never lose focus.
- **Single-instance lock & safe updates:** Added `tauri-plugin-single-instance` and a GitHub Releases updater restricted strictly to `https://github.com/GorkemKK/kick-notifier-pro/releases/download/*.exe`.
- **UI polish:** Wider 2-column card grid on `1000–1279px` windows, avatar `onError` fallbacks, null-safe `toLocaleString()`, React `ErrorBoundary`, and proper `useRef` timer cleanup.

---

## Screenshots

<div align="center">
  <img width="986" height="686" alt="image" src="https://github.com/user-attachments/assets/0b73f43d-7e9f-4cb2-a199-b6cdeee2534b" />
</div>

<details>
<summary>Click to see more screenshots</summary>
<br>
  <img width="990" height="689" alt="image" src="https://github.com/user-attachments/assets/219dc7ce-89e4-4cc6-a180-4d5fc4659362" />
  <img width="989" height="686" alt="image" src="https://github.com/user-attachments/assets/ae23fbbc-c6cd-4e20-8657-f773aca0e354" />
  <img width="991" height="695" alt="image" src="https://github.com/user-attachments/assets/abaa5a3e-eff4-457d-bb39-d152abf070df" />
  <img width="994" height="689" alt="image" src="https://github.com/user-attachments/assets/9091fc3d-721a-4fcd-963e-fe9d9c41e0e5" />
</details>

---

## Architecture

```mermaid
graph TD;
    Kick_API[Kick.com API v2] --> |Native curl.exe JSON| Rust_Poller[Rust Background Poller];
    Rust_Poller --> |Atomic JSON| Store["%APPDATA%/kick-notifier/"];
    Rust_Poller --> |Offline -> Live| Toast[No-Focus Transparent Toast];
    Rust_Poller --> |Embedded MP3| Rodio[Rodio Audio Engine];
    Rust_Poller -.-> |streamers-updated event| WebView["React UI (Destroyed When Closed)"];
    Tray[System Tray Icon] --> |Click: Spawn On-Demand| WebView;
    Updater[GitHub Releases Updater] --> |HTTPS API| GitHub[GitHub Releases];
```

---

## Tech Stack

**Frontend:** TypeScript, React 18, TailwindCSS, Framer Motion, Lucide Icons, Vite
**Backend:** Tauri v2, Rust, `rodio` (embedded MP3 playback), `windows-sys` (`WS_EX_NOACTIVATE` toast), `winreg` (autostart), `tauri-plugin-single-instance`

---

## Project Structure

```text
kick-notifier-pro/
├── src/                      # React + Tailwind + Framer Motion UI
│   ├── components/
│   │   ├── NotificationToast.tsx
│   │   └── SettingsModal.tsx
│   ├── App.tsx
│   ├── locales.ts
│   └── main.tsx
├── src-tauri/                # Native Rust backend
│   ├── assets/               # Embedded icons & MP3 sounds
│   ├── capabilities/
│   ├── icons/
│   ├── src/
│   │   ├── autostart.rs      # Windows HKCU Run (--tray)
│   │   ├── config.rs         # Atomic config/state & v1.x auto-import
│   │   ├── i18n.rs           # TR/EN translations
│   │   ├── kick.rs           # Kick v2 channel & search client
│   │   ├── main.rs           # Tauri setup, tray & IPC commands
│   │   ├── notify.rs         # No-focus transparent toast window
│   │   ├── poller.rs         # Background polling & backoff loop
│   │   ├── sound.rs          # Rodio embedded MP3 player
│   │   └── updater.rs        # GitHub Releases auto-updater
│   ├── Cargo.toml
│   └── tauri.conf.json
├── public/                   # Frontend public assets
└── package.json
```

---

## Development

Prerequisites: **Node.js**, **Rust (`rustup`)**, and **Visual Studio C++ Build Tools** (Windows).

```bash
# 1. Clone the repository
git clone https://github.com/GorkemKK/kick-notifier-pro.git
cd kick-notifier-pro

# 2. Install frontend dependencies
npm install

# 3. Run unit tests (Rust)
cd src-tauri && cargo test && cd ..

# 4. Run in development mode
npx tauri dev

# 5. Build single portable release executable
npx tauri build --no-bundle
```

Output binary: `src-tauri/target/release/kick-notifier.exe`

---

## License

This project is open-source and available under the [MIT License](LICENSE). Feel free to fork, modify, and improve it!
