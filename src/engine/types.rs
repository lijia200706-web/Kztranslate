//! 引擎公共类型。

use crate::engine::bubble_model::BubbleModel;

/// 翻译方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    EnToZh,
    ZhToEn,
}

/// 文本分类结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classified {
    Valid(Direction),
    Invalid,
}

/// 翻译结果：命中的气泡模型 + 可替换词。
#[derive(Clone, Debug, Default)]
pub struct TranslateResult {
    pub model: Option<BubbleModel>,
    pub replace_word: Option<String>,
}

impl TranslateResult {
    pub fn miss() -> Self {
        Self::default()
    }
    pub fn is_hit(&self) -> bool {
        self.model.is_some()
    }
}