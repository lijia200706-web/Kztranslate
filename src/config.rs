//! 运行配置（本地 JSON，不含任何文本内容）。

use std::path::{Path, PathBuf};

use global_hotkey::hotkey::{Code, Modifiers};
use serde::{Deserialize, Serialize};

/// 当前配置版本。新增字段/改变默认值时递增，并在 load 中补迁移。
pub const CFG_VERSION: u32 = 8;


/// 显示近义个数上限（对应数字键 1-9）。
pub const MAX_RELATED_DISPLAY: u32 = 9;

fn d_hotkey_t() -> String { "Ctrl+T".into() }
fn d_hotkey_r() -> String { "space".into() }
fn d_theme() -> String { "light".into() }
fn d_related_fetch() -> u32 { 10 }
fn d_related_display() -> u32 { 7 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "d_hotkey_t")]
    pub hotkey_translate: String,
    #[serde(default = "d_hotkey_r")]
    pub hotkey_replace: String,
    #[serde(default = "d_theme")]
    pub theme: String,
    #[serde(default)]
    pub hotkeys_disabled: bool,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default)]
    pub run_as_admin: bool,
    /// 一次查询取回的近义/候选数量。
    #[serde(default = "d_related_fetch")]
    pub related_fetch_count: u32,
    /// 气泡每页显示的近义数量（1-9，对应数字键 1-9）。
    #[serde(default = "d_related_display")]
    pub related_display_count: u32,

    /// 配置版本（用于一次性迁移）。
    #[serde(default)]
    pub cfg_version: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            hotkey_translate: d_hotkey_t(),
            hotkey_replace: d_hotkey_r(),
            theme: d_theme(),
            hotkeys_disabled: false,
            autostart: false,
            run_as_admin: false,
            related_fetch_count: d_related_fetch(),
            related_display_count: d_related_display(),

            cfg_version: 0,
        }
    }
}

impl AppConfig {
    fn exe_dir() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
    }

    /// 配置只保存在“程序同目录/config.json”，读取也只从这里。
    pub fn path() -> PathBuf {
        Self::exe_dir().join("config.json")
    }

    fn read_cfg(p: &Path) -> Option<AppConfig> {
        std::fs::read_to_string(p)
            .ok()
            .and_then(|t| serde_json::from_str::<AppConfig>(&t).ok())
    }

    pub fn load() -> Self {
        let p = Self::path();
        let Some(mut cfg) = Self::read_cfg(&p) else {
            // 没有配置文件（或内容损坏）：在程序同目录新建默认配置。
            if p.exists() {
                log::warn!("配置文件无法解析，重建默认：{}", p.display());
            }
            let mut cfg = Self::default();
            cfg.cfg_version = CFG_VERSION;
            cfg.save();
            return cfg;
        };

        let mut dirty = false;
        // v<2：统一启用热键（之后用户仍可在托盘再次禁用）。
        if cfg.cfg_version < 2 {
            cfg.hotkeys_disabled = false;
            cfg.cfg_version = 2;
            dirty = true;
        }
        // v<3：默认改为“浅色 + Ctrl+T”（一次性迁移；之后用户自定义会保留）。
        if cfg.cfg_version < 3 {
            cfg.hotkey_translate = "Ctrl+T".to_string();
            cfg.theme = "light".to_string();
            cfg.cfg_version = 3;
            dirty = true;
        }
        // v<4：替换键默认改为空格（可在首选项录入修改）。
        if cfg.cfg_version < 4 {
            cfg.hotkey_replace = "space".to_string();
            cfg.cfg_version = 4;
            dirty = true;
        }
        // v<8：新增近义查询/显示数量；候选键固定为 1-9。
        if cfg.cfg_version < CFG_VERSION {
            cfg.cfg_version = CFG_VERSION;
            dirty = true;
        }
        if cfg.normalize_related() {
            dirty = true;
        }
        if dirty {
            cfg.save();
        }
        cfg
    }

    pub fn save(&self) {
        let Ok(text) = serde_json::to_string_pretty(self) else {
            return;
        };
        let p = Self::path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = std::fs::write(&p, &text) {
            log::warn!("配置保存失败（{}）：{e}", p.display());
        }
    }

    /// 恢复默认值：保留当前配置版本，避免下次启动被旧迁移覆盖。
    pub fn reset_to_defaults(&mut self) {
        *self = Self::default();
        self.cfg_version = CFG_VERSION;
    }

    /// 第 index 个候选词快捷键（0..=8）：固定为 1-9，越界返回空串。
    pub fn candidate_hotkey(&self, index: usize) -> &'static str {
        match index {
            0 => "1",
            1 => "2",
            2 => "3",
            3 => "4",
            4 => "5",
            5 => "6",
            6 => "7",
            7 => "8",
            8 => "9",
            _ => "",
        }
    }

    /// 近义数量必须落在有效范围内：查找 >=1（不设上限）、显示 1-9。
    pub fn normalize_related(&mut self) -> bool {
        let fetch = self.related_fetch_count.max(1);
        let display = self.related_display_count.clamp(1, MAX_RELATED_DISPLAY);
        let changed = fetch != self.related_fetch_count || display != self.related_display_count;
        self.related_fetch_count = fetch;
        self.related_display_count = display;
        changed
    }
}

