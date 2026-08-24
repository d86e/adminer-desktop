use std::sync::Mutex;
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    Manager, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_shell::{process::CommandEvent, ShellExt};
use tracing::info;

mod safety;
mod filter;
mod mcp;
mod mcp_manager;
mod settings;

use settings::{AppSettings, AppState};
use mcp_manager::McpManager;

/// adminer.js 驱动插件内容（通过 include_str 内嵌，避免 CSP nonce 问题）
const ADMINER_JS: &str = include_str!("../php-app/adminer.js");

/// 向指定窗口注入 AI 驾驶舱驱动脚本
fn inject_driver(window: &tauri::WebviewWindow) {
    let label = window.label().to_string();
    eprintln!("[AI Cockpit] Attempting to inject driver into window: {}", label);
    let js = format!(
        r#"(function() {{
            if (window.__AI_PROXY_INITIALIZED__) return;
            {}
        }})();"#,
        ADMINER_JS
    );
    match window.eval(&js) {
        Ok(_) => {
            eprintln!("[AI Cockpit] Driver injected successfully: {}", label);
            info!("[AI Cockpit] Driver script injected into window: {}", label);
        }
        Err(e) => {
            eprintln!("[AI Cockpit] Injection failed [{}]: {}", label, e);
        }
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            settings::get_settings,
            settings::toggle_mcp,
            settings::toggle_light_theme,
        ])
        .setup(|app| {
            let handle = app.handle().clone();

            // MCP port from env, default 18789
            let mcp_port: u16 = std::env::var("MCP_PORT")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(18789);

            // 启动时同步CSS文件到php-app目录
            let settings_path = settings::AppSettings::settings_path_static(&handle);
            let apply_light_theme = std::fs::read_to_string(&settings_path)
                .ok()
                .and_then(|c| serde_json::from_str::<AppSettings>(&c).ok())
                .map(|s| s.light_theme)
                .unwrap_or(false);
            
            let assets_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
            let css_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("php-app");
            if !apply_light_theme {
                // 暗色主题：恢复自定义CSS
                let _ = std::fs::copy(assets_dir.join("adminer-dark.css"), css_dir.join("adminer.css"));
                println!("[Startup] Applied dark theme CSS");
            } else {
                // 淡色主题：清空CSS使用官方默认
                let _ = std::fs::write(css_dir.join("adminer.css"), "");
                println!("[Startup] Cleared CSS for official light theme");
            }

            // ──────────────────────────────────────
            // 1. Build menu
            // ──────────────────────────────────────

            // Read current setting to initialize checkbox state
            let settings_path = settings::AppSettings::settings_path_static(&handle);
            let mcp_enabled = std::fs::read_to_string(&settings_path)
                .ok()
                .and_then(|c| serde_json::from_str::<AppSettings>(&c).ok())
                .map(|s| s.mcp_enabled)
                .unwrap_or(false)
                || std::env::var("MCP_ENABLE").ok().as_deref() == Some("1");
            
            let light_theme = std::fs::read_to_string(&settings_path)
                .ok()
                .and_then(|c| serde_json::from_str::<AppSettings>(&c).ok())
                .map(|s| s.light_theme)
                .unwrap_or(false);

            // File menu
            let new_win_item = MenuItem::with_id(
                &handle,
                "new_window",
                "New Window",
                true,
                Some("⌘N"),
            )?;
            let file_menu = Submenu::with_items(
                &handle,
                "File",
                true,
                &[&new_win_item],
            )?;

            // Settings menu with MCP toggle checkbox
            let mcp_check_item = CheckMenuItem::with_id(
                &handle,
                "mcp_toggle",
                "AI Cockpit (MCP)",
                true,
                mcp_enabled,
                Option::<&str>::None,
            )?;
            
            // Light theme toggle checkbox
            let light_theme_check_item = CheckMenuItem::with_id(
                &handle,
                "light_theme_toggle",
                "Light Theme",
                true,
                light_theme,
                Option::<&str>::None,
            )?;

            let settings_menu = Submenu::with_items(
                &handle,
                "Settings",
                true,
                &[&mcp_check_item, &light_theme_check_item],
            )?;

            // Quit item (using predefined)
            let quit_item = PredefinedMenuItem::quit(&handle, None)?;

            // App menu (first in array = macOS app menu)
            let app_menu = Submenu::with_items(
                &handle,
                "Adminer",
                true,
                &[
                    &PredefinedMenuItem::about(
                        &handle,
                        Some("About Adminer"),
                        None,
                    )?,
                    &PredefinedMenuItem::separator(&handle)?,
                    &quit_item,
                ],
            )?;

            // Menu order: App | File | Settings
            let menu = Menu::with_items(&handle, &[&app_menu, &file_menu, &settings_menu])?;
            app.set_menu(menu)?;

            // ──────────────────────────────────────
            // 2. Listen for menu events
            // ──────────────────────────────────────
            app.on_menu_event(move |app_handle, event| {
                match event.id().as_ref() {
                    "new_window" => {
                        let win_label = format!(
                            "window_{}",
                            tauri::async_runtime::block_on(async {
                                std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .unwrap()
                                    .as_millis()
                            })
                        );

                        // Clone app_handle before moving into closure
                        let handle_clone = app_handle.clone();
                        // 检查是否需要应用淡色主题
                        let apply_light_theme = std::fs::read_to_string(&settings_path)
                            .ok()
                            .and_then(|c| serde_json::from_str::<AppSettings>(&c).ok())
                            .map(|s| s.light_theme)
                            .unwrap_or(false);
                        
                        // 启动时同步CSS文件
                        let assets_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
                        let css_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("php-app");
                        if apply_light_theme {
                            let _ = std::fs::write(css_dir.join("adminer.css"), "");
                            println!("[Startup] Cleared CSS for official light theme");
                        } else {
                            let _ = std::fs::copy(assets_dir.join("adminer-dark.css"), css_dir.join("adminer.css"));
                            println!("[Startup] Applied dark theme CSS");
                        }

                        // 先注入主题脚本，再注入驱动脚本
                        // 使用最激进的CSS覆盖策略来防止FOUC
                        let theme_js = if apply_light_theme {
                            r#"(function(){
                                window.__LIGHT_THEME__=true;
                                // 立即创建最高优先级的内联样式
                                var style = document.createElement('style');
                                style.id = '__light_theme_override__';
                                style.setAttribute('data-theme', 'light');
                                style.textContent = [
                                    'html { background-color: #ffffff !important; }',
                                    'body { background: #ffffff !important; color: #222222 !important; }',
                                    '.ltr, .nojs, .adminer { background: #ffffff !important; }',
                                    '#content, #menu, #foot, .footer { background: #ffffff !important; }',
                                    'table, th, td { background: #ffffff !important; border-color: #cccccc !important; }',
                                    'input, textarea, select { background: #ffffff !important; color: #222222 !important; }',
                                    'a { color: #888888 !important; }',
                                    '* { background-image: none !important; }'
                                ].join('\n');
                                // 插入到head的最前面
                                if (document.head.firstChild) {
                                    document.head.insertBefore(style, document.head.firstChild);
                                } else {
                                    document.head.appendChild(style);
                                }
                                // 同时设置内联样式
                                document.documentElement.style.setProperty('color-scheme', 'light');
                                document.documentElement.style.backgroundColor = '#ffffff';
                                document.body.style.backgroundColor = '#ffffff';
                                document.body.classList.add('light-theme');
                                // 淡色主题使用官方默认，无需加载自定义CSS
                            })();"#
                        } else {
                            r#"(function(){window.__LIGHT_THEME__=false;document.documentElement.style.setProperty('color-scheme', 'dark'); document.documentElement.style.backgroundColor = '#2e2b3f'; document.body.classList.remove('light-theme');var l=document.getElementById('light-theme-css');if(l)l.remove();})();"#
                        };
                        let driver_js = format!(
                            r#"(function() {{ if (window.__AI_PROXY_INITIALIZED__) return; {} }})();"#,
                            ADMINER_JS
                        );
                        
                        let theme_handle = app_handle.clone();
                        let _ = WebviewWindowBuilder::new(
                            &handle_clone,
                            &win_label,
                            WebviewUrl::App("http://localhost:45976".parse().unwrap()),
                        )
                        .title("Adminer Desktop")
                        .inner_size(1440.0, 900.0)
                        .initialization_script(theme_js)
                        .initialization_script(&driver_js)
                        .on_navigation(move |url| {
                            // 允许所有导航
                            true
                        })
                        .on_page_load(move |win, payload| {
                            // 页面开始加载时立即应用主题
                            use tauri::webview::PageLoadEvent;
                            match payload.event() {
                                PageLoadEvent::Started => {
                                    let is_light = std::fs::read_to_string(&settings::AppSettings::settings_path_static(&theme_handle))
                                        .ok()
                                        .and_then(|c| serde_json::from_str::<AppSettings>(&c).ok())
                                        .map(|s| s.light_theme)
                                        .unwrap_or(false);
                                    
                                    if is_light {
                                        // 在页面开始加载时立即注入内联样式，阻止暗色主题应用
                                        let theme_js = r#"(function(){
                                            // 立即创建内联样式，优先级高于所有外部CSS
                                            var style = document.createElement('style');
                                            style.id = '__light_theme_override__';
                                            style.textContent = [
                                                'html, body { background: #ffffff !important; }',
                                                'html { background-color: #ffffff !important; }',
                                                'body { background: #ffffff !important; color: #222222 !important; }',
                                                '* { background-image: none !important; }'
                                            ].join('\n');
                                            // 插入到head的最前面，确保优先级最高
                                            if (document.head.firstChild) {
                                                document.head.insertBefore(style, document.head.firstChild);
                                            } else {
                                                document.head.appendChild(style);
                                            }
                                            window.__LIGHT_THEME__ = true;
                                            document.documentElement.style.setProperty('color-scheme', 'light');
                                            document.body.classList.add('light-theme');
                                        })();"#;
                                        let _ = win.eval(theme_js);
                                    }
                                }
                                PageLoadEvent::Finished => {
                                    // 页面加载完成后再次确保主题正确
                                    let is_light = std::fs::read_to_string(&settings::AppSettings::settings_path_static(&theme_handle))
                                        .ok()
                                        .and_then(|c| serde_json::from_str::<AppSettings>(&c).ok())
                                        .map(|s| s.light_theme)
                                        .unwrap_or(false);
                                    
                                    if is_light {
                                        let theme_js = r#"(function(){
                                            document.documentElement.style.setProperty('color-scheme', 'light');
                                            document.documentElement.style.backgroundColor = '#ffffff';
                                            document.body.style.backgroundColor = '#ffffff';
                                            document.body.classList.add('light-theme');
                                            var style = document.getElementById('__light_theme_override__');
                                            if (!style) {
                                                style = document.createElement('style');
                                                style.id = '__light_theme_override__';
                                                style.textContent = [
                                                    'html, body { background: #ffffff !important; }',
                                                    'html { background-color: #ffffff !important; }',
                                                    'body { background: #ffffff !important; color: #222222 !important; }'
                                                ].join('\n');
                                                document.head.appendChild(style);
                                            }
                                            var cssLink = document.getElementById('light-theme-css');
                                            if (!cssLink) {
                                                cssLink = document.createElement('link');
                                                cssLink.id = 'light-theme-css';
                                                cssLink.rel = 'stylesheet';
                                                cssLink.href = ''; // 使用官方默认主题
                                                document.head.appendChild(cssLink);
                                            }
                                        })();"#;
                                        let _ = win.eval(theme_js);
                                    }
                                }
                            }
                        })
                        .build();
                    }
                    "mcp_toggle" => {
                        // Toggle MCP server
                        let path = settings::AppSettings::settings_path_static(&app_handle);
                        let current = std::fs::read_to_string(&path)
                            .ok()
                            .and_then(|c| serde_json::from_str::<AppSettings>(&c).ok())
                            .map(|s| s.mcp_enabled)
                            .unwrap_or(false);
                        let new_state = !current;

                        eprintln!("[Menu] MCP toggle -> {} (was {})", new_state, current);

                        // Save new state
                        let new_settings = AppSettings { 
                            mcp_enabled: new_state,
                            light_theme: std::fs::read_to_string(&path)
                                .ok()
                                .and_then(|c| serde_json::from_str::<AppSettings>(&c).ok())
                                .map(|s| s.light_theme)
                                .unwrap_or(false),
                        };
                        if let Some(parent) = path.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        let _ = std::fs::write(
                            &path,
                            serde_json::to_string_pretty(&new_settings).unwrap_or_default(),
                        );

                        // Get AppState and control MCP server
                        let state = app_handle.state::<AppState>();
                        if new_state {
                            state.mcp_manager.start(app_handle.clone());
                            println!("[Settings] AI Cockpit (MCP) enabled.");
                        } else {
                            state.mcp_manager.stop();
                            println!("[Settings] AI Cockpit (MCP) disabled.");
                        }
                    }
                    "light_theme_toggle" => {
                        // Toggle light theme
                        let path = settings::AppSettings::settings_path_static(&app_handle);
                        let current = std::fs::read_to_string(&path)
                            .ok()
                            .and_then(|c| serde_json::from_str::<AppSettings>(&c).ok())
                            .map(|s| s.light_theme)
                            .unwrap_or(false);
                        let new_state = !current;

                        eprintln!("[Menu] Light theme toggle -> {} (was {})", new_state, current);

                        // Save new state
                        let new_settings = AppSettings {
                            mcp_enabled: std::fs::read_to_string(&path)
                                .ok()
                                .and_then(|c| serde_json::from_str::<AppSettings>(&c).ok())
                                .map(|s| s.mcp_enabled)
                                .unwrap_or(false),
                            light_theme: new_state,
                        };
                        if let Some(parent) = path.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        let _ = std::fs::write(
                            &path,
                            serde_json::to_string_pretty(&new_settings).unwrap_or_default(),
                        );

                        // 复制对应的CSS文件（从assets目录）
                        let assets_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
                        let css_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("php-app");
                        if new_state {
                            // 切换到淡色主题：清空CSS使用官方默认
                            let _ = std::fs::write(css_dir.join("adminer.css"), "");
                            println!("[Menu] Cleared CSS for official light theme");
                        } else {
                            // 切换到暗色主题
                            let _ = std::fs::copy(assets_dir.join("adminer-dark.css"), css_dir.join("adminer.css"));
                            println!("[Menu] Applied dark theme CSS");
                        }

                        // 重新加载窗口使新CSS生效
                        if let Some(win) = app_handle.get_webview_window("main") {
                            win.reload();
                            println!("[Menu] Window reloaded to apply new theme CSS");
                        }

                        // Notify webview to apply theme
                        if let Some(win) = app_handle.get_webview_window("main") {
                            let js = if new_state {
                                "document.documentElement.style.setProperty('color-scheme', 'light'); document.body.classList.add('light-theme');"
                            } else {
                                "document.documentElement.style.setProperty('color-scheme', 'dark'); document.body.classList.remove('light-theme');"
                            };
                            // 同时通知系统切换主题
                            if new_state {
                                let _ = app_handle.set_theme(Some(tauri::Theme::Light));
                            } else {
                                let _ = app_handle.set_theme(Some(tauri::Theme::Dark));
                            }
                            let _ = win.eval(js);
                        }
                        
                        if new_state {
                            println!("[Settings] Light theme enabled.");
                        } else {
                            println!("[Settings] Light theme disabled.");
                        }
                    }
                    _ => {}
                }
            });

            // ──────────────────────────────────────
            // 3. Build AppState and persist settings
            // ──────────────────────────────────────
            let mut settings = AppSettings::load(&handle);

            if std::env::var("MCP_ENABLE").ok().as_deref() == Some("1") {
                settings.mcp_enabled = true;
                eprintln!("[Settings] MCP_ENABLE=1 detected, forcing MCP on.");
            }

            let mcp_manager = McpManager::new(mcp_port);
            let app_state = AppState {
                app_handle: handle.clone(),
                settings: Mutex::new(settings),
                mcp_manager,
            };
            app.manage(app_state);

            // Save settings and start/stop MCP based on settings
            let state = handle.state::<AppState>();
            if let Ok(s) = state.settings.lock() {
                let _ = s.save(&handle);
            }
            if state.settings.lock().unwrap().mcp_enabled {
                eprintln!("[Settings] Starting MCP server on port {}...", mcp_port);
                state.mcp_manager.start(handle.clone());
                println!(
                    "[Settings] AI Cockpit (MCP) enabled on port {}",
                    mcp_port
                );
            } else {
                println!("[Settings] MCP disabled. Enable via Settings → AI Cockpit (MCP).");
            }

            // ──────────────────────────────────────
            // 4. Background PHP service
            // ──────────────────────────────────────
            if cfg!(dev) {
                println!(
                    "[Tauri Log] Dev mode: PHP service managed by parent process, skipping."
                );
            } else {
                let php_handle = handle.clone();
                let resource_path = app.path().resource_dir().unwrap().join("php-app");

                tauri::async_runtime::spawn(async move {
                    loop {
                        let spawn_result = php_handle
                            .shell()
                            .sidecar("php")
                            .expect("Failed to create php sidecar")
                            .args(["-S", "localhost:45976", "-t"])
                            .arg(&resource_path)
                            .spawn();

                        match spawn_result {
                            Ok((mut rx, _child)) => {
                                while let Some(event) = rx.recv().await {
                                    match event {
                                        CommandEvent::Stderr(line) => {
                                            let err_msg = String::from_utf8_lossy(&line);
                                            eprintln!("[PHP Internal Error]: {}", err_msg.trim());
                                        }
                                        CommandEvent::Terminated(payload) => {
                                            eprintln!(
                                                "Warning: Embedded PHP crashed (code: {:?}), restarting in 1s...",
                                                payload.code
                                            );
                                            break;
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            Err(e) => {
                                eprintln!("Error: Failed to start PHP service: {:?}", e);
                            }
                        }

                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    }
                });
            }

            // ──────────────────────────────────────
            // 5. Apply light theme if saved
            // ──────────────────────────────────────
            let light_theme_enabled = state.settings.lock().unwrap().light_theme;
            if light_theme_enabled {
                eprintln!("[Settings] Light theme is enabled, applying to windows...");
                // 延迟 1 秒确保页面已加载
                let handle_clone = handle.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    if let Some(win) = handle_clone.get_webview_window("main") {
                        let theme_js = r#"(function(){document.documentElement.style.setProperty('color-scheme', 'light'); document.documentElement.style.backgroundColor = '#ffffff'; document.body.classList.add('light-theme');var l=document.getElementById('light-theme-css');if(!l){l=document.createElement('link');l.id='light-theme-css';l.rel='stylesheet';l.href='';document.head.appendChild(l);}})();"#;
                        let _ = win.eval(theme_js);
                        eprintln!("[Settings] Light theme applied after page load.");
                    }
                });
            }
            
            // ──────────────────────────────────────
            // 6. Inject driver into existing windows
            // ──────────────────────────────────────
            for (_label, win) in app.webview_windows() {
                inject_driver(&win);
            }

            // ──────────────────────────────────────
            // 6. Apply theme after a short delay (ensures page is loaded)
            // ──────────────────────────────────────
            let apply_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                if let Some(win) = apply_handle.get_webview_window("main") {
                    let is_light = std::fs::read_to_string(&settings::AppSettings::settings_path_static(&apply_handle))
                        .ok()
                        .and_then(|c| serde_json::from_str::<AppSettings>(&c).ok())
                        .map(|s| s.light_theme)
                        .unwrap_or(false);
                    if is_light {
                        let theme_js = r#"(function(){document.documentElement.style.setProperty('color-scheme', 'light'); document.documentElement.style.backgroundColor = '#ffffff'; document.body.classList.add('light-theme');var l=document.getElementById('light-theme-css');if(!l){l=document.createElement('link');l.id='light-theme-css';l.rel='stylesheet';l.href='';document.head.appendChild(l);}})();"#;
                        let _ = win.eval(theme_js);
                    }
                    inject_driver(&win);
                }
            });

            // ──────────────────────────────────────
            // 7. MutationObserver to detect DOM changes
            // ──────────────────────────────────────
            let observer_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                // 等待窗口创建
                tokio::time::sleep(std::time::Duration::from_millis(1000)).await;
                if let Some(win) = observer_handle.get_webview_window("main") {
                    let observer_js = r#"(function(){
                        var observer = new MutationObserver(function(mutations) {
                            var isLight = window.__LIGHT_THEME__ === true;
                            
                            if (isLight) {
                                // 确保内联样式存在
                                var style = document.getElementById('__light_theme_override__');
                                if (!style) {
                                    style = document.createElement('style');
                                    style.id = '__light_theme_override__';
                                    style.textContent = [
                                        'html, body { background: #ffffff !important; }',
                                        'html { background-color: #ffffff !important; }',
                                        'body { background: #ffffff !important; color: #222222 !important; }',
                                        '* { background-image: none !important; }'
                                    ].join('\n');
                                    document.head.appendChild(style);
                                }
                                // 确保CSS链接存在
                                var cssLink = document.getElementById('light-theme-css');
                                if (!cssLink) {
                                    cssLink = document.createElement('link');
                                    cssLink.id = 'light-theme-css';
                                    cssLink.rel = 'stylesheet';
                                    cssLink.href = '';
                                    document.head.appendChild(cssLink);
                                }
                                // 确保class存在
                                document.body.classList.add('light-theme');
                            } else {
                                var style = document.getElementById('__light_theme_override__');
                                if (style) style.remove();
                                var cssLink = document.getElementById('light-theme-css');
                                if (cssLink) cssLink.remove();
                                document.body.classList.remove('light-theme');
                            }
                        });
                        observer.observe(document.head, { childList: true, subtree: true });
                    })();"#;
                    let _ = win.eval(observer_js);
                }
            });

            // ──────────────────────────────────────
            // 8. Periodic theme check (every 200ms)
            // ──────────────────────────────────────
            let theme_check_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                    if let Some(win) = theme_check_handle.get_webview_window("main") {
                        let is_light = std::fs::read_to_string(&settings::AppSettings::settings_path_static(&theme_check_handle))
                            .ok()
                            .and_then(|c| serde_json::from_str::<AppSettings>(&c).ok())
                            .map(|s| s.light_theme)
                            .unwrap_or(false);
                        
                        // 使用CSSStyleSheet API覆盖暗色主题
                        let theme_js = if is_light {
                            r#"(function(){
                                // 添加内联样式块，优先级最高
                                var style = document.getElementById('__light_theme_override__');
                                if (!style) {
                                    style = document.createElement('style');
                                    style.id = '__light_theme_override__';
                                    style.textContent = [
                                        'html, body { background: #ffffff !important; }',
                                        'html { background-color: #ffffff !important; }',
                                        'body { background: #ffffff !important; color: #222222 !important; }',
                                        '* { background-image: none !important; }'
                                    ].join('\n');
                                    document.head.appendChild(style);
                                }
                                // 确保CSS链接存在
                                var cssLink = document.getElementById('light-theme-css');
                                if (!cssLink) {
                                    cssLink = document.createElement('link');
                                    cssLink.id = 'light-theme-css';
                                    cssLink.rel = 'stylesheet';
                                    cssLink.href = '';
                                    document.head.appendChild(cssLink);
                                }
                                document.documentElement.style.setProperty('color-scheme', 'light');
                                document.body.classList.add('light-theme');
                            })();"#
                        } else {
                            r#"(function(){
                                var style = document.getElementById('__light_theme_override__');
                                if (style) style.remove();
                                var cssLink = document.getElementById('light-theme-css');
                                if (cssLink) cssLink.remove();
                                document.documentElement.style.setProperty('color-scheme', 'dark');
                                document.body.classList.remove('light-theme');
                            })();"#
                        };
                        
                        let _ = win.eval(theme_js);
                    }
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
