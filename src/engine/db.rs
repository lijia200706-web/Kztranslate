//! SQLite 只读数据层与查询编排。

use std::path::Path;

use rusqlite::{params, Connection, OpenFlags};
use thiserror::Error;

use crate::engine::bubble_model::{first_meaning, BubbleModel, DefLine};
use crate::engine::lang::{self, norm_key};
use crate::engine::lookup_en::lookup_en;
use crate::engine::lookup_zh::lookup_zh;
use crate::engine::sanitize::sanitize_replace;
use crate::engine::splittext::word_by_word;
use crate::engine::types::{Classified, Direction, TranslateResult};

#[derive(Debug, Error)]
pub enum DictError {
    #[error("数据库错误：{0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("词典损坏：{0}")]
    Corrupt(String),
    #[error("词条数过少（{0}），疑似数据缺失")]
    TooFew(u64),
}

#[derive(Clone, Debug)]
pub struct DictMeta {
    pub entries: u64,
    pub senses: u64,
    pub data_version: String,
    pub schema_version: i64,
}

pub struct Translator {
    conn: Connection,
    meta: DictMeta,
}

impl Translator {
    pub fn open(path: &Path) -> Result<Self, DictError> {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        conn.execute_batch(
            "PRAGMA query_only=1; PRAGMA cache_size=-32768; PRAGMA mmap_size=268435456; PRAGMA temp_store=MEMORY;",
        )?;
        let schema_version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let entries: u64 =
            conn.query_row("SELECT count(*) FROM entries", [], |r| r.get::<_, i64>(0))? as u64;
        let senses: u64 =
            conn.query_row("SELECT count(*) FROM senses_index", [], |r| r.get::<_, i64>(0))? as u64;
        if entries < 400_000 {
            return Err(DictError::TooFew(entries));
        }
        if senses < 500_000 {
            return Err(DictError::Corrupt(format!("意思单元过少：{senses}")));
        }
        let data_version: String = conn
            .query_row("SELECT value FROM meta WHERE key='data_version'", [], |r| r.get(0))
            .unwrap_or_else(|_| "unknown".to_string());
        Ok(Self {
            conn,
            meta: DictMeta { entries, senses, data_version, schema_version },
        })
    }

    pub fn metadata(&self) -> &DictMeta {
        &self.meta
    }

    /// 单词（单个英文词/中文词）首选义项，用于拆词逐词翻译。
    fn word_meaning(&self, w: &str) -> Option<String> {
        let nk = norm_key(w);
        if nk.is_empty() {
            return None;
        }
        let t: Option<String> = self
            .conn
            .query_row("SELECT translation FROM entries WHERE norm_key=?1", params![nk], |r| {
                r.get::<_, Option<String>>(0)
            })
            .ok()
            .flatten();
        t.and_then(|t| first_meaning(&t))
    }

    pub fn translate(&self, text: &str) -> TranslateResult {
        self.translate_with_limit(text, 10)
    }

    /// `related_limit` = 一次查询取回的近义/候选数量（不含标题词本身）。
    pub fn translate_with_limit(&self, text: &str, related_limit: usize) -> TranslateResult {
        match lang::classify(text) {
            Classified::Valid(Direction::EnToZh) => {
                if let Some((m, w)) = lookup_en(&self.conn, text, related_limit) {
                    return TranslateResult { model: Some(m), replace_word: sanitize_replace(&w) };
                }
                // 整词未命中 → 兼容拆词
                if let Some(joined) = word_by_word(text, |w| self.word_meaning(w)) {
                    let model = BubbleModel {
                        is_en: true,
                        headline: text.trim().to_string(),
                        phonetic: None,
                        def_lines: vec![DefLine { pos: String::new(), text: joined.clone() }],
                        related: Vec::new(),
                    };
                    return TranslateResult { model: Some(model), replace_word: sanitize_replace(&joined) };
                }
                TranslateResult::miss()
            }
            Classified::Valid(Direction::ZhToEn) => match lookup_zh(&self.conn, text, related_limit) {
                Some((m, w)) => TranslateResult { model: Some(m), replace_word: sanitize_replace(&w) },
                None => TranslateResult::miss(),
            },
            Classified::Invalid => TranslateResult::miss(),
        }
    }

    pub fn replace_word(&self, text: &str) -> Option<String> {
        self.translate(text).replace_word
    }
}