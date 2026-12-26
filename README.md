<div align="center">
  <img src="public/logo.png" alt="Kick Notifier Pro Logo" width="110" />

  # Kick Notifier Pro

  A lightweight Windows app that notifies you when your favorite Kick streamers go live, without keeping a browser open.

  [Download Latest Release](https://github.com/GorkemKK/kick-notifier-pro/releases/latest) · [Report a Bug](https://github.com/GorkemKK/kick-notifier-pro/issues)

  <br />

  <p align="center">
    <img alt="Tauri v2" src="https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri&logoColor=white">
    <img alt="Rust" src="https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white">
    <img alt="React 18" src="https://img.shields.io/badge/React-18-20232A?logo=react&logoColor=61DAFB">
    <img alt="Tailwind CSS" src="https://img.shields.io/badge/Tailwind-CSS-38B2AC?logo=tailwindcss&logoColor=white">
    <br>
    <img alt="Windows" src="https://img.shields.io/badge/Platform-Windows-0078D6?logo=windows&logoColor=white">
    <img alt="RAM ~13 MB" src="https://img.shields.io/badge/RAM-~13%20MB-2EA44F">
    <a href="LICENSE"><img alt="License MIT" src="https://img.shields.io/badge/License-MIT-brightgreen"></a>
  </p>
</div>

### Why?

I don't want to keep a browser open just to find out when a streamer I follow goes live. So I built a small desktop app that sits quietly in the system tray and uses as little RAM as possible.

The app started out on Electron, which worked fine, but sitting at 150-300 MB in the background defeated the whole point. With v2.0.0, I moved the backend to Tauri v2 and Rust while keeping the same UI. Now it idles around 12.8 MB in the tray and ships as a single 6.6 MB executable.

### v1.1.8 (Electron) vs v2.0.0 (Tauri + Rust)

| | v1.1.8 (Electron) | v2.0.0 (Tauri v2 + Rust) |
| :--- | :---: | :---: |
| Idle RAM in tray | ~150-300 MB | ~12.8 MB working set (~2.6 MB private) |
| WebView2 / browser processes in tray | 4-5 | 0 (window is closed completely) |
| Size | ~372 MB unpacked (~100 MB setup) | ~6.6 MB single `.exe` |

### What it does

Monitors the Kick streamers you add and alerts you when they go live.

Notifications appear in the bottom-right corner with a transparent dark card. They are set up not to steal focus or Alt+Tab you out of fullscreen games. You can pick between a 5-second popup and a persistent card that stays on your desktop until you click or close it.

Comes with 10 notification sounds and a trash sound effect when you remove a streamer, all embedded inside the `.exe` and played through Rust (`rodio`).

When you close the window, the WebView2 instance is destroyed so only the tiny Rust tray process stays running. Clicking the tray icon brings the window right back.

Also includes live search suggestions, verified badges, follower counts, sorting, per-streamer muting (with mute memory), single-instance protection, silent Windows startup (`--tray`), EN/TR language support, and built-in updates from GitHub Releases.

If you were on v1.x (Electron), your streamers and settings are imported automatically on first launch.

### Screenshots

<div align="center">
  <img src="docs/screenshots/main.png" alt="Streamers" width="880" />
</div>

<br />

<div align="center">
  <img src="docs/screenshots/settings.png" alt="Settings" width="880" />
</div>

### Download

Grab the latest `kick-notifier.exe` from the [Releases page](https://github.com/GorkemKK/kick-notifier-pro/releases/latest) and run it. No installer needed.

Note on Windows SmartScreen: because this is an open-source project without a paid code-signing certificate, Windows might show a "Windows protected your PC" warning on the first launch. Click **More info** and then **Run anyway**.

### How it works

The Rust backend checks Kick's v2 API directly using `curl.exe` on your chosen interval (1 to 60 minutes) and saves state atomically to `%APPDATA%\kick-notifier\`. Account linking from v1.x was removed since it isn't needed for public channel checks and caused issues.

When a streamer transitions from offline to live and isn't muted, Rust opens a small transparent toast window with `WS_EX_NOACTIVATE` and `SW_SHOWNOACTIVATE` and plays the selected sound.

The auto-updater checks GitHub Releases directly (no `latest.yml` needed), validates that the download comes from this repo's release URLs, and handles both setup installers and single portable `.exe` replacements.

### Building from source

You need Node.js, Rust (`rustup`), and Visual Studio C++ Build Tools on Windows.

```bash
git clone https://github.com/GorkemKK/kick-notifier-pro.git
cd kick-notifier-pro
npm install
```

Run tests:

```bash
cd src-tauri && cargo test && cd ..
```

Run in dev mode:

```bash
npx tauri dev
```

Build the standalone `.exe`:

```bash
npx tauri build --no-bundle
```

The built binary will be at `src-tauri/target/release/kick-notifier.exe`.

### License

MIT License. See [LICENSE](LICENSE) for details.
