//! 替换词合法化（用于 Ctrl+Shift+T 就地替换）。

/// 允许字符：字母/数字/汉字/空格 与 ' - _ . + # / &
fn is_allowed(c: char) -> bool {
    c.is_alphanumeric() || c.is_alphabetic() || c == ' ' || matches!(c, '\'' | '-' | '_' | '.' | '+' | '#' | '/' | '&')
}

/// 清洗替换词；非法/空/过长返回 None。
pub fn sanitize_replace(s: &str) -> Option<String> {
    if s.chars().any(|c| c == '\n' || c == '\r' || c == '\t') {
        return None;
    }
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        out.push(if is_allowed(ch) { ch } else { ' ' });
    }
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() || collapsed.chars().count() > 100 {
        return None;
    }
    Some(collapsed)
}