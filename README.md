# Adminer Desktop

[![Release](https://img.shields.io/github/v/release/d86e/adminer-desktop)](https://github.com/d86e/adminer-desktop/releases)
[![Downloads](https://img.shields.io/github/downloads/d86e/adminer-desktop/total)](https://github.com/d86e/adminer-desktop/releases)
[![License](https://img.shields.io/github/license/d86e/adminer-desktop)](https://github.com/d86e/adminer-desktop/blob/main/LICENSE)

**Adminer Desktop** is a macOS desktop application that wraps [Adminer](https://www.adminer.org/) — the legendary single-file PHP database management tool (`adminer.php`) — into a native app shell built with [Tauri 2](https://tauri.app/).

No browser tab, no PHP installation, no Docker. Just download, open, and manage your databases.

> **What is Adminer?** Adminer is a full-featured database management tool written in a single PHP file by [Jakub Vrána](https://www.vrana.cz/). This project is a *desktop packaging* of Adminer, not a fork or reimplementation. All database management logic comes from the original `adminer.php` (v5.5.1).

## Screenshot

![Adminer Desktop main interface](3.png)

*Main interface — a heavily customized dark theme built on [Hydra Dark Theme for Adminer](https://github.com/Niyko/Hydra-Dark-Theme-for-Adminer), bundled as `adminer.css`.*

## UI & Theming

The interface is a **heavily customized dark theme** based on [Hydra Dark Theme for Adminer](https://github.com/Niyko/Hydra-Dark-Theme-for-Adminer) by Niyko (MIT License, Copyright (c) 2020 Niyko), with extensive detail-level refinements made for desktop use:

- **Zero external dependencies** — the original theme's Google Fonts imports were removed. Everything renders offline with no network calls at runtime
- **Fixed light-mode leftovers** — stray light backgrounds carried over from the original theme (`#FAFAFA`) were replaced, so the dark UI is fully consistent
- **Desktop window adaptation** — viewport sizing, scrolling behavior and layout tuned for a native app window instead of a browser tab
- **Fine-tuned interactions** — refined border radii, spacing, table row heights, button/input states and hover/focus styles across the whole UI
- **Depth & hierarchy** — card-style surfaces with soft shadows replace flat panels, improving readability of complex admin screens

The result ships as `adminer.css` bundled inside the app — swap the file and rebuild to restyle the entire UI.

## Features

- 🗄️ **Full Adminer feature set** — manage MySQL/MariaDB, PostgreSQL, SQLite, MS SQL, Oracle, SimpleDB, Elasticsearch and more, exactly as in the web version
- 🎨 **Custom dark UI** — heavily customized from the [Hydra Dark Theme for Adminer](https://github.com/Niyko/Hydra-Dark-Theme-for-Adminer) by Niyko: offline fonts, fixed light-mode leftovers, desktop-adapted layouts, fine-tuned interactions (see [UI & Theming](#ui--theming))
- 📦 **Zero dependencies** — ships with its own embedded PHP 8.3 runtime, no XAMPP / MAMP / Homebrew needed
- 🖥️ **Native macOS app** — Tauri 2 shell, native menus, Cmd+N multi-window support
- 💾 **Self-healing backend** — the embedded PHP server auto-restarts within 1 second if it ever crashes
- 🔒 **Local only** — the PHP service binds to `localhost` only; credentials stay in your session, nothing is exposed to the network

## Requirements

- macOS 12+ (Apple Silicon only — `aarch64` build)

## Installation

Download the latest `adminer_*.dmg` from [Releases](https://github.com/d86e/adminer-desktop/releases), open it and drag **Adminer** into your Applications folder.

## Build from source

### Prerequisites

- macOS with Apple Silicon
- [Rust toolchain](https://rustup.rs/)
- [Tauri CLI](https://v2.tauri.app/start/prerequisites/)
- PHP 8.x (development only, for `tauri dev`)

### Commands

```bash
# Clone the repo
git clone https://github.com/d86e/adminer-desktop.git
cd adminer-desktop

# Run in development mode (hot reload)
cargo tauri dev

# Build the release DMG
cargo tauri build
```

The DMG will be at `src-tauri/target/release/bundle/dmg/adminer_<version>_aarch64.dmg`.

## How it works

```
┌─────────────────────────────────────────┐
│              Adminer.app                │
│                                         │
│  ┌──────────────┐    ┌───────────────┐  │
│  │  Tauri 2     │    │  Embedded     │  │
│  │  WebView     │◄──►│  PHP 8.3      │  │
│  │  (frontend)  │HTTP│  server       │  │
│  └──────────────┘    │  localhost:   │  │
│                      │  45976        │  │
│                      └───────┬───────┘  │
│                              │          │
│                      ┌───────▼───────┐  │
│                      │  adminer.php  │  │
│                      │  (5.5.1)      │  │
│                      └───────────────┘  │
└─────────────────────────────────────────┘
```

1. On launch, the Rust backend spawns the bundled PHP binary as a sidecar: `php -S localhost:45976 -t php-app`
2. The Tauri WebView loads `http://localhost:45976`, which serves the original `adminer.php` (kept as `php-app/index.php` alongside its stylesheet)
3. A supervisor loop watches the PHP process and revives it 1 second after any unexpected exit
4. **File → New Window** (Cmd+N) opens additional windows, each with an independent Adminer session

### Project layout

```
src-tauri/
├── src/main.rs          # Rust entry: menu, multi-window, PHP supervisor
├── php-app/             # adminer.php (renamed index.php) + adminer.css
├── binaries/            # embedded PHP runtime (aarch64-apple-darwin)
└── tauri.conf.json      # Tauri app config
```

## Credits & License

- **Adminer** — created by [Jakub Vrána](https://www.vrana.cz/), website: https://www.adminer.org/. This app bundles `adminer.php` **v5.5.1**, which is dual-licensed under the **Apache License 2.0** or **GNU GPL v2** (your choice). See the [Adminer licensing page](https://www.adminer.org/en/license/) for details.
- **Hydra Dark Theme for Adminer** — the dark UI is based on [Niyko's Hydra Dark Theme](https://github.com/Niyko/Hydra-Dark-Theme-for-Adminer) (MIT License, Copyright (c) 2020 Niyko), with custom optimizations. Its original license and attribution are preserved in the bundled `adminer.css` header.
- **Tauri** — the app shell is built with Tauri 2 (MIT/Apache-2.0).

The wrapper code in this repository (Rust shell + frontend) is released under the [Apache License 2.0](LICENSE). The bundled `adminer.php` remains under its original dual license and is the work of its respective authors.

## Disclaimer

This project is an independent desktop packaging of Adminer. It is not affiliated with or endorsed by the Adminer project or its author. The embedded PHP service listens **only** on `localhost:45976` — no external access is configured.
