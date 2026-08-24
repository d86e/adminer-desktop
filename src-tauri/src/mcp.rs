//! MCP (Model Context Protocol) HTTP 服务器
//!
//! 核心设计理念：
//! AI 操控的是一个**真实的桌面应用窗口（Adminer Desktop）**，用户能看到屏幕变化。
//! AI 不需要控制鼠标——Adminer 的一切操作都是 URL 参数拼接和表单提交。
//! 但 AI 汇报给用户时，应该描述**用户看到的界面变化**，而不是 URL 技术细节。
//!
//! 工具定义存储在 assets/tool_definitions.json 中，避免 Rust 字符串转义问题。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use axum::{
    extract::State,
    http::StatusCode,
    routing::post,
    Json, Router,
};
use tower_http::cors::{CorsLayer, Any};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::Manager;
use tracing::{info, warn};

use crate::safety::verify_action_safety;
use crate::filter::sanitize_ai_output_text;

// ─────────────────────────────────────────────
// MCP JSON-RPC 2.0 协议类型
// ─────────────────────────────────────────────

#[derive(Deserialize, Debug)]
#[serde(untagged)]
enum McpRequest {
    Single(JsonRpcRequest),
    Batch(Vec<JsonRpcRequest>),
}

#[derive(Deserialize, Debug)]
struct JsonRpcRequest {
    #[allow(dead_code)]
    jsonrpc: String,
    method: String,
    #[serde(default)]
    params: Option<Value>,
    #[serde(default)]
    id: Option<Value>,
}

#[derive(Serialize, Debug)]
struct JsonRpcResponse {
    jsonrpc: String,
    result: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<Value>,
}

// ─────────────────────────────────────────────
// 工具定义
// ─────────────────────────────────────────────

/// 构建 MCP 工具定义列表。
/// 工具定义从 JSON 文件加载，避免 Rust 字符串转义问题。
fn build_tool_definitions() -> Vec<Value> {
    let raw = include_str!("../assets/tool_definitions.json");
    serde_json::from_str(raw).expect("failed to parse tool_definitions.json")
}

// ─────────────────────────────────────────────
// 共享状态
// ─────────────────────────────────────────────

#[derive(Clone)]
pub struct McpState {
    pub app_handle: tauri::AppHandle,
    pub scan_results: Arc<Mutex<HashMap<String, Value>>>,
    pub context_cache: Arc<Mutex<HashMap<String, Value>>>,
    pub audit_log_path: Option<String>,
    pub tool_definitions: Vec<Value>,
}

impl McpState {
    fn get_window(&self, window_label: &str) -> Option<tauri::WebviewWindow> {
        let all = self.app_handle.webview_windows();
        let direct = self.app_handle.get_webview_window(window_label);
        eprintln!("[MCP] get_window('{}'): all_keys={:?} direct={:?} all_empty={}", 
            window_label, all.keys().collect::<Vec<_>>(), direct.is_some(), all.is_empty());
        // 只返回精确匹配，不fallback到第一个窗口
        direct
    }

