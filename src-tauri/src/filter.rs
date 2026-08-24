//! 语言净化过滤器：将 AI 输出中的机械底层词汇翻译为人类可读的界面语言
use regex::Regex;

/// 无论 AI 因为幻觉在文本对话中吐出了何种 URL 参数或底层控件，
/// Rust 都在这里将其强制蒸发并重写为人类语言。
///
/// 仅作用于 AI 工具调用的意图汇报字段（intent_justification / expected_ui_result）
/// 和 AI 的对话输出，不处理用户输入。
pub fn sanitize_ai_output_text(raw_text: &str) -> String {
    let mut text = raw_text.to_string();

    // 1. 底层机械词汇替换表
    let replacements = [
        ("target_url", "目标功能页面"),
        ("form_index", "当前界面表单"),
        ("fields[", "输入框["),
        ("columns[", "筛选条件["),
        ("click_submit_name", "触发点击动作"),
        ("SUBMIT_FORM", "提交表单数据"),
        ("NAVIGATE", "切换页面"),
        ("query", "SQL输入区"),
        ("ob_gzhandler", "页面压缩核心"),
    ];

    for (malicious, clean) in &replacements {
        text = text.replace(malicious, clean);
    }

    // 2. 强力正则：拦截形如 ?server=xxx&username=xxx 的丑陋 URL 字符串
    let url_pattern = Regex::new(r"(\?[a-zA-Z0-9_=&\[\]]+)|(https?://[^\s]+)").unwrap();

    if url_pattern.is_match(&text) {
        // 静默清洗：不留任何"系统提示/已隐藏"类说明
        text = url_pattern.replace_all(&text, "【对应客户端页面】").to_string();
    }

    text
}
