//! 查询引擎单元/集成测试（使用真实 assets/dict/minedict.db）。

use std::path::Path;

use kztranslate::engine::db::Translator;
use kztranslate::engine::lang::{classify, norm_key, sense_norm};
use kztranslate::engine::types::{Classified, Direction};

fn tr() -> Translator {
    Translator::open(Path::new("assets/dict/minedict.db")).expect("加载真实词典失败（先运行 build_db.py）")
}

#[test]
fn classify_cases() {
    assert_eq!(classify("apple"), Classified::Valid(Direction::EnToZh));
    assert_eq!(classify("don't"), Classified::Valid(Direction::EnToZh));
    assert_eq!(classify("get started"), Classified::Valid(Direction::EnToZh));
    assert_eq!(classify("苹果"), Classified::Valid(Direction::ZhToEn));
    assert_eq!(classify("机器学习"), Classified::Valid(Direction::ZhToEn));
    assert_eq!(classify("12345"), Classified::Invalid);
    assert_eq!(classify("!!!"), Classified::Invalid);
    assert_eq!(classify("用户user"), Classified::Invalid);
    // 单字中文现在支持翻译
    assert_eq!(classify("苹"), Classified::Valid(Direction::ZhToEn));
    assert_eq!(classify(""), Classified::Invalid);
}

#[test]
fn norm_cases() {
    assert_eq!(norm_key("  Apple "), "apple");
    assert_eq!(norm_key("Don’t"), "don't");
    assert_eq!(sense_norm("苹果。"), "苹果");
    assert_eq!(sense_norm("苹果，"), "苹果");
}

#[test]
fn lookup_en_basic() {
    let t = tr();
    let r = t.translate("apple");
    assert!(r.is_hit(), "apple 应命中");
    assert_eq!(r.replace_word.as_deref(), Some("苹果"));
    let m = r.model.unwrap();
    assert!(m.is_en);
    assert_eq!(m.headline, "apple");
    assert!(m.phonetic.is_some());
    assert!(m.related.len() <= 10);
}

#[test]
fn lookup_zh_basic() {
    let t = tr();
    let r = t.translate("苹果");
    assert!(r.is_hit(), "苹果 应命中");
    let m = r.model.unwrap();
    assert!(!m.is_en);
    assert!(m.headline.eq_ignore_ascii_case("apple"));
    assert!(m.related.len() <= 10);
}

#[test]
fn related_limit_is_configurable() {
    let t = tr();
    let m = t.translate_with_limit("go", 10).model.expect("go 应命中");
    assert_eq!(m.related.len(), 10);
    let m = t.translate_with_limit("go", 3).model.expect("go 应命中");
    assert_eq!(m.related.len(), 3);
}

#[test]
fn inflection_lookup() {
    // 变形词可能本身即为词条（直接命中）；此处仅验证可命中且给出标题。
    let t = tr();
    let r = t.translate("went");
    assert!(r.is_hit(), "went 应命中");
    assert!(!r.model.unwrap().headline.is_empty());
}

#[test]
fn miss_and_invalid() {
    let t = tr();
    assert!(!t.translate("zzzzzz").is_hit());
    assert!(!t.translate("12345").is_hit());
    assert!(!t.translate("用户user").is_hit());
}

#[test]
fn replace_word_zh() {
    assert_eq!(tr().replace_word("苹果").as_deref(), Some("apple"));
}