    fn validate_target_url(&self, window_label: &str, target_url: &str) -> bool {
        let results = self.scan_results.lock().unwrap();
        if let Some(scan) = results.get(window_label) {
            if let Some(nav) = scan.get("data").and_then(|d| d.get("navigation_actions")) {
                if let Some(arr) = nav.as_array() {
                    for action in arr {
                        if let Some(url) = action.get("target_url").and_then(|u| u.as_str()) {
                            if url == target_url {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        warn!(
            "target_url '{}' 未在扫描结果中匹配（window={}）",
            target_url, window_label
        );
        true
    }

    fn audit_log(&self, event: &str, payload: &Value) {
        if let Some(ref path) = self.audit_log_path {
            let timestamp = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
            let line = format!(
                "{{\"timestamp\":\"{}\",\"event\":\"{}\",\"payload\":{}}}\n",
                timestamp,
                event,
                serde_json::to_string(payload).unwrap_or_default()
            );
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                use std::io::Write;
                let _ = file.write_all(line.as_bytes());
            }
        }
    }

    async fn eval_js(&self, window_label: &str, js: &str) -> Option<String> {
        // 调试：打印可用窗口
        let all_windows: Vec<String> = self.app_handle.webview_windows().keys().cloned().collect();
        eprintln!("[MCP] eval_js label='{}' windows={:?} empty={}", window_label, all_windows, self.app_handle.webview_windows().is_empty());
        let win = self.get_window(window_label)?;
        let js_owned = js.to_string();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let tx = std::sync::Arc::new(std::sync::Mutex::new(Some(tx)));
        let tx_clone = tx.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = win.eval_with_callback(js_owned, move |result: String| {
                if let Some(s) = tx_clone.lock().unwrap().take() {
                    let _ = s.send(result);
                }
            }) {
                eprintln!("[MCP] eval_with_callback failed: {}", e);
                return;
            }
        });
        match tokio::time::timeout(std::time::Duration::from_secs(30), rx).await {
            Ok(Ok(result)) => {
                eprintln!("[MCP] eval_js('{}') 成功, result_len={}", window_label, result.len());
                Some(result)
            }
            Ok(Err(_)) => {
                eprintln!("[MCP] eval_js('{}') callback closed", window_label);
                None
            }
            Err(_) => {
                eprintln!("[MCP] eval_js('{}') TIMEOUT after 30s", window_label);
                None
            }
        }
    }
    
    /// 带重试的JS求值，用于等待驱动脚本注入完成
    async fn eval_js_with_retry(&self, window_label: &str, js: &str, max_retries: u32) -> Option<String> {
        for i in 0..max_retries {
            if let Some(result) = self.eval_js(window_label, js).await {
                // 检查是否是驱动未定义的错误
                if result.contains("__AI_GET_CONTEXT__ not defined") && i < max_retries - 1 {
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    continue;
                }
                return Some(result);
            }
            if i < max_retries - 1 {
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }
        }
        self.eval_js(window_label, js).await
    }
}

// ─────────────────────────────────────────────
// 工具处理函数
// ─────────────────────────────────────────────

async fn handle_get_ui_context_inner(state: &McpState, params: &Value) -> Value {
    let window_label = params
        .get("window_label")
        .and_then(|v| v.as_str())
        .unwrap_or("main")
        .to_string();
    let js = r#"typeof window.__AI_GET_CONTEXT__ === 'function' ? window.__AI_GET_CONTEXT__() : {status:'error',message:'__AI_GET_CONTEXT__ not defined'}"#;
    match state.eval_js_with_retry(&window_label, js, 5).await {
        Some(result_str) => {
            let parsed: Value = serde_json::from_str(&result_str)
                .unwrap_or(json!({"status":"error","message":"invalid json from eval"}));
            let mut cache = state.context_cache.lock().unwrap();
            cache.insert(window_label, parsed.clone());
            parsed
        }
        None => json!({
            "status": "error",
            "message": format!("窗口 '{}' 不存在。正确用法：window_label应为Tauri窗口标签（如'main'），不是页面标题。单窗口模式固定传 'main'。", window_label)
        }),
    }
}

async fn handle_scan_ui_elements_inner(state: &McpState, params: &Value) -> Value {
    let window_label = params
        .get("window_label")
        .and_then(|v| v.as_str())
        .unwrap_or("main")
        .to_string();
    eprintln!("[MCP] handle_scan_ui_elements_inner called, window='{}'", window_label);
    let js = r#"typeof window.__AI_SCAN_ELEMENTS__ === 'function' ? window.__AI_SCAN_ELEMENTS__() : {status:'error',message:'__AI_SCAN_ELEMENTS__ not defined'}"#;
    match state.eval_js_with_retry(&window_label, js, 3).await {
        Some(result_str) => {
            let parsed: Value = serde_json::from_str(&result_str)
                .unwrap_or(json!({"status":"error","message":"invalid json from eval"}));
            let mut results = state.scan_results.lock().unwrap();
            results.insert(window_label.clone(), parsed.clone());
            
            // 检查是否有pending_nav需要自动处理
            if let Some(data) = parsed.get("data") {
                if let Some(pending_nav) = data.get("pending_nav").and_then(|p| p.as_str()) {
                    eprintln!("[MCP] 发现pending_nav，自动导航到: {}", pending_nav);
                    return json!({
                        "status": "redirecting",
                        "message": format!("正在导航到数据页面"),
                        "target_url": pending_nav
                    });
                }
            }
            
            parsed
        }
        None => {
            json!({
            "status": "error",
            "message": format!("窗口 '{}' 不存在。正确用法：window_label应为Tauri窗口标签（如'main'），不是页面标题。单窗口模式固定传 'main'。", window_label)
        })
        }
    }
}

async fn handle_execute_ui_action_inner(state: &McpState, params: &Value) -> Value {
    let window_label = params
        .get("window_label")
        .and_then(|v| v.as_str())
        .unwrap_or("main")
        .to_string();
    let mode = params.get("mode").and_then(|v| v.as_str()).unwrap_or("");
    let target_url = params.get("target_url").and_then(|v| v.as_str()).unwrap_or("");
    let intent = params
        .get("intent_justification")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let expected = params
        .get("expected_ui_result")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    state.audit_log("execute_ui_action_start", params);

    if !verify_action_safety(&state.app_handle, params) {
        info!(
            "AI action blocked by user: {}",
            sanitize_ai_output_text(intent)
        );
        state.audit_log("execute_ui_action_blocked", params);
        return json!({
            "status": "blocked",
            "message": "用户拒绝了 AI 操作请求",
            "intent_justification": sanitize_ai_output_text(intent),
            "expected_ui_result": sanitize_ai_output_text(expected)
        });
    }

    if mode == "NAVIGATE" && !target_url.is_empty() {
        state.validate_target_url(&window_label, target_url);
    }

    let params_json = serde_json::to_string(params).unwrap_or_default();
    let js = format!(
        "typeof window.__AI_DRIVER__ === 'function' ? window.__AI_DRIVER__({}) : JSON.stringify({{status:'error',message:'__AI_DRIVER__ not defined'}})",
        params_json
    );

    let driver_result = match state.eval_js(&window_label, &js).await {
        Some(result_str) => {
            let parsed: Value = serde_json::from_str(&result_str)
                .unwrap_or(json!({"status":"error","message":"driver returned invalid json"}));
            // 兼容双层JSON：如果解析结果是string，尝试再次解析
            if let Some(s) = parsed.as_str() {
                serde_json::from_str::<Value>(s).unwrap_or(parsed)
            } else {
                parsed
            }
        }
        None => json!({"status":"error","message":"driver eval failed"}),
    };

    state.audit_log(
        "execute_ui_action_complete",
        &json!({
            "status": driver_result
                .get("status")
                .and_then(|s| s.as_str())
                .unwrap_or(""),
            "intent": sanitize_ai_output_text(intent)
        }),
    );

    let mut result = driver_result;
    if let Some(obj) = result.as_object_mut() {
        obj.insert(
            "intent_justification_sanitized".to_string(),
            json!(sanitize_ai_output_text(intent)),
        );
        obj.insert(
            "expected_ui_result_sanitized".to_string(),
            json!(sanitize_ai_output_text(expected)),
        );
    }
    result
}

// ─────────────────────────────────────────────
// MCP 请求分发
// ─────────────────────────────────────────────

async fn handle_request(state: &McpState, req: JsonRpcRequest) -> JsonRpcResponse {
    match req.method.as_str() {
        "tools/list" => JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            result: json!({"tools": state.tool_definitions.clone()}),
            id: req.id,
        },
        "tools/call" => {
            let params = req.params.unwrap_or_default();
            let tool_name = params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let tool_params = params.get("arguments").cloned().unwrap_or_default();
            let result = match tool_name {
                "mcp_get_ui_context" => {
                    handle_get_ui_context_inner(state, &tool_params).await
                }
                "mcp_scan_ui_elements" => {
                    handle_scan_ui_elements_inner(state, &tool_params).await
                }
                "mcp_execute_ui_action" => {
                    handle_execute_ui_action_inner(state, &tool_params).await
                }
                _ => json!({"error": format!("Unknown tool: {}", tool_name)}),
            };
            JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                result,
                id: req.id,
            }
        }
        "notifications/initialized" => JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            result: json!(null),
            id: None,
        },
        "initialize" => {
            // 返回服务器能力信息
            let capabilities = json!({
                "tools": {}
            });
            JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                result: json!({
                    "protocolVersion": "2024-11-05",
                    "capabilities": capabilities,
                    "serverInfo": {
                        "name": "Adminer MCP",
                        "version": "1.0.0"
                    }
                }),
                id: req.id,
            }
        }
        _ => JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            result: json!({"error": format!("Unknown method: {}", req.method)}),
            id: req.id,
        },
    }
}

