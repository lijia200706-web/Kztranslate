//! 方案一：模拟 Ctrl+C 抓取选中文本（随后恢复原剪贴板）；替换用 Unicode 键盘注入。
//!
//! 兼容性要点：
//! - 不在复制前后反复打开剪贴板（会与目标应用的复制争抢剪贴板，导致复制失败）；
//! - 热键含 Alt/Shift 时先等待用户松手，再注入 Ctrl+C（避免 Alt+Ctrl+C 之类坏组合）；
//! - 发送 Ctrl+C 后等待复制完成，只读取一次剪贴板。
//! - 替换不写剪贴板、不做固定延时：把替换词作为 Unicode 键盘输入一次性注入，
//!   从根本上消除“恢复剪贴板早于目标应用读取”的竞态。

use std::time::{Duration, Instant};

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, KEYBDINPUT, INPUT_KEYBOARD, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_CONTROL, VK_C, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

fn make_key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn make_unicode(unit: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0,
                wScan: unit,
                dwFlags: KEYEVENTF_UNICODE | if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send_ctrl(vk: VIRTUAL_KEY) {
    let ins = [
        make_key(VK_CONTROL, false),
        make_key(vk, false),
        make_key(vk, true),
        make_key(VK_CONTROL, true),
    ];
    unsafe {
        SendInput(ins.len() as u32, ins.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}

/// 每个 UTF-16 单元生成一对“按下 + 抬起”事件（代理对会自然拆成四个事件）。
fn unicode_inputs(text: &str) -> Vec<INPUT> {
    let mut ins: Vec<INPUT> = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        ins.push(make_unicode(unit, false));
        ins.push(make_unicode(unit, true));
    }
    ins
}

/// 把 `text` 作为 Unicode 键盘输入注入当前前台窗口（绕过剪贴板与输入法）。
fn send_unicode_text(text: &str) -> Result<(), String> {
    let ins = unicode_inputs(text);
    if ins.is_empty() {
        return Ok(());
    }
    let sent = unsafe {
        SendInput(ins.len() as u32, ins.as_ptr(), std::mem::size_of::<INPUT>() as i32)
    };
    if sent == ins.len() as u32 {
        Ok(())
    } else {
        Err(format!("Unicode 注入被拒绝：{sent}/{}", ins.len()))
    }
}

fn save_clip() -> Option<String> {
    arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok())
}
fn set_clip(s: &str) {
    if let Ok(mut c) = arboard::Clipboard::new() {
        let _ = c.set_text(s.to_string());
    }
}
fn clear_clip() {
    if let Ok(mut c) = arboard::Clipboard::new() {
        let _ = c.clear();
    }
}
fn restore(orig: &Option<String>) {
    match orig {
        Some(t) => set_clip(t),
        None => clear_clip(),
    }
}

/// 当前前台窗口句柄（Tab 替换前切回原窗口用）。
pub fn foreground_hwnd() -> isize {
    unsafe { GetForegroundWindow() as isize }
}
pub fn set_foreground(hwnd: isize) {
    unsafe {
        SetForegroundWindow(hwnd as *mut core::ffi::c_void);
    }
}

/// 等到目标窗口真正回到前台（替代固定 sleep）。
pub fn wait_foreground(hwnd: isize, timeout: Duration) -> bool {
    let start = Instant::now();
    loop {
        if foreground_hwnd() == hwnd {
            return true;
        }
        if start.elapsed() >= timeout {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// 是否已松开 Alt/Shift/Win（这些按住会把我们注入的 Ctrl+C 变成错误组合）。
fn modifiers_released() -> bool {
    for vk in [VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN] {
        let s = unsafe { GetAsyncKeyState(vk as i32) };
        if (s as u16) & 0x8000 != 0 {
            return false;
        }
    }
    true
}

/// 等待 Ctrl/Alt/Shift/Win 全部松开，避免注入的字符被目标应用当作快捷键组合。
/// 有明确条件（按键状态）与超时上限，用户长按不放时不会卡死替换。
pub fn wait_modifiers_released(timeout: Duration) {
    let start = Instant::now();
    loop {
        let held = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
            .iter()
            .any(|&vk| (unsafe { GetAsyncKeyState(vk as i32) } as u16) & 0x8000 != 0);
        if !held || start.elapsed() >= timeout {
            return;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}

pub fn read_selection() -> Result<String, String> {
    let orig = save_clip();
    // 等到修饰键松开即继续（通常几十毫秒；最多约 160ms）。
    for _ in 0..20 {
        if modifiers_released() {
            break;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    let seq0 = unsafe { GetClipboardSequenceNumber() };
    send_ctrl(VK_C);
    // 等到“复制真正发生”（序列号变化）即继续，通常几十毫秒；最多约 300ms。
    let mut copied = false;
    for _ in 0..30 {
        std::thread::sleep(Duration::from_millis(10));
        if unsafe { GetClipboardSequenceNumber() } != seq0 {
            copied = true;
            break;
        }
    }
    let got = save_clip();
    restore(&orig);
    if !copied {
        // 序列号未变 = 没有发生复制（无选中）→ 不误翻旧剪贴板。
        return Err("无选中文本".into());
    }
    match got {
        Some(t) => {
            let t = t.trim().to_string();
            if t.is_empty() {
                Err("无选中文本".into())
            } else {
                Ok(t)
            }
        }
        None => Err("无选中文本".into()),
    }
}

/// 用 Unicode 键盘输入覆盖当前选区（不写剪贴板，不依赖固定延时）。
pub fn replace_selection(word: &str) -> Result<(), String> {
    send_unicode_text(word)
}
#[cfg(test)]
mod tests {
    use super::*;

    fn ki(input: &INPUT) -> KEYBDINPUT {
        unsafe { input.Anonymous.ki }
    }

    #[test]
    fn unicode_injection_builds_press_release_per_unit() {
        let ins = unicode_inputs("A中");
        assert_eq!(ins.len(), 4);
        for (i, input) in ins.iter().enumerate() {
            assert_eq!(input.r#type, INPUT_KEYBOARD);
            let k = ki(input);
            assert_eq!(k.wVk, 0);
            assert_ne!(k.dwFlags & KEYEVENTF_UNICODE, 0);
            assert_eq!(k.dwFlags & KEYEVENTF_KEYUP != 0, i % 2 == 1, "按下/抬起应交替");
        }
        let units: Vec<u16> = ins.iter().map(|i| ki(i).wScan).collect();
        assert_eq!(units, vec![b'A' as u16, b'A' as u16, '中' as u16, '中' as u16]);
    }

    #[test]
    fn unicode_injection_handles_surrogate_pairs() {
        // emoji 在 UTF-16 中是两个代理单元，每个单元一对按下/抬起。
        assert_eq!(unicode_inputs("🙂").len(), 4);
        assert!(unicode_inputs("").is_empty());
    }
}