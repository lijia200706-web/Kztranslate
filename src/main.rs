#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use eframe::egui;
use kztranslate::config::AppConfig;
use kztranslate::engine::db::Translator;
use kztranslate::platform;
use kztranslate::ui::app::App;

fn resolve_db() -> PathBuf {
    // 程序自身目录优先（避免从任意工作目录启动时误加载其它程序同名词典）；
    // 开发态回退工作目录 assets/dict/minedict.db。
    let cwd = std::env::current_dir().unwrap_or_default();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.to_path_buf()))
        .unwrap_or_default();
    let candidates = [
        exe_dir.join("dict").join("minedict.db"),
        cwd.join("dict").join("minedict.db"),
        exe_dir.join("assets").join("dict").join("minedict.db"),
        cwd.join("assets").join("dict").join("minedict.db"),
    ];
    for p in candidates {
        if p.exists() {
            return p;
        }
    }
    exe_dir.join("dict").join("minedict.db")
}

#[cfg(windows)]
fn show_error_box(title: &str, msg: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW;
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let t = wide(title);
    let m = wide(msg);
    unsafe {
        MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), 0x0000_0010);
    }
}

#[cfg(not(windows))]
fn show_error_box(_t: &str, _m: &str) {}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    let cfg = AppConfig::load();

    // 提权优先于单实例（避免提权重启时被自身互斥挡住）
    if platform::maybe_relaunch_elevated(cfg.run_as_admin) {
        return;
    }
    let _guard = match platform::ensure_single() {
        Some(g) => g,
        None => {
            show_error_box("Kztranslate", "程序已在运行。");
            return;
        }
    };
    platform::set_autostart(cfg.autostart);

    let db = resolve_db();
    let translator = match Translator::open(&db) {
        Ok(t) => t,
        Err(e) => {
            show_error_box("词典加载失败", &format!("{e}\n数据库路径：{}", db.display()));
            return;
        }
    };
    log::info!(
        "词典加载完成：{} 词条，{} 意思单元",
        translator.metadata().entries,
        translator.metadata().senses
    );

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(egui::IconData {
                rgba: include_bytes!("../assets/icons/tray_on.rgba").to_vec(),
                width: 32,
                height: 32,
            })
            .with_inner_size([1.0, 1.0])
            .with_position([-10000.0, -10000.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_taskbar(false)
            .with_active(false)
            .with_always_on_top(),
        ..Default::default()
    };

    let run = eframe::run_native(
        "Kztranslate",
        native_options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, translator, cfg)))),
    );
    if let Err(e) = run {
        show_error_box("启动失败", &e.to_string());
    }
}