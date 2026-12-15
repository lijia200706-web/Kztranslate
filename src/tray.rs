//! 系统托盘：独立线程 + 自带 Win32 消息循环，与 egui/winit 隔离。
//! 切换“禁用快捷键”只做**原地更新**（图标 + 菜单勾选），不销毁/重建托盘，避免图标闪一下。
//! 换快捷键也只更新菜单文本，不重建。

use std::sync::mpsc::{channel, Sender};
use std::time::Duration;

use tray_icon::menu::{CheckMenuItem, Menu, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
};

pub struct TrayIds {
    pub disable: MenuId,
    pub settings: MenuId,
    pub quit: MenuId,
}

enum TrayCmd {
    SetState(bool),
    SetHotkey(String),
}

pub struct Tray {
    cmd: Sender<TrayCmd>,
    pub ids: TrayIds,
}

impl Tray {
    /// 原地切换禁用状态：更新菜单勾选 + 托盘图标（启用蓝钻 / 禁用灰钻）。
    pub fn set_disabled(&self, disabled: bool) {
        let _ = self.cmd.send(TrayCmd::SetState(disabled));
    }

    /// 原地更新菜单里的快捷键显示文本。
    pub fn set_hotkey(&self, translate: &str) {
        let _ = self.cmd.send(TrayCmd::SetHotkey(translate.to_string()));
    }
}

struct Handles {
    tray: TrayIcon,
    disable: CheckMenuItem,
    info: MenuItem,
}

pub fn spawn(disabled: bool, translate: &str) -> Option<Tray> {
    let (init_tx, init_rx) = channel::<Option<TrayIds>>();
    let (cmd_tx, cmd_rx) = channel::<TrayCmd>();
    let t0 = translate.to_string();
    std::thread::spawn(move || {
        let handles = match build_impl(disabled, &t0) {
            Ok((h, ids)) => {
                let _ = init_tx.send(Some(ids));
                Some(h)
            }
            Err(e) => {
                log::warn!("托盘创建失败：{e}");
                let _ = init_tx.send(None);
                None
            }
        };
        loop {
            while let Ok(cmd) = cmd_rx.try_recv() {
                if let Some(h) = &handles {
                    match cmd {
                        TrayCmd::SetState(d) => {
                            h.disable.set_checked(d);
                            let _ = h.tray.set_icon(Some(make_icon(d)));
                        }
                        TrayCmd::SetHotkey(t) => {
                            h.info.set_text(format!("翻译    {t}"));
                        }
                    }
                }
            }
            let _ = handles.as_ref();
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    let ids = init_rx.recv_timeout(Duration::from_secs(3)).ok()??;
    Some(Tray { cmd: cmd_tx, ids })
}

fn build_impl(disabled: bool, translate: &str) -> Result<(Handles, TrayIds), String> {
    let menu = Menu::new();
    let disable = CheckMenuItem::new("禁用启动快捷键", true, disabled, None);
    let info = MenuItem::new(format!("翻译    {translate}"), false, None);
    let settings = MenuItem::new("首选项", true, None);
    let sep = PredefinedMenuItem::separator();
    let quit = MenuItem::new("退出", true, None);
    let ids = TrayIds {
        disable: disable.id().clone(),
        settings: settings.id().clone(),
        quit: quit.id().clone(),
    };
    let _ = menu.append(&disable);
    let _ = menu.append(&info);
    let _ = menu.append(&settings);
    let _ = menu.append(&sep);
    let _ = menu.append(&quit);

    let tray = TrayIconBuilder::new()
        .with_tooltip("Kztranslate")
        .with_icon(make_icon(disabled))
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_menu_on_right_click(true)
        .build()
        .map_err(|e| e.to_string())?;
    Ok((Handles { tray, disable, info }, ids))
}

fn make_icon(disabled: bool) -> Icon {
    let bytes: &[u8] = if disabled {
        include_bytes!("../assets/icons/tray_off.rgba")
    } else {
        include_bytes!("../assets/icons/tray_on.rgba")
    };
    Icon::from_rgba(bytes.to_vec(), 32, 32).expect("icon")
}