// ─────────────────────────────────────────────
// HTTP 路由
// ─────────────────────────────────────────────

pub async fn mcp_handler(
    State(state): axum::extract::State<McpState>,
    body: String,
) -> (StatusCode, Json<Value>) {
    let req: McpRequest = match serde_json::from_str(&body) {
        Ok(r) => r,
        Err(e) => {
            warn!("MCP parse error: {}", e);
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "jsonrpc": "2.0",
                    "error": {"code": -32700, "message": "Parse error"},
                    "id": null
                })),
            );
        }
    };
    match req {
        McpRequest::Single(req) => {
            let resp = handle_request(&state, req).await;
            // 构建正确的JSON-RPC响应
            (StatusCode::OK, Json(json!({
                "jsonrpc": "2.0",
                "result": resp.result,
                "id": resp.id,
            })))
        }
        McpRequest::Batch(reqs) => {
            let mut results: Vec<Value> = Vec::new();
            for r in reqs {
                let resp = handle_request(&state, r).await;
                results.push(json!({
                    "jsonrpc": "2.0",
                    "result": resp.result,
                    "id": resp.id,
                }));
            }
            (StatusCode::OK, Json(json!({"results": results})))
        }
    }
}

// ─────────────────────────────────────────────
// State factory — creates McpState from AppHandle
// ─────────────────────────────────────────────

