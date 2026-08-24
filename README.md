# Adminer Desktop

[![Release](https://img.shields.io/github/v/release/d86e/adminer-desktop)](https://github.com/d86e/adminer-desktop/releases)
[![Downloads](https://img.shields.io/github/downloads/d86e/adminer-desktop/total)](https://github.com/d86e/adminer-desktop/releases)
[![License](https://img.shields.io/github/license/d86e/adminer-desktop)](https://github.com/d86e/adminer-desktop/blob/main/LICENSE)

**Adminer Desktop** is a macOS desktop application that wraps [Adminer](https://www.adminer.org/) — the legendary single-file PHP database management tool (`adminer.php`) — into a native app shell built with [Tauri 2](https://tauri.app/).

No browser tab, no PHP installation, no Docker. Just download, open, and manage your databases.

> **What is Adminer?** Adminer is a full-featured database management tool written in a single PHP file by [Jakub Vrána](https://www.vrana.cz/). This project is a *desktop packaging* of Adminer, not a fork or reimplementation. All database management logic comes from the original `adminer.php` (v5.5.1).

> **🤖 AI Cockpit — MCP-Powered Interface Control.** Adminer Desktop ships with a built-in MCP (Model Context Protocol) server. Any MCP-compatible AI agent (Claude, Cline, Cursor, etc.) can remotely control the application through **three atomic tools**: read the current UI context, map all available actions, and execute URL-based navigation or form submission — all while seeing real-time interface changes. **The AI operates the UI, not the database directly.** No SQL injection, no blind queries, no text output replacing the interface. Every operation is visible, auditable, and confirmed by the user. **Note:** MCP is disabled by default for regular users — enable it via **Settings → AI Cockpit (MCP)** in the menu bar. This is the project's defining value: turning a desktop database tool into an AI-automatable workspace.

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
- **CSS deduplication & priority resolution** — the original theme's stylesheet contained ~38 selectors defined multiple times with overlapping or conflicting declarations (e.g. `td`, `th`, `#menu select`, `#content h2`, `::selection` each appeared 2–3 times). All duplicates were merged by selector: for each selector, declarations from every occurrence were combined into a single rule block, with later-source declarations overriding earlier ones where properties conflicted (respecting CSS cascade rules). Redundant or overridden values were removed, yielding a cleaner stylesheet with zero duplicate selectors and ~85% fewer bytes while preserving every visual behavior.

The result ships as `adminer.css` bundled inside the app — swap the file and rebuild to restyle the entire UI.

## Theme Switching

Toggle between the custom dark theme and Adminer's **official light theme** via the menu bar:

**Settings → Light Theme** (click to toggle)

- ☑️ **Dark** (default) — uses the customized Hydra-based dark theme from `assets/adminer-dark.css`
- ☑️ **Light** — clears `php-app/adminer.css`, loading Adminer's built-in official theme

The app auto-syncs the active CSS on launch based on your saved preference (`~/.config/adminer/settings.json`).

> **Note:** The light theme uses Adminer's default styling — no custom overrides. The dark theme is heavily customized for desktop use (see [UI & Theming](#ui--theming)).

## Features

- 🗄️ **Full Adminer feature set** — manage MySQL/MariaDB, PostgreSQL, SQLite, MS SQL, Oracle, SimpleDB, Elasticsearch and more, exactly as in the web version
- 🎨 **Dual theme support** — switch between the custom dark UI (see [UI & Theming](#ui--theming)) and Adminer's official light theme via **Settings → Light Theme** in the menu bar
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

## AI Cockpit (MCP Agentic UI Proxy)

Adminer Desktop ships with a built-in MCP (Model Context Protocol) server, allowing any MCP-compatible AI client to remotely control the interface through three atomic tools — **the AI operates the UI, not the database directly**.

### Architecture

```
┌──────────────────────────────────────────────────────┐
│           AI Client (Claude / Cline / ...)           │
│                        │                             │
│              MCP Protocol (JSON-RPC 2.0)              │
│                        ▼                             │
│  ┌─────────────────────────────────────────────┐    │
│  │         MCP HTTP Server :18789              │    │
│  │                                             │    │
│  │  mcp_get_ui_context     → Environment Sense │    │
│  │  mcp_scan_ui_elements   → Parameter Map     │    │
│  │  mcp_execute_ui_action  → URL Execution     │    │
│  └─────────────────────┬───────────────────────┘    │
│                        │                            │
│              WebView eval() JS Injection            │
│                        ▼                            │
│  ┌─────────────────────────────────────────────┐    │
│  │  adminer.js Driver Plugin (CSP bypass)      │    │
│  │  - __AI_GET_CONTEXT__   URL state parsing   │    │
│  │  - __AI_SCAN_ELEMENTS__ Parameter map gen   │    │
│  │  - __AI_DRIVER__        NAVIGATE/SUBMIT_FORM│    │
│  └─────────────────────┬───────────────────────┘    │
│                        │                            │
│              Native Adminer PHP                     │
│           localhost:45976                           │
└──────────────────────────────────────────────────────┘
```

### Three Atomic Tools

#### `mcp_get_ui_context` — Environment Awareness
Returns the complete URL environment of the current window: database connection, current table, page title, login status, etc. The AI **must** call this tool before every action to know its current position.

#### `mcp_scan_ui_elements` — Parameter Capability Map
Scans all links and forms on the current page, extracting a **four-tuple capability description**:

| Element | Description | Example |
|---------|-------------|---------|
| **Parameter/URL Pattern** | The URL shape for this capability | `select=users`, `edit=users&where[id]=5` |
| **Function** | What this URL does | View data list, edit a row |
| **UI Effect** | How the interface changes after loading | Table refreshes with filtered results |
| **Plain Language** | Interface-language description for the user | "Opened the users table data list" |

The scan also identifies all interactive forms, with each field carrying a semantic description:
```json
{
  "name": "columns[0][col]",
  "param_type": "FILTER_COLUMN",
  "user_description": "Filter column name — enter the column to filter (e.g. phone, email, name)"
},
{
  "name": "where[0][op]",
  "param_type": "FILTER_OPERATOR",
  "user_description": "Search operator — available values: = (exact match), LIKE (contains, use % as wildcard e.g. %qq.com), >, <, >=, <=, != (not equal)"
},
{
  "name": "where[0][val]",
  "param_type": "FILTER_VALUE",
  "user_description": "Search value — enter content to find. When using LIKE, % is a wildcard (%qq.com means contains qq.com, %1 means ends with 1)"
}
```

#### `mcp_execute_ui_action` — URL Execution
Two modes:

- **NAVIGATE**: Window jumps to the specified URL (equivalent to clicking a link)
- **SUBMIT_FORM**: Fill form fields and submit (equivalent to user filling a form and clicking submit)

All operations are completed via `window.location.href` — no DOM simulation clicks, no detours.

### Core Advantages

#### 1. Environment Awareness First
The AI must call `mcp_get_ui_context` before every action, confirming the current page state before making decisions. The tool description includes a complete environment understanding guide:

```
【Environment Understanding — You Must Understand What You're Operating】
You are operating a real desktop application window — Adminer Desktop.
This window contains navigation menus, data tables, forms, buttons, and other UI elements.
You are NOT directly accessing a database. You are controlling a GUI application
that the user can see and interact with in real-time.
...
```

#### 2. Semantic Field Descriptions
Every form field carries detailed descriptions including available values, wildcard usage, and correct format examples. The AI never needs to guess field meanings:

```
LIKE Operator Usage:
- Contains string: where[N][op]="LIKE", where[N][val]="%qq.com"
- Ends with: where[N][op]="LIKE", where[N][val]="%1"
- Starts with: where[N][op]="LIKE", where[N][val]="130%"
- Exact match: where[N][op]="=", where[N][val]="specific_value"

Common Mistakes (Forbidden):
- Never use "LINK" as an operator (correct is "LIKE")
- Never use "LIKE %%" format (correct is "LIKE" or "=")
- Always set both columns[N][col] AND where[N][col] together
```

#### 3. Intelligent URL Normalization
When the AI uses a `table=` URL for navigation, the system automatically converts it to a `select=` URL, jumping directly to the data view and skipping the structure page — preventing infinite loops:

```
Input:  ?server=localhost&db=d86e3&table=d86e_customer
Auto:   ?server=localhost&db=d86e3&select=d86e_customer
```

#### 4. Navigation Action Deduplication
Each table has two links on the overview page: `table=` (structure) and `select=` (data). The system automatically deduplicates, keeping only the `select=` link to prevent the AI from selecting the wrong target:

```
Before dedup: d86e_customer (table=) + d86e_customer (select=)
After dedup:  d86e_customer (select=) ← data view only
```

#### 5. UI-First Principle
The tool description explicitly constrains the AI's behavior:

```
【UI-First Principle — Remember This Always】
Your goal is to operate the interface so the user can SEE the result,
not to return data results directly to the chat.

Correct approach:
- After an operation, describe the UI change: "Page navigated to customers table, now showing 13 records"
- Tell the user WHERE to see the result: "You can see the filtered data in the right window"
- Let the user examine interface details themselves

Wrong approach:
- Never print raw data results directly to the chat
- Never copy-paste database content to the user
```

#### 6. Security Review & Text Sanitization
All parameters from the AI go through two layers of sanitization:
- Regex replacement of special characters (`;`, `|`, `&&`, etc.)
- Character escaping to prevent injection

Destructive actions (delete, modify) trigger a native confirmation dialog that the user must manually confirm.

#### 7. Operation Audit Log
Every tool call is recorded to `~/.local/share/adminer/mcp_audit.jsonl`, including timestamp, tool name, parameters, and result. Fully traceable and auditable.

#### 8. Auto-Login
When the URL carries authentication parameters, the driver auto-detects the login form and fills/submits it — no manual login needed:

```
http://localhost:45976/?server=localhost&username=root&password=xxx&db=d86e3
```

### Multi-Window Support
Cmd+N opens a new window, each with an independent WebView session and independent MCP operation context. The `window_label` parameter specifies the target window (default: `"main"`).

### Enabling MCP (AI Cockpit)

**MCP is disabled by default.** This ensures regular users who don't need AI automation aren't running unnecessary background services.

To enable MCP:

1. Click the **Settings** menu in the top menu bar
2. Click **AI Cockpit (MCP)** to toggle it on
3. A ✓ checkmark will appear next to the menu item when enabled
4. The MCP server starts automatically on port `18789`

```
┌─────────────────────────────────────────────────────┐
│  Adminer  │  File  │  Settings  │                 │
├─────────────────────────────────────────────────────┤
│  ☑ AI Cockpit (MCP)      ← Checkmark = MCP enabled │
└─────────────────────────────────────────────────────┘
```

To disable, click the menu item again — the checkmark disappears and the MCP server stops.

Settings are persisted to `~/.config/adminer/settings.json`.

### Connecting to AI Clients

**Configure in `~/.config/claude-desktop/config.json`:**
```json
{
  "mcpServers": {
    "adminer": {
      "url": "http://127.0.0.1:18789/mcp"
    }
  }
}
```

**Configure in Chatbox or any other MCP client:**
```json
{
  "mcpServers": {
    "adminer": {
      "transport": "http",
      "url": "http://127.0.0.1:18789/mcp"
    }
  }
}
```

### Usage Examples

#### Query Current Environment
```json
{ "name": "mcp_get_ui_context", "arguments": {} }
```
Returns current page title, URL, database connection status.

#### Explore Page Capabilities
```json
{ "name": "mcp_scan_ui_elements", "arguments": {} }
```
Returns all navigation actions (with parameter patterns and function descriptions) and form fields (with semantic descriptions).

#### Navigate to Table Data Page
```json
{
  "name": "mcp_execute_ui_action",
  "arguments": {
    "mode": "NAVIGATE",
    "target_url": "?server=localhost&username=root&db=d86e3&select=d86e_customer",
    "intent_justification": "View customer table data",
    "expected_ui_result": "Display the customer table data list",
    "is_destructive": false
  }
}
```

#### Multi-Condition Filter
```json
{
  "name": "mcp_execute_ui_action",
  "arguments": {
    "mode": "SUBMIT_FORM",
    "form_action": {
      "form_index": 0,
      "fields": {
        "columns[0][col]": "email",
        "where[0][col]": "email",
        "where[0][op]": "LIKE",
        "where[0][val]": "%qq.com",
        "columns[1][col]": "phone",
        "where[1][col]": "phone",
        "where[1][op]": "LIKE",
        "where[1][val]": "%1"
      }
    },
    "intent_justification": "Filter customers with email containing qq.com AND phone ending in 1",
    "expected_ui_result": "Show records matching both conditions",
    "is_destructive": false
  }
}
```

### Technical Details

| Feature | Implementation |
|---------|----------------|
| MCP Server | Tauri-embedded HTTP server, fixed port 18789, bound to 127.0.0.1 |
| Driver Deployment | Native JS plugin mechanism, `adminer.js` alongside `adminer.php`, auto-loaded per page |
| CSP Bypass | `tauri::WebviewWindow::eval()` executes JS directly, bypassing page CSP restrictions |
| Request Format | JSON-RPC 2.0, Content-Type: application/json |
| CORS | Cross-origin support, AllowOrigin: Any |
| Timeout Handling | eval_js default 30s timeout, with 5-retry mechanism |
| Session Persistence | WebView state preserved across navigation, cookies/session follow window lifecycle |

### Comparison with Alternatives

| Dimension | Traditional SQL Direct Approach | Adminer MCP Approach |
|-----------|--------------------------------|----------------------|
| Operation Target | Direct database access | UI interface manipulation |
| What User Sees | CLI output | Real interface changes |
| Parameter Safety | Manual SQL construction | URL params sanitized |
| Confirmation | None | Native confirm dialogs for destructive ops |
| Audit Trail | None | Every action logged to JSONL |
| Environment Awareness | AI unaware of current state | Required before every action |
| Multi-Condition Filter | Write SQL WHERE | Fill UI form with semantic field hints |
| Result Consistency | Varies by SQL syntax | Always matches manual operation |

---

## Credits & License

- **Adminer** — created by [Jakub Vrána](https://www.vrana.cz/), website: https://www.adminer.org/. This app bundles `adminer.php` **v5.5.1**, which is dual-licensed under the **Apache License 2.0** or **GNU GPL v2** (your choice). See the [Adminer licensing page](https://www.adminer.org/en/license/) for details.
- **Hydra Dark Theme for Adminer** — the dark UI is based on [Niyko's Hydra Dark Theme](https://github.com/Niyko/Hydra-Dark-Theme-for-Adminer) (MIT License, Copyright (c) 2020 Niyko), with custom optimizations. Its original license and attribution are preserved in the bundled `adminer.css` header.
- **Tauri** — the app shell is built with Tauri 2 (MIT/Apache-2.0).

The wrapper code in this repository (Rust shell + frontend) is released under the [Apache License 2.0](LICENSE). The bundled `adminer.php` remains under its original dual license and is the work of its respective authors.

## Disclaimer

This project is an independent desktop packaging of Adminer. It is not affiliated with or endorsed by the Adminer project or its author. The embedded PHP service listens **only** on `localhost:45976` — no external access is configured.
