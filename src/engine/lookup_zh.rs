//! 中翻英：意思单元反查，取首选英文词并展示其释义原文。

use rusqlite::{params, Connection};

use crate::engine::bubble_model::{parse_def_lines, BubbleModel};
use crate::engine::lang::sense_norm;

struct Cand {
    headword: String,
    phonetic: Option<String>,
    translation: String,
}

pub fn lookup_zh(conn: &Connection, text: &str, related_limit: usize) -> Option<(BubbleModel, String)> {
    let sn = sense_norm(text);
    if sn.is_empty() {
        return None;
    }
    let related_limit = related_limit.max(1);
    let mut stmt = conn
        .prepare(
            "SELECT e.headword,e.phonetic,e.translation \
             FROM senses_index s JOIN entries e ON e.norm_key=s.norm_key \
             WHERE s.sense_norm=?1 \
             ORDER BY e.sort_rank ASC, e.headword COLLATE NOCASE ASC LIMIT ?2",
        )
        .ok()?;
    let cands: Vec<Cand> = stmt
        .query_map(params![sn, (related_limit + 1) as i64], |r| {
            Ok(Cand {
                headword: r.get(0)?,
                phonetic: r.get(1)?,
                translation: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
            })
        })
        .ok()?
        .flatten()
        .collect();
    if cands.is_empty() {
        return None;
    }
    let first = &cands[0];
    let def_lines = parse_def_lines(&first.translation);
    let related: Vec<String> = cands
        .iter()
        .skip(1)
        .take(related_limit)
        .map(|c| c.headword.clone())
        .collect();
    let model = BubbleModel {
        is_en: false,
        headline: first.headword.clone(),
        phonetic: first.phonetic.clone().filter(|p| !p.trim().is_empty()),
        def_lines,
        related,
    };
    Some((model, first.headword.clone()))
}