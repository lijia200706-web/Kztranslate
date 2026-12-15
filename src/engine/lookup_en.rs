//! 英翻中：查 entries 得 translation 原文，解析为按行（词性原样）的 DefLine。

use rusqlite::{params, Connection};

use crate::engine::bubble_model::{first_meaning, parse_def_lines, BubbleModel};
use crate::engine::lang::{norm_key, sense_norm};

struct EntryRow {
    norm_key: String,
    headword: String,
    phonetic: Option<String>,
    translation: String,
}

fn row_from(r: &rusqlite::Row<'_>) -> rusqlite::Result<EntryRow> {
    Ok(EntryRow {
        norm_key: r.get(0)?,
        headword: r.get(1)?,
        phonetic: r.get(2)?,
        translation: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
    })
}

fn fetch_by_key(conn: &Connection, key: &str) -> Option<EntryRow> {
    conn.query_row(
        "SELECT norm_key,headword,phonetic,translation FROM entries WHERE norm_key=?1",
        params![key],
        row_from,
    )
    .ok()
}

fn fetch_by_inflection(conn: &Connection, form: &str) -> Option<EntryRow> {
    let nk: Option<String> = conn
        .query_row(
            "SELECT norm_key FROM inflections WHERE form_norm=?1 LIMIT 1",
            params![form],
            |r| r.get(0),
        )
        .ok();
    nk.and_then(|k| fetch_by_key(conn, &k))
}

fn strip_trailing_punct(s: &str) -> &str {
    s.trim_end_matches(|c: char| matches!(c, '.' | ',' | ';' | '!' | '?'))
}

/// 从释义文本收集可反查的意思单元（用于近义词）。
fn units_of(translation: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in parse_def_lines(translation) {
        for u in line
            .text
            .split(|c: char| matches!(c, ';' | '；' | ',' | '，' | '、'))
        {
            let sn = sense_norm(u);
            let han = sn.chars().filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c)).count();
            if han >= 1 && sn.chars().count() <= 24 && seen.insert(sn.clone()) {
                out.push(sn);
            }
        }
    }
    out
}

pub fn lookup_en(conn: &Connection, text: &str, related_limit: usize) -> Option<(BubbleModel, String)> {
    let key = norm_key(text);
    let mut entry = fetch_by_key(conn, &key);
    if entry.is_none() {
        entry = fetch_by_inflection(conn, &key);
    }
    if entry.is_none() {
        let stripped = norm_key(strip_trailing_punct(text));
        if !stripped.is_empty() && stripped != key {
            entry = fetch_by_key(conn, &stripped);
        }
    }
    let e = entry?;
    let related_limit = related_limit.max(1) as i64;

    let def_lines = parse_def_lines(&e.translation);

    // 近义英文词（共享意思单元，按词频升序，数量由配置决定）
    let mut related: Vec<String> = Vec::new();
    let units = units_of(&e.translation);
    if !units.is_empty() {
        if let Ok(json) = serde_json::to_string(&units) {
            if let Ok(mut stmt) = conn.prepare(
                "SELECT en.headword FROM senses_index s JOIN entries en ON en.norm_key=s.norm_key \
                 WHERE s.sense_norm IN (SELECT value FROM json_each(?1)) AND en.norm_key<>?2 \
                 GROUP BY en.norm_key ORDER BY en.sort_rank ASC, en.headword COLLATE NOCASE ASC LIMIT ?3",
            ) {
                if let Ok(rows) = stmt.query_map(params![json, e.norm_key, related_limit], |r| r.get::<_, String>(0)) {
                    for h in rows.flatten() {
                        related.push(h);
                    }
                }
            }
        }
    }

    let replace_word = first_meaning(&e.translation).unwrap_or_else(|| e.headword.clone());
    let model = BubbleModel {
        is_en: true,
        headline: e.headword,
        phonetic: e.phonetic.filter(|p| !p.trim().is_empty()),
        def_lines,
        related,
    };
    Some((model, replace_word))
}