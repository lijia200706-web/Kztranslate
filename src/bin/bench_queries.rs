//! 性能基准：对查询引擎做批量查询，统计 P95。
//!
//! 用法：bench_queries [--en N] [--zh N]
//! 需要先生成 assets/dict/minedict.db。

use std::path::PathBuf;
use std::time::Instant;

fn resolve_db() -> PathBuf {
    std::env::current_dir()
        .unwrap_or_default()
        .join("assets/dict/minedict.db")
}

fn main() {
    let mut en = 5000usize;
    let mut zh = 0usize;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--en" => en = args.next().and_then(|s| s.parse().ok()).unwrap_or(5000),
            "--zh" => zh = args.next().and_then(|s| s.parse().ok()).unwrap_or(0),
            _ => {}
        }
    }
    let db = resolve_db();
    let t = kztranslate::engine::db::Translator::open(&db).expect("打开词典失败");
    let words = ["apple", "get", "user", "name", "go", "run", "color", "machine", "learn", "key"];
    let zh_words = ["苹果", "用户", "名字", "颜色", "运行", "学习", "机器", "关键", "得到", "开始"];

    if en > 0 {
        let mut lat = Vec::with_capacity(en);
        for i in 0..en {
            let w = words[i % words.len()];
            let s = Instant::now();
            let _ = t.translate(w);
            lat.push(s.elapsed().as_micros() as u64);
        }
        lat.sort_unstable();
        let p95 = lat[(lat.len() as f64 * 0.95) as usize];
        println!("EN n={en} P95={:.2}ms", p95 as f64 / 1000.0);
    }
    if zh > 0 {
        let mut lat = Vec::with_capacity(zh);
        for i in 0..zh {
            let w = zh_words[i % zh_words.len()];
            let s = Instant::now();
            let _ = t.translate(w);
            lat.push(s.elapsed().as_micros() as u64);
        }
        lat.sort_unstable();
        let p95 = lat[(lat.len() as f64 * 0.95) as usize];
        println!("ZH n={zh} P95={:.2}ms", p95 as f64 / 1000.0);
    }
}