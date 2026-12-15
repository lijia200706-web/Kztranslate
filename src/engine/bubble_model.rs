//! 气泡模型：按“行/词性”组织释义（词性用词典原样缩写），单音标。

/// 一行释义：词性（原样，如 "n." / "vt." / "[计]"）+ 中文义项文本。
#[derive(Clone, Debug, Default)]
pub struct DefLine {
    pub pos: String,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct BubbleModel {
    pub is_en: bool,
    pub headline: String,
    pub phonetic: Option<String>,
    pub def_lines: Vec<DefLine>,
    pub related: Vec<String>,
}

/// 把“某行”拆成（词性前缀, 余下义项文本）。词性原样保留。
pub fn split_pos_line(line: &str) -> DefLine {
    let l = line.trim();
    if let Some(idx) = l.find(' ') {
        let head = &l[..idx];
        let is_pos = (head.starts_with('[') && head.ends_with(']'))
            || (head.ends_with('.') && head[..head.len() - 1].chars().all(|c| c.is_ascii_alphabetic()));
        if is_pos {
            return DefLine {
                pos: head.to_string(),
                text: l[idx + 1..].trim().to_string(),
            };
        }
    }
    DefLine {
        pos: String::new(),
        text: l.to_string(),
    }
}

/// 把多行释义原文解析为 DefLine 列表（词性原样）。
pub fn parse_def_lines(translation: &str) -> Vec<DefLine> {
    translation
        .split('\n')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(split_pos_line)
        .collect()
}

/// 按释义分隔符（; ； , ， 、）拆成独立义项，供气泡逐项渲染/选择。
pub fn split_meanings(text: &str) -> Vec<&str> {
    text.split(|c: char| matches!(c, ';' | '；' | ',' | '，' | '、'))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

impl DefLine {
    /// 本行的独立中文义项（不含分隔符）。
    pub fn units(&self) -> Vec<&str> {
        split_meanings(&self.text)
    }
}

/// 取第一个义项（按 ; ； , ， 、 切分）作为首选替换词。
pub fn first_meaning(translation: &str) -> Option<String> {
    let lines = parse_def_lines(translation);
    let first = lines.first()?;
    split_meanings(&first.text).first().map(|u| u.to_string())
}

impl BubbleModel {
    pub fn debug_render(&self) -> String {
        let mut s = String::new();
        s.push_str(&self.headline);
        if let Some(p) = &self.phonetic {
            if !p.is_empty() {
                s.push_str(&format!("  /{p}/"));
            }
        }
        s.push('\n');
        for l in &self.def_lines {
            if l.pos.is_empty() {
                s.push_str(&format!("{}\n", l.text));
            } else {
                s.push_str(&format!("{} {}\n", l.pos, l.text));
            }
        }
        if !self.related.is_empty() {
            let label = if self.is_en { "近义" } else { "候选" };
            s.push_str(&format!("{label}: {}\n", self.related.join(", ")));
        }
        s.trim_end().to_string()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_meanings_into_units() {
        let l = DefLine {
            pos: "n.".into(),
            text: "苹果；苹果树，苹果公司、果实".into(),
        };
        assert_eq!(l.units(), vec!["苹果", "苹果树", "苹果公司", "果实"]);
        assert_eq!(
            first_meaning("n. 苹果；苹果树\nv. 走"),
            Some("苹果".to_string())
        );
    }
}