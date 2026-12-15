//! 记录最近一次文本选择动作，供气泡定位：
//! - 鼠标双击 → 双击点下方几 px；
//! - 鼠标拖动 → 按下点与松开点的中心下方几 px（从前往后/从后往前拖都一样）；
//! - 键盘选择（Shift+方向键/Home/End/PageUp/PageDown、Ctrl+A）→ 位置交给 MSAA OBJID_CARET。
//!
//! 低级鼠标/键盘钩子安装在 egui 主线程（winit 消息循环）上，回调只更新内存状态。

use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_A, VK_CONTROL, VK_DOWN, VK_END, VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR,
    VK_RIGHT, VK_SHIFT, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, SetWindowsHookExW, KBDLLHOOKSTRUCT, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_SYSKEYDOWN,
};

#[derive(Clone, Copy)]
enum MouseSel {
    Point { x: i32, y: i32, at: Instant },
    Center { x: i32, y: i32, at: Instant },
}

impl MouseSel {
    fn at(self) -> Instant {
        match self {
            Self::Point { at, .. } | Self::Center { at, .. } => at,
        }
    }
}

/// 本次翻译应使用的锚点来源。
#[derive(Clone, Copy, Debug)]
pub enum AnchorRequest {
    /// 双击点（气泡放该点下方）。
    Point { x: i32, y: i32 },
    /// 拖动选择的起止中心（气泡放该中心下方）。
    Center { x: i32, y: i32 },
    /// 键盘选择：由 MSAA OBJID_CARET 给出插入符位置。
    Caret,
}

struct State {
    last_mouse: Option<MouseSel>,
    last_keyboard: Option<Instant>,
    pending_down: Option<(i32, i32)>,
}

impl State {
    const fn new() -> Self {
        Self {
            last_mouse: None,
            last_keyboard: None,
            pending_down: None,
        }
    }
}

static STATE: Mutex<State> = Mutex::new(State::new());
static INSTALLED: OnceLock<()> = OnceLock::new();

/// 幂等安装低级鼠标/键盘钩子；必须在有消息循环的线程调用（egui 主线程）。
pub fn install() {
    INSTALLED.get_or_init(|| unsafe {
        let hmod = GetModuleHandleW(std::ptr::null());
        let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), hmod, 0);
        let keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), hmod, 0);
        if mouse.is_null() || keyboard.is_null() {
            log::warn!("选区跟踪钩子安装失败：mouse={mouse:?}, keyboard={keyboard:?}");
        } else {
            log::debug!("选区跟踪钩子已安装");
        }
    });
}

unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = &*(lparam as *const MSLLHOOKSTRUCT);
        let msg = wparam as u32;
        if msg == WM_LBUTTONDOWN {
            on_down(info.pt.x, info.pt.y);
        } else if msg == WM_LBUTTONUP {
            on_up(info.pt.x, info.pt.y);
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam as u32;
        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            let info = &*(lparam as *const KBDLLHOOKSTRUCT);
            let vk = info.vkCode;
            let shift = (GetAsyncKeyState(VK_SHIFT as i32) as u16) & 0x8000 != 0;
            let ctrl = (GetAsyncKeyState(VK_CONTROL as i32) as u16) & 0x8000 != 0;
            let nav = vk == VK_LEFT as u32
                || vk == VK_RIGHT as u32
                || vk == VK_UP as u32
                || vk == VK_DOWN as u32
                || vk == VK_HOME as u32
                || vk == VK_END as u32
                || vk == VK_PRIOR as u32
                || vk == VK_NEXT as u32;
            if (shift && nav) || (ctrl && vk == VK_A as u32) {
                if let Ok(mut st) = STATE.lock() {
                    st.last_keyboard = Some(Instant::now());
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

fn on_down(x: i32, y: i32) {
    if let Ok(mut st) = STATE.lock() {
        st.pending_down = Some((x, y));
    }
}

fn on_up(x: i32, y: i32) {
    let now = Instant::now();
    let Ok(mut st) = STATE.lock() else { return };
    let Some((sx, sy)) = st.pending_down.take() else { return };

    let moved = (x - sx).abs() > 3 || (y - sy).abs() > 3;
    if moved {
        // 拖动选择：取开始与结束的平均中心（方向无关）。
        st.last_mouse = Some(MouseSel::Center {
            x: (sx + x) / 2,
            y: (sy + y) / 2,
            at: now,
        });
    } else {
        // 单击/双击/三击：都记录点击点；单击没有选中文本时抓取会失败，不会显示气泡。
        st.last_mouse = Some(MouseSel::Point { x, y, at: now });
    }
}

fn mouse_sel_request(m: MouseSel) -> AnchorRequest {
    match m {
        MouseSel::Point { x, y, .. } => AnchorRequest::Point { x, y },
        MouseSel::Center { x, y, .. } => AnchorRequest::Center { x, y },
    }
}

/// 取本次翻译应使用的锚点来源：最近一次选择是键盘就交给 OBJID_CARET，
/// 否则用鼠标双击点/拖动中心。
pub fn anchor_request() -> Option<AnchorRequest> {
    let st = STATE.lock().ok()?;
    match (st.last_mouse, st.last_keyboard) {
        (Some(m), Some(k)) if k > m.at() => Some(AnchorRequest::Caret),
        (Some(m), _) => Some(mouse_sel_request(m)),
        (None, Some(_)) => Some(AnchorRequest::Caret),
        (None, None) => None,
    }
}

/// 最近一次鼠标选择锚点（键盘选择但 OBJID_CARET 不可用时兜底）。
pub fn mouse_anchor() -> Option<AnchorRequest> {
    let st = STATE.lock().ok()?;
    st.last_mouse.map(mouse_sel_request)
}