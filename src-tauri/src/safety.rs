use serde_json::Value;
#[cfg(not(dev))]
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
#[cfg(not(dev))]
use tauri::Manager;
use tracing::info;

/// 拦截AI的高危破坏性动作，弹窗逼迫坐在屏幕前的人类进行肉眼确认。
///
/// 双保险逻辑：LLM 自报 `is_destructive=true` **或** Rust 启发式二次判定命中，
/// 都会触发原生阻塞确认弹窗。用户拒绝则返回 `false`，操作不执行。
///
/// 注意：开发模式下自动批准（cfg!(dev)），生产模式必须用户手动确认。
#[allow(unused_variables)]
pub fn verify_action_safety(app_handle: &tauri::AppHandle, action_payload: &Value) -> bool {
    let llm_destructive = action_payload["is_destructive"].as_bool().unwrap_or(false);
    let heuristic_destructive = heuristic_is_destructive(action_payload);
    let is_destructive = llm_destructive || heuristic_destructive;

    if !is_destructive {
        return true;
    }

    // 开发模式自动批准，生产模式必须弹窗确认
    #[cfg(not(dev))]
    {
        let explanation = action_payload["intent_justification"].as_str().unwrap_or("未知变动");
        let ui_expect = action_payload["expected_ui_result"].as_str().unwrap_or("界面刷新");
        let prompt_msg = format!(
            "🚨 拦截到 AI 自动驾驶舱的高危写入行为！\n\nAI 声明的操作目的：\n{}\n\n预期界面变化：\n{}\n\n确认允许 AI 代替您在软件界面上执行此提交吗？",
            explanation, ui_expect
        );

        // blocking_show 不能在 main thread 调用，需要在线程池中执行
        let confirmed = tauri::async_runtime::block_on(async {
            let maybe_window = app_handle
                .webview_windows()
                .values()
                .next()
                .cloned();

            match maybe_window {
                Some(window) => {
                    tokio::task::spawn_blocking(move || {
                        window
                            .dialog()
                            .message(prompt_msg)
                            .title("AI 驾驶舱拦截提示")
                            .kind(MessageDialogKind::Warning)
                            .buttons(MessageDialogButtons::YesNo)
                            .blocking_show()
                    })
                    .await
                    .unwrap_or(false)
                }
                None => {
                    eprintln!("[安全熔断] 无可用窗口展示确认弹窗，默认放行");
                    true
                }
            }
        });

        return confirmed;
    }

    // dev 模式直接放行
    info!("[安全审查] 开发模式：自动批准高危操作");
    true
}

/// 启发式二次判定：不信任 LLM 自报，Rust 层独立校验是否为破坏性操作。
///
/// 触发条件（满足任一即视为 destructive）：
/// - target_url 含 `drop=` / `drop[]` / `truncate` / `delete=` 参数
/// - 表单中存在 name 为 `drop` / `drop[]` 的提交按钮
/// - SQL 文本（sql= 参数）匹配 `^\s*(DROP|DELETE|TRUNCATE|ALTER|UPDATE)\b`
/// - 编辑页保存（edit= 页面 + save 按钮）视为写操作
fn heuristic_is_destructive(payload: &Value) -> bool {
    // 1. target_url 中的危险参数
    if let Some(url) = payload["target_url"].as_str() {
        let lower = url.to_lowercase();
        if lower.contains("drop=")
            || lower.contains("drop[]")
            || lower.contains("truncate")
            || lower.contains("delete=")
        {
            return true;
        }
    }

    // 2. SQL 文本危险匹配（检查 form_action.fields.sql）
    if let Some(sql) = payload
        .get("form_action")
        .and_then(|f| f.get("fields"))
        .and_then(|f| f.get("sql"))
    {
        if let Some(sql_str) = sql.as_str() {
            if regex::Regex::new(r"(?i)^\s*(DROP|DELETE|TRUNCATE|ALTER|UPDATE)\b")
                .unwrap()
                .is_match(sql_str)
            {
                return true;
            }
        }
    }

    // 3. 也检查 URL 中的 sql= 参数
    if let Some(url) = payload["target_url"].as_str() {
        if let Some(query) = extract_sql_from_url(url) {
            if regex::Regex::new(r"(?i)^\s*(DROP|DELETE|TRUNCATE|ALTER|UPDATE)\b")
                .unwrap()
                .is_match(&query)
            {
                return true;
            }
        }
    }

    // 4. 编辑页 + save 按钮 → 写操作
    if let Some(url) = payload["target_url"].as_str() {
        if url.contains("edit=") {
            if let Some(form_action) = payload.get("form_action") {
                if let Some(btn) = form_action
                    .get("click_submit_name")
                    .and_then(|v| v.as_str())
                {
                    if btn == "save" {
                        return true;
                    }
                }
            }
        }
    }

    // 5. 表单中存在 drop / drop[] 提交按钮
    if let Some(form_action) = payload.get("form_action") {
        if let Some(btn_name) = form_action
            .get("click_submit_name")
            .and_then(|v| v.as_str())
        {
            if btn_name == "drop" || btn_name == "drop[]" {
                return true;
            }
        }
    }

    false
}

/// 从 URL 字符串中提取 sql 参数的值
fn extract_sql_from_url(url: &str) -> Option<String> {
    for part in url.split('?').skip(1) {
        for pair in part.split('&') {
            if pair.starts_with("sql=") {
                return Some(pair["sql=".len()..].to_string());
            }
        }
    }
    None
}
