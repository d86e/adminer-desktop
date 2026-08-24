//! MCP Server Manager — controls the lifecycle of the MCP HTTP server.
//!
//! Provides start/stop capabilities so the server can be toggled
//! on and off via the Settings menu.

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::Manager;
use tower_http::cors::{Any, CorsLayer};

/// Manages the MCP server lifecycle.
#[derive(Clone)]
pub struct McpManager {
    enabled: Arc<AtomicBool>,
    port: u16,
    shutdown_tx: Arc<Mutex<Option<tokio::sync::oneshot::Sender<()>>>>,
}

impl McpManager {
    pub fn new(port: u16) -> Self {
        Self {
            enabled: Arc::new(AtomicBool::new(false)),
            port,
            shutdown_tx: Arc::new(Mutex::new(None)),
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    /// Start the MCP server if not already running.
    pub fn start(&self, app_handle: tauri::AppHandle) {
        if self.is_enabled() {
            return;
        }
        self.enabled.store(true, Ordering::SeqCst);

        let port = self.port;
        let manager = self.clone();
        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
        *manager.shutdown_tx.lock().unwrap() = Some(shutdown_tx);

        tauri::async_runtime::spawn(async move {
            let audit_log_path = app_handle
                .path()
                .app_log_dir()
                .ok()
                .and_then(|p| p.to_str().map(|s| format!("{}/mcp_audit.jsonl", s)))
                .or(None);
            let state = crate::mcp::build_mcp_state(app_handle.clone(), audit_log_path);
            let state_clone = state.clone();

            let cors = CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any);

            let router = axum::Router::new()
                .route("/mcp", axum::routing::post(crate::mcp::mcp_handler))
                .with_state(state_clone)
                .layer(cors);

            let addr = format!("127.0.0.1:{}", port);
            match tokio::net::TcpListener::bind(&addr).await {
                Ok(listener) => {
                    eprintln!("[MCP Manager] Server listening on http://{}", addr);
                    println!("[MCP Manager] Server listening on http://{}", addr);
                    println!("[MCP Manager] Configure your AI client to connect to this address.");

                    let graceful_shutdown = async {
                        let _ = shutdown_rx.await;
                        eprintln!("[MCP Manager] Shutdown signal received.");
                    };

                    tokio::select! {
                        result = axum::serve(listener, router) => {
                            if let Err(e) = result {
                                eprintln!("[MCP Manager] Server error: {}", e);
                            }
                        }
                        _ = graceful_shutdown => {}
                    }
                }
                Err(e) => {
                    eprintln!("[MCP Manager] Failed to bind port {}: {}", port, e);
                    manager.enabled.store(false, Ordering::SeqCst);
                }
            }

            manager.enabled.store(false, Ordering::SeqCst);
            eprintln!("[MCP Manager] Server stopped.");
        });
    }

    /// Stop the MCP server.
    pub fn stop(&self) {
        if !self.is_enabled() {
            return;
        }
        eprintln!("[MCP Manager] Stopping MCP server...");
        self.enabled.store(false, Ordering::SeqCst);
        self.signal_shutdown();
    }

    fn signal_shutdown(&self) {
        if let Ok(mut tx) = self.shutdown_tx.lock() {
            if let Some(old) = tx.take() {
                let _ = old.send(());
            }
        }
    }
}
