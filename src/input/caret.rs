//! 键盘选择文本时的位置：MSAA `AccessibleObjectFromWindow(OBJID_CARET)`。
//!
//! 按用户确定的分工：鼠标双击/拖动由 selection_tracker 记录鼠标锚点；
//! 只有键盘选择（Shift+方向键等）走这里，用系统 caret 的屏幕矩形定位气泡。
//!
//! 部分应用不实现 OBJID_CARET，此时按同一个 caret 语义依次尝试：
//! 控件 caret 窗口 → 前台窗口 → GUITHREADINFO 的 rcCaret（均为 caret 位置，不做逐应用特判）。

use std::time::Instant;

use windows::core::Interface;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::{AccessibleObjectFromWindow, IAccessible};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, GUITHREADINFO, OBJID_CARET,
};

/// 键盘选择的 caret 矩形（屏幕物理像素）；取不到返回 None。
pub fn caret_rect() -> Option<(f32, f32, f32, f32)> {
    let t0 = Instant::now();
    let r = std::thread::spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let r = caret_rect_inner();
        CoUninitialize();
        r
    })
    .join()
    .ok()
    .flatten();
    crate::platform::anchor_log(&format!("MSAA caret -> {r:?} ({}ms)", t0.elapsed().as_millis()));
    r
}

unsafe fn caret_rect_inner() -> Option<(f32, f32, f32, f32)> {
    let hwnd = GetForegroundWindow();
    if hwnd.0.is_null() {
        return None;
    }
    let mut pid: u32 = 0;
    let tid = GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == std::process::id() {
        return None;
    }

    let mut info: GUITHREADINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
    let has_info = GetGUIThreadInfo(tid, &mut info).is_ok();

    // 1) 控件自身的 caret 窗口（经典编辑控件一般走这条）。
    if has_info && !info.hwndCaret.0.is_null() {
        if let Some(r) = caret_from_window(info.hwndCaret, "caret-hwnd") {
            return Some(r);
        }
    }
    // 2) 前台窗口的 OBJID_CARET。
    if let Some(r) = caret_from_window(hwnd, "foreground") {
        return Some(r);
    }
    // 3) GUITHREADINFO.rcCaret（客户区坐标，需 ClientToScreen）。
    if has_info && info.rcCaret.right > info.rcCaret.left && info.rcCaret.bottom > info.rcCaret.top
    {
        let caret_hwnd = if info.hwndCaret.0.is_null() {
            hwnd
        } else {
            info.hwndCaret
        };
        let mut tl = POINT {
            x: info.rcCaret.left,
            y: info.rcCaret.top,
        };
        let mut br = POINT {
            x: info.rcCaret.right,
            y: info.rcCaret.bottom,
        };
        if ClientToScreen(caret_hwnd, &mut tl).as_bool()
            && ClientToScreen(caret_hwnd, &mut br).as_bool()
        {
            let r = (
                tl.x as f32,
                tl.y as f32,
                br.x.max(tl.x + 1) as f32,
                br.y.max(tl.y + 1) as f32,
            );
            crate::platform::anchor_log(&format!("MSAA caret source=rcCaret -> {r:?}"));
            return Some(r);
        }
    }
    crate::platform::anchor_log("MSAA caret: no caret available");
    None
}

unsafe fn caret_from_window(hwnd: HWND, source: &str) -> Option<(f32, f32, f32, f32)> {
    let mut raw: *mut core::ffi::c_void = std::ptr::null_mut();
    if let Err(e) = AccessibleObjectFromWindow(hwnd, OBJID_CARET.0 as u32, &IAccessible::IID, &mut raw)
    {
        crate::platform::anchor_log(&format!(
            "MSAA caret source={source} err=0x{:08X}",
            e.code().0 as u32
        ));
        return None;
    }
    if raw.is_null() {
        return None;
    }
    let acc = IAccessible::from_raw(raw);

    // varChild = CHILDID_SELF (VT_I4, 0)
    let mut var = VARIANT::default();
    {
        let p = &mut *var.Anonymous.Anonymous;
        p.vt = VT_I4;
        p.Anonymous.lVal = 0;
    }
    let (mut x, mut y, mut w, mut h) = (0i32, 0i32, 0i32, 0i32);
    if acc.accLocation(&mut x, &mut y, &mut w, &mut h, &var).is_err() {
        crate::platform::anchor_log(&format!("MSAA caret source={source} accLocation failed"));
        return None;
    }
    if w <= 0 || h <= 0 {
        return None;
    }
    let r = (x as f32, y as f32, (x + w) as f32, (y + h) as f32);
    crate::platform::anchor_log(&format!("MSAA caret source={source} -> {r:?}"));
    Some(r)
}