//! 文本分类与规范化（与 tools/eclib/build_db.py 的 norm_key / sense_norm 保持一致）。

use unicode_normalization::UnicodeNormalization;

use crate::engine::types::{Classified, Direction};

const MAX_LEN: usize = 256;

/// 判断字符是否为汉字。
pub fn is_han(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}

/// 汉字个数。
pub fn han_count(s: &str) -> usize {
    s.chars().filter(|c| is_han(*c)).count()
}

/// 是否含 CJK 字符。
pub fn has_cjk(s: &str) -> bool {
    s.chars().any(|c| is_han(c) || ('\u{3000}'..='\u{303f}').contains(&c))
}

fn is_cn_punct(c: char) -> bool {
    matches!(
        c,
        '\u{3000}'..='\u{303f}' // CJK 标点
    ) || matches!(c, '，' | '。' | '；' | '：' | '！' | '？' | '、' | '（' | '）' | '“' | '”' | '‘' | '’' | '《' | '》')
}

/// 文本分类：Valid(En/Zh) 或 Invalid。
pub fn classify(text: &str) -> Classified {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > MAX_LEN {
        return Classified::Invalid;
    }
    if t.chars().any(|c| c == '\n' || c == '\r' || c == '\t') {
        return Classified::Invalid;
    }
    let has_latin = t.chars().any(|c| c.is_ascii_alphabetic());
    let cjk = has_cjk(t);
    if cjk {
        // 中文分支：全为汉字/中文标点/空格，且汉字>=1（支持单字），不能含拉丁/数字
        if has_latin || t.chars().any(|c| c.is_ascii_digit()) {
            return Classified::Invalid;
        }
        let ok = t
            .chars()
            .all(|c| is_han(c) || c == ' ' || is_cn_punct(c));
        if !ok || han_count(t) < 1 {
            return Classified::Invalid;
        }
        return Classified::Valid(Direction::ZhToEn);
    }
    if has_latin {
        // 英文分支：仅拉丁/数字/空格/允许符号
        let ok = t.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || c == ' '
                || matches!(c, '\'' | '’' | '-' | '+' | '.' | '_' | '#' | '/' | '&')
        });
        if ok {
            return Classified::Valid(Direction::EnToZh);
        }
    }
    Classified::Invalid
}

/// 英文键规范化：NFKC→撇号归一→小写→空白折叠→去首尾。
pub fn norm_key(s: &str) -> String {
    let n: String = s.nfkc().collect();
    let mut out = String::with_capacity(n.len());
    for ch in n.chars() {
        match ch {
            '\u{2019}' | '\u{2018}' | '\u{02bc}' | '`' => out.push('\''),
            _ => out.push(ch),
        }
    }
    let lower = out.trim().to_lowercase();
    let mut res = String::with_capacity(lower.len());
    let mut prev_ws = false;
    for ch in lower.chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                res.push(' ');
                prev_ws = true;
            }
        } else {
            res.push(ch);
            prev_ws = false;
        }
    }
    res.trim().to_string()
}

/// 中文意思单元规范化：NFKC→全角标点转半角→去首尾标点→空白折叠。
pub fn sense_norm(s: &str) -> String {
    let n: String = s.nfkc().collect();
    let mut out = String::with_capacity(n.len());
    for ch in n.chars() {
        let c = match ch {
            '，' => ',',
            '；' => ';',
            '：' => ':',
            '！' => '!',
            '？' => '?',
            '、' => ',',
            '（' => '(',
            '）' => ')',
            '。' => '.',
            '“' | '”' => '"',
            '‘' | '’' => '\'',
            '《' => '<',
            '》' => '>',
            other => other,
        };
        out.push(c);
    }
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed
        .trim()
        .trim_matches(|c: char| matches!(c, ',' | '.' | ';' | ':' | '!' | '?' | ' '))
        .to_string()
}