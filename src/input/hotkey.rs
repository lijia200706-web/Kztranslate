//! 全局热键：进程内只创建一个 manager；改键/暂停都用 unregister/register（不 Drop，避免阻塞主线程）。
//! 优先使用配置的翻译热键；被占用/非法时依次回退 Ctrl+T / Alt+T。

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::config::{parse_hotkey, AppConfig};

pub enum HotkeyAction {
    Translate,
}

pub struct HotkeyManager {
    manager: GlobalHotKeyManager,
    current: Option<HotKey>,
    translate_id: u32,
}

impl HotkeyManager {
    pub fn new(cfg: &AppConfig) -> Result<Self, Box<dyn std::error::Error>> {
        let manager = GlobalHotKeyManager::new()?;
        let mut this = Self {
            manager,
            current: None,
            translate_id: 0,
        };
        this.apply(cfg)?;
        Ok(this)
    }

    /// 按配置重新注册（先注销旧热键，不销毁 manager）。
    pub fn apply(&mut self, cfg: &AppConfig) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(hk) = self.current.take() {
            let _ = self.manager.unregister(hk);
        }
        let mut cands: Vec<String> = vec![cfg.hotkey_translate.clone()];
        for c in ["Ctrl+T", "Alt+T"] {
            if !cands.iter().any(|x| x == c) {
                cands.push(c.to_string());
            }
        }
        for cand in cands {
            if let Some((m, c)) = parse_hotkey(&cand) {
                let hk = HotKey::new(Some(m), c);
                let id = hk.id();
                match self.manager.register(hk.clone()) {
                    Ok(()) => {
                        self.current = Some(hk);
                        self.translate_id = id;
                        log::info!("已注册翻译热键：{cand}");
                        return Ok(());
                    }
                    Err(e) => log::warn!("热键 {cand} 注册失败：{e}"),
                }
            }
        }
        Err("所有候选热键注册失败（可能被其它程序占用）".into())
    }

    /// 暂停：仅注销当前热键，保留 manager（避免 Drop 阻塞）。
    pub fn pause(&mut self) {
        if let Some(hk) = self.current.take() {
            let _ = self.manager.unregister(hk);
        }
    }

    pub fn poll(&self) -> Vec<HotkeyAction> {
        let mut out = Vec::new();
        while let Ok(ev) = GlobalHotKeyEvent::receiver().try_recv() {
            if ev.state() == HotKeyState::Pressed && ev.id() == self.translate_id {
                out.push(HotkeyAction::Translate);
            }
        }
        out
    }
}