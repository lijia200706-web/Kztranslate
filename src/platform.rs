//! Windows 平台集成：单实例、自启动、提权。

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_DWORD, REG_SZ,
};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow, SW_SHOWNORMAL};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 单实例守卫（持有命名互斥句柄至进程结束）。
pub struct SingleGuard(HANDLE);

impl Drop for SingleGuard {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// 获取单实例；已存在则返回 None。
pub fn ensure_single() -> Option<SingleGuard> {
    let name = wide("Local\\Kztranslate_Mutex_v1");
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if h.is_null() {
            log::warn!("单实例互斥创建失败，继续运行");
            return Some(SingleGuard(h));
        }
        const ERROR_ALREADY_EXISTS: u32 = 183;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(h);
            return None;
        }
        Some(SingleGuard(h))
    }
}

/// 写/删 HKCU Run 自启动项。
pub fn set_autostart(enable: bool) {
    let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value_name = wide("Kztranslate");
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        let r = RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_SET_VALUE, &mut hkey);
        if r != 0 {
            log::warn!("打开注册表 Run 键失败：{r}");
            return;
        }
        if enable {
            if let Ok(exe) = std::env::current_exe() {
                let cmd = format!("\"{}\" --autostart", exe.display());
                let data = wide(&cmd);
                let bytes = (data.len() * 2) as u32;
                let rr = RegSetValueExW(hkey, value_name.as_ptr(), 0, REG_SZ, data.as_ptr() as *const u8, bytes);
                if rr != 0 {
                    log::warn!("写自启动项失败：{rr}");
                }
            }
        } else {
            let _ = RegDeleteValueW(hkey, value_name.as_ptr());
        }
        RegCloseKey(hkey);
    }
}

/// 若配置要求管理员运行且本次尚未尝试，则通过 runas 重新启动（提权）。
/// 返回 true 表示已发起提权重启，调用方应退出当前实例。
pub fn maybe_relaunch_elevated(run_as_admin: bool) -> bool {
    if !run_as_admin {
        return false;
    }
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--elevation-attempt") {
        return false; // 已提权启动，防循环
    }
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(_) => return false,
    };
    let file = wide(&exe.display().to_string());
    let params = wide("--elevation-attempt");
    let op = wide("runas");
    unsafe {
        let r = ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
        (r as isize) > 32
    }
}
/// 系统是否为深色模式（读取 HKCU\...\Themes\Personalize\AppsUseLightTheme）。
pub fn system_dark() -> bool {
    let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let name = wide("AppsUseLightTheme");
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) != 0 {
            return false;
        }
        let mut ty: u32 = 0;
        let mut data: u32 = 1;
        let mut cb: u32 = std::mem::size_of::<u32>() as u32;
        let r = RegQueryValueExW(
            hkey,
            name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            &mut data as *mut u32 as *mut u8,
            &mut cb,
        );
        RegCloseKey(hkey);
        r == 0 && ty == REG_DWORD && data == 0
    }
}
/// 定位诊断：仅当环境变量 KZ_ANCHOR_LOG 存在时写入程序同目录 kz_anchor.log。
pub fn anchor_log(line: &str) {
    if std::env::var_os("KZ_ANCHOR_LOG").is_none() {
        return;
    }
    let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
    else {
        return;
    };
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("kz_anchor.log"))
    {
        let _ = writeln!(f, "{line}");
    }
}

/// 将指定标题的窗口置于前台（气泡显示后接收键盘，不受 eframe 异步 Focus 影响）。
pub fn focus_window(title: &str) {
    let t = wide(title);
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), t.as_ptr());
        if !hwnd.is_null() {
            let ok = SetForegroundWindow(hwnd);
            if ok == 0 {
                log::warn!("SetForegroundWindow 失败：{title}");
            }
        } else {
            log::warn!("未找到窗口：{title}");
        }
    }
}

/// 让“系统标题栏”跟随应用主题：dark=true 深色标题栏，false 浅色标题栏。
/// 通过 DWMWA_USE_IMMERSIVE_DARK_MODE 实现（Windows 10 1903+ / Win11 支持；更早系统忽略）。
/// 返回 true 表示已找到目标窗口并设置成功；窗口尚未创建时返回 false，调用方可择机重试。
pub fn set_titlebar_dark(title: &str, dark: bool) -> bool {
    let t = wide(title);
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), t.as_ptr());
        if hwnd.is_null() {
            return false;
        }
        let val: i32 = if dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &val as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
        true
    }
}