pub fn build_mcp_state(
    app_handle: tauri::AppHandle,
    audit_log_path: Option<String>,
) -> McpState {
    McpState {
        app_handle: app_handle.clone(),
        scan_results: Arc::new(Mutex::new(HashMap::new())),
        context_cache: Arc::new(Mutex::new(HashMap::new())),
        audit_log_path,
        tool_definitions: build_tool_definitions(),
    }
}

// ─────────────────────────────────────────────
// Legacy entry point (kept for compatibility)
// ─────────────────────────────────────────────

/// Spawn MCP server immediately (legacy API — prefer McpManager.start()).
pub fn spawn_mcp_server(app_handle: tauri::AppHandle, port: u16) {
    let audit_log_path = app_handle
        .path()
        .app_log_dir()
        .ok()
        .and_then(|p| p.to_str().map(|s| format!("{}/mcp_audit.jsonl", s)))
        .or(None);

    let state = build_mcp_state(app_handle, audit_log_path);
    spawn_mcp_from_state(state, port);
}

fn spawn_mcp_from_state(state: McpState, port: u16) {
    let state_clone = state.clone();
    tauri::async_runtime::spawn(async move {
        let cors = CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any);

        let router = Router::new()
            .route("/mcp", post(mcp_handler))
            .with_state(state_clone)
            .layer(cors);

        let addr = format!("127.0.0.1:{}", port);
        let listener = match tokio::net::TcpListener::bind(&addr).await {
            Ok(l) => l,
            Err(e) => {
                eprintln!("[MCP Server] Failed to bind port {}: {}", port, e);
                return;
            }
        };

        info!("[MCP Server] Started on http://{}", addr);
        println!("[MCP Server] Started on http://{}", addr);
        println!("[MCP Server] Configure your AI client to connect to this address.");

        if let Err(e) = axum::serve(listener, router).await {
            eprintln!("[MCP Server] Error: {}", e);
        }
    });
}