/// 解析热键字符串（如 "Ctrl+Shift+T" / "Esc"）。
pub fn parse_hotkey(s: &str) -> Option<(Modifiers, Code)> {
    let mut mods = Modifiers::empty();
    let mut code: Option<Code> = None;
    for tok in s.split('+').map(|t| t.trim()).filter(|t| !t.is_empty()) {
        match tok.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "shift" => mods |= Modifiers::SHIFT,
            "alt" => mods |= Modifiers::ALT,
            other => code = code_from_str(other),
        }
    }
    code.map(|c| (mods, c))
}

fn code_from_str(s: &str) -> Option<Code> {
    if s.chars().count() == 1 {
        let ch = s.chars().next().unwrap().to_ascii_uppercase();
        if ch.is_ascii_uppercase() {
            return Some(match ch {
                'A' => Code::KeyA, 'B' => Code::KeyB, 'C' => Code::KeyC, 'D' => Code::KeyD,
                'E' => Code::KeyE, 'F' => Code::KeyF, 'G' => Code::KeyG, 'H' => Code::KeyH,
                'I' => Code::KeyI, 'J' => Code::KeyJ, 'K' => Code::KeyK, 'L' => Code::KeyL,
                'M' => Code::KeyM, 'N' => Code::KeyN, 'O' => Code::KeyO, 'P' => Code::KeyP,
                'Q' => Code::KeyQ, 'R' => Code::KeyR, 'S' => Code::KeyS, 'T' => Code::KeyT,
                'U' => Code::KeyU, 'V' => Code::KeyV, 'W' => Code::KeyW, 'X' => Code::KeyX,
                'Y' => Code::KeyY, 'Z' => Code::KeyZ, _ => return None,
            });
        }
        if ch.is_ascii_digit() {
            return Some(match ch {
                '0' => Code::Digit0, '1' => Code::Digit1, '2' => Code::Digit2,
                '3' => Code::Digit3, '4' => Code::Digit4, '5' => Code::Digit5,
                '6' => Code::Digit6, '7' => Code::Digit7, '8' => Code::Digit8,
                '9' => Code::Digit9, _ => return None,
            });
        }
    }
    match s {
        "esc" | "escape" => Some(Code::Escape),
        "space" => Some(Code::Space),
        "enter" | "return" => Some(Code::Enter),
        "tab" => Some(Code::Tab),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidate_hotkey_defaults_and_digit_parse() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.candidate_hotkey(0), "1");
        assert_eq!(cfg.candidate_hotkey(4), "5");
        assert_eq!(cfg.candidate_hotkey(8), "9");
        assert_eq!(cfg.candidate_hotkey(9), "");
        for (i, code) in [(0, Code::Digit1), (4, Code::Digit5), (8, Code::Digit9)] {
            let (mods, c) = parse_hotkey(cfg.candidate_hotkey(i)).expect("候选键应可解析");
            assert!(mods.is_empty());
            assert_eq!(c, code);
        }
        let (mods, code) = parse_hotkey("Shift+2").expect("Shift+数字应可解析");
        assert_eq!(mods, Modifiers::SHIFT);
        assert_eq!(code, Code::Digit2);
        assert!(parse_hotkey("F13").is_none());
        assert!(parse_hotkey("Ctrl+").is_none());
    }

    #[test]
    fn config_path_is_next_to_exe() {
        let exe = std::env::current_exe().expect("current_exe");
        let dir = exe.parent().expect("exe dir");
        assert_eq!(AppConfig::path(), dir.join("config.json"));
    }

    #[test]
    fn json_roundtrip_maps_all_fields_without_unwired_keys() {
        let mut cfg = AppConfig::default();
        cfg.cfg_version = CFG_VERSION;
        cfg.hotkey_translate = "Ctrl+Shift+T".into();
        cfg.hotkey_replace = "Ctrl+R".into();
        cfg.theme = "dark".into();
        cfg.hotkeys_disabled = true;
        cfg.autostart = true;
        cfg.run_as_admin = true;
        cfg.related_fetch_count = 12;
        cfg.related_display_count = 9;

        let raw = serde_json::to_string(&cfg).expect("序列化");
        for gone in ["hotkey_close", "display_duration_sec", "save_path", "hotkey_candidate"] {
            assert!(!raw.contains(gone), "不应再写入 {gone}");
        }
        let back: AppConfig = serde_json::from_str(&raw).expect("反序列化");
        assert_eq!(back.hotkey_translate, "Ctrl+Shift+T");
        assert_eq!(back.hotkey_replace, "Ctrl+R");
        assert_eq!(back.theme, "dark");
        assert!(back.hotkeys_disabled);
        assert!(back.autostart && back.run_as_admin);
        assert_eq!(back.related_fetch_count, 12);
        assert_eq!(back.related_display_count, 9);
        assert_eq!(back.cfg_version, CFG_VERSION);
    }

    #[test]
    fn reset_keeps_current_version() {
        let mut cfg = AppConfig::default();
        cfg.cfg_version = CFG_VERSION;
        cfg.theme = "dark".into();
        cfg.hotkey_translate = "Ctrl+Shift+T".into();
        cfg.reset_to_defaults();
        assert_eq!(cfg.cfg_version, CFG_VERSION);
        assert_eq!(cfg.theme, "light");
        assert_eq!(cfg.hotkey_translate, "Ctrl+T");
        assert_eq!(cfg.candidate_hotkey(8), "9");
        assert_eq!(cfg.related_fetch_count, 10);
        assert_eq!(cfg.related_display_count, 7);
    }

    #[test]
    fn normalize_related_clamps_ranges() {
        let mut cfg = AppConfig::default();
        cfg.related_fetch_count = 0;
        cfg.related_display_count = 20;
        assert!(cfg.normalize_related());
        assert_eq!(cfg.related_fetch_count, 1);
        assert_eq!(cfg.related_display_count, 9);
    }

    #[test]
    fn load_creates_default_when_config_missing() {
        let p = AppConfig::path();
        assert!(!p.exists(), "测试目录不应存在 config.json：{}", p.display());
        let cfg = AppConfig::load();
        assert_eq!(cfg.cfg_version, CFG_VERSION);
        assert!(p.exists(), "缺失配置时应仅在程序同目录创建默认配置");
        let raw = std::fs::read_to_string(&p).expect("读取新建配置");
        for gone in ["hotkey_close", "display_duration_sec"] {
            assert!(!raw.contains(gone), "新建配置不应包含 {gone}");
        }
        assert!(raw.contains("\"cfg_version\": 8"));
        assert!(raw.contains("\"related_fetch_count\": 10"));
        assert!(raw.contains("\"related_display_count\": 7"));
        let _ = std::fs::remove_file(&p);
    }
}