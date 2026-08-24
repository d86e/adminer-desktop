//! Application settings persistence and shared state
//!
//! Manages MCP server on/off state, persisted to disk.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};

use crate::mcp_manager::McpManager;

pub const SETTINGS_FILENAME: &str = "settings.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub mcp_enabled: bool,
    pub light_theme: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        // MCP is OFF by default — regular users don't need it running
        Self { mcp_enabled: false, light_theme: false }
    }
}

/// Global application state shared across Tauri commands.
pub struct AppState {
    pub app_handle: tauri::AppHandle,
    pub settings: Mutex<AppSettings>,
    pub mcp_manager: McpManager,
}

impl AppState {
    /// Load settings from disk and apply env overrides.
    pub fn new(app_handle: tauri::AppHandle, mcp_port: u16) -> Self {
        let mut settings = AppSettings::load(&app_handle);

        // MCP_ENABLE=1 env var forces MCP on (for testing/dev)
        if std::env::var("MCP_ENABLE").ok().as_deref() == Some("1") {
            settings.mcp_enabled = true;
            eprintln!("[Settings] MCP_ENABLE=1 detected, forcing MCP on.");
        }

        Self {
            app_handle,
            settings: Mutex::new(settings),
            mcp_manager: McpManager::new(mcp_port),
        }
    }
}

impl AppSettings {
    pub fn load(app_handle: &tauri::AppHandle) -> Self {
        let path = Self::settings_path(app_handle);
        match fs::read_to_string(&path) {
            Ok(content) => match serde_json::from_str::<AppSettings>(&content) {
                Ok(s) => {
                    eprintln!("[Settings] Loaded from {}", path.display());
                    s
                }
                Err(e) => {
                    eprintln!("[Settings] Parse error {}: {}, using defaults", path.display(), e);
                    Self::default()
                }
            },
            Err(_) => {
                eprintln!(
                    "[Settings] No settings file at {}, using defaults",
                    path.display()
                );
                Self::default()
            }
        }
    }

    pub fn save(&self, app_handle: &tauri::AppHandle) -> Result<(), String> {
        let path = Self::settings_path(app_handle);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create config dir: {}", e))?;
        }
        let content =
            serde_json::to_string_pretty(self).map_err(|e| format!("Serialization error: {}", e))?;
        fs::write(&path, content).map_err(|e| format!("Write error: {}", e))?;
        eprintln!("[Settings] Saved to {}", path.display());
        Ok(())
    }

    pub fn settings_path_static(app_handle: &tauri::AppHandle) -> PathBuf {
        // Try XDG_CONFIG_HOME first
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            let p = PathBuf::from(xdg).join("adminer").join(SETTINGS_FILENAME);
            if p.parent().map(|d| fs::create_dir_all(d).is_ok()).unwrap_or(true) {
                return p;
            }
        }
        // Fallback to ~/.config/adminer/settings.json
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join(".config")
                .join("adminer")
                .join(SETTINGS_FILENAME);
        }
        // Last resort: same directory as the binary
        app_handle
            .path()
            .resource_dir()
            .map(|d| d.join(SETTINGS_FILENAME))
            .unwrap_or_default()
    }

    fn settings_path(app_handle: &tauri::AppHandle) -> PathBuf {
        Self::settings_path_static(app_handle)
    }
}

/// Tauri command: get current settings.
#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state
        .settings
        .lock()
        .map_err(|e| e.to_string())
        .map(|s| s.clone())
}

/// Tauri command: toggle MCP server.
#[tauri::command]
pub async fn toggle_mcp(
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let mut settings = state.settings.lock().map_err(|e| e.to_string())?;
    settings.mcp_enabled = enabled;
    settings.save(&state.app_handle)?;
    drop(settings);

    if enabled {
        state.mcp_manager.start(state.app_handle.clone());
        Ok(format!("MCP server started on port {}", state.mcp_manager.port()))
    } else {
        state.mcp_manager.stop();
        Ok("MCP server stopped".to_string())
    }
}

/// Tauri command: toggle light theme.
#[tauri::command]
pub async fn toggle_light_theme(
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let mut settings = state.settings.lock().map_err(|e| e.to_string())?;
    settings.light_theme = enabled;
    settings.save(&state.app_handle)?;
    drop(settings);

    // 同步 CSS 文件到 php-app/
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let assets_dir = std::path::Path::new(manifest_dir).join("assets");
    let css_dir = std::path::Path::new(manifest_dir).join("php-app");

    if enabled {
        // 淡色主题: 清空 CSS 使用官方默认
        let _ = std::fs::write(css_dir.join("adminer.css"), "");
        println!("[Settings] Applied official light theme");
    } else {
        // 暗色主题: 复制自定义 CSS
        let _ = std::fs::copy(assets_dir.join("adminer-dark.css"), css_dir.join("adminer.css"));
        println!("[Settings] Applied dark theme CSS");
    }

    // 重新加载窗口使新 CSS 生效
    if let Some(win) = state.app_handle.get_webview_window("main") {
        let _ = win.reload();
        println!("[Settings] Window reloaded for theme change");
    }

    Ok(format!("Light theme: {}", if enabled { "ON" } else { "OFF" }))
}
