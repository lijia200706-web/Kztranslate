//! 兼容拆词翻译（严格照参考项目 `处理.js:取字段中所有词` + `查词.js:逐词翻译`）。
//!
//! - 仅处理“不含空白字符”的单个片段；
//! - 以连续 ASCII 字母片段为可翻译单元（数字、_ - . $ 及其它非字母符号作分隔、不译、原样保留）；
//! - 字母片段按驼峰再拆（HTTPServer→HTTP/Server、getUserName→get/User/Name）；
//! - 逐词翻译时用 indexOf 定位、保留原分隔符拼接；全部未命中→None。

/// 参考项目的“常用命名”映射（部分）。
static COMMON_NAMES: &[(&str, &str)] = &[
    ("text", "文本"), ("get", "获取"), ("util", "工具"), ("hash", "哈希"), ("set", "置"),
    ("is", "是"), ("exception", "异常"), ("key", "键"), ("type", "类型"), ("name", "名称"),
    ("listener", "监听器"), ("class", "类"), ("method", "方法"), ("time", "时间"), ("event", "事件"),
    ("file", "文件"), ("new", "新"), ("add", "添加"), ("stream", "流"), ("default", "默认"),
    ("count", "计数"), ("focus", "焦点"), ("value", "值"), ("input", "输入"), ("date", "日期"),
    ("long", "长"), ("size", "大小"), ("thread", "线程"), ("path", "路径"), ("parameter", "参数"),
    ("remove", "移除"),
];

fn common_name(w: &str) -> Option<&'static str> {
    COMMON_NAMES
        .iter()
        .find(|(k, _)| *k == w)
        .map(|(_, v)| *v)
}

/// 取字段中所有词：仅无空格；`[a-zA-Z]+` 取字母段；驼峰再拆。
pub fn split_words(text: &str) -> Vec<String> {
    let t = text.trim();
    if t.is_empty() || t.chars().any(|c| c.is_whitespace()) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut frag = String::new();
    for c in t.chars() {
        if c.is_ascii_alphabetic() {
            frag.push(c);
        } else if !frag.is_empty() {
            out.extend(split_camel(&frag));
            frag.clear();
        }
    }
    if !frag.is_empty() {
        out.extend(split_camel(&frag));
    }
    out
}

/// 驼峰拆分，等价 `/([A-Z]+|[A-Z]?[a-z]+)(?=[A-Z]|\b)/`。
fn split_camel(word: &str) -> Vec<String> {
    let chars: Vec<char> = word.chars().collect();
    let n = chars.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        let c = chars[i];
        if c.is_ascii_uppercase() {
            let mut j = i;
            while j < n && chars[j].is_ascii_uppercase() {
                j += 1;
            }
            if j < n && chars[j].is_ascii_lowercase() {
                if j - i > 1 {
                    out.push(chars[i..j - 1].iter().collect());
                    i = j - 1;
                } else {
                    let mut k = j;
                    while k < n && chars[k].is_ascii_lowercase() {
                        k += 1;
                    }
                    out.push(chars[i..k].iter().collect());
                    i = k;
                }
            } else {
                out.push(chars[i..j].iter().collect());
                i = j;
            }
        } else {
            let mut j = i;
            while j < n && chars[j].is_ascii_lowercase() {
                j += 1;
            }
            out.push(chars[i..j].iter().collect());
            i = j;
        }
    }
    out
}

/// 逐词翻译：保留原分隔符/数字；全部未命中返回 None；部分命中则命中的译、未命中原样。
pub fn word_by_word<F>(text: &str, mut tr: F) -> Option<String>
where
    F: FnMut(&str) -> Option<String>,
{
    let words = split_words(text);
    if words.is_empty() {
        return None;
    }
    let mut rest = text.to_string();
    let mut parts: Vec<String> = Vec::new();
    let mut any = false;
    for w in &words {
        let pos = rest.find(w.as_str());
        if let Some(p) = pos {
            if p > 0 {
                parts.push(rest[..p].to_string());
            }
        }
        let meaning = common_name(w).map(|s| s.to_string()).or_else(|| tr(w));
        if meaning.is_some() {
            any = true;
        }
        parts.push(meaning.unwrap_or_else(|| w.clone()));
        if let Some(p) = pos {
            rest = rest[p + w.len()..].to_string();
        } else {
            rest.clear();
        }
    }
    if !rest.is_empty() {
        parts.push(rest);
    }
    if !any {
        return None;
    }
    Some(parts.join(""))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake(w: &str) -> Option<String> {
        Some(match w {
            "get" => "获取".to_string(),
            "User" | "user" => "用户".to_string(),
            "Name" | "name" => "名称".to_string(),
            "HTTP" => "HTTP".to_string(),
            "Server" => "服务器".to_string(),
            "跑" => "跑".to_string(),
            _ => return None,
        })
    }

    #[test]
    fn split_cases() {
        assert_eq!(split_words("get_user_name"), vec!["get", "user", "name"]);
        assert_eq!(split_words("getUserName"), vec!["get", "User", "Name"]);
        assert_eq!(split_words("HTTPServer"), vec!["HTTP", "Server"]);
        assert!(split_words("hello world").is_empty()); // 含空格不处理
    }

    #[test]
    fn word_by_word_keeps_separators() {
        assert_eq!(word_by_word("get_user_name", fake).unwrap(), "获取_用户_名称");
        assert_eq!(word_by_word("getUserName", fake).unwrap(), "获取用户名称");
        assert_eq!(word_by_word("get-user-name", fake).unwrap(), "获取-用户-名称");
        assert_eq!(word_by_word("HTTPServer", fake).unwrap(), "HTTP服务器");
    }

    #[test]
    fn digits_preserved_and_pure_number_none() {
        assert_eq!(word_by_word("getUserName2", fake).unwrap(), "获取用户名称2");
        assert!(word_by_word("12345", fake).is_none());
    }

    #[test]
    fn partial_and_all_miss() {
        // zzz 未命中→原样保留；get 命中→any=true
        assert_eq!(word_by_word("get_zzz", fake).unwrap(), "获取_zzz");
        assert!(word_by_word("zzz_qqq", fake).is_none());
    }
}