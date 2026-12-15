//! egui 应用：Ctrl+T 抓取选中→翻译→贴在最近一次文本选择处气泡（常驻、聚焦、Esc 关闭、失焦关闭、替换）；托盘常驻；设置窗口 deferred。

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use global_hotkey::hotkey::{Code, Modifiers};
use egui::{Pos2, Vec2, ViewportCommand};

use crate::config::AppConfig;
use crate::engine::bubble_model::BubbleModel;
use crate::engine::db::{DictMeta, Translator};
use crate::input::capture;
use crate::input::hotkey::{HotkeyAction, HotkeyManager};
use crate::input::selection_tracker::AnchorRequest;
use crate::tray::{self, Tray};

fn code_to_egui(code: Code) -> Option<egui::Key> {
    Some(match code {
        Code::Tab => egui::Key::Tab,
        Code::Space => egui::Key::Space,
        Code::Enter => egui::Key::Enter,
        Code::Escape => egui::Key::Escape,
        Code::KeyA => egui::Key::A,
        Code::KeyB => egui::Key::B,
        Code::KeyC => egui::Key::C,
        Code::KeyD => egui::Key::D,
        Code::KeyE => egui::Key::E,
        Code::KeyF => egui::Key::F,
        Code::KeyG => egui::Key::G,
        Code::KeyH => egui::Key::H,
        Code::KeyI => egui::Key::I,
        Code::KeyJ => egui::Key::J,
        Code::KeyK => egui::Key::K,
        Code::KeyL => egui::Key::L,
        Code::KeyM => egui::Key::M,
        Code::KeyN => egui::Key::N,
        Code::KeyO => egui::Key::O,
        Code::KeyP => egui::Key::P,
        Code::KeyQ => egui::Key::Q,
        Code::KeyR => egui::Key::R,
        Code::KeyS => egui::Key::S,
        Code::KeyT => egui::Key::T,
        Code::KeyU => egui::Key::U,
        Code::KeyV => egui::Key::V,
        Code::KeyW => egui::Key::W,
        Code::KeyX => egui::Key::X,
        Code::KeyY => egui::Key::Y,
        Code::KeyZ => egui::Key::Z,
        Code::Digit0 => egui::Key::Num0,
        Code::Digit1 => egui::Key::Num1,
        Code::Digit2 => egui::Key::Num2,
        Code::Digit3 => egui::Key::Num3,
        Code::Digit4 => egui::Key::Num4,
        Code::Digit5 => egui::Key::Num5,
        Code::Digit6 => egui::Key::Num6,
        Code::Digit7 => egui::Key::Num7,
        Code::Digit8 => egui::Key::Num8,
        Code::Digit9 => egui::Key::Num9,
        _ => return None,
    })
}

const FADE_MS: f32 = 180.0;
const FOCUS_GRACE_MS: u64 = 260;
/// 气泡与锚点的间距（逻辑点）；实际使用时乘 DPI，避免高 DPI 下按物理像素贴住文字。
const ANCHOR_GAP: f32 = 18.0;

enum TrayAct {
    Quit,
    Toggle,
    Settings,
}

struct SettingsState {
    cfg: AppConfig,
    meta: DictMeta,
    save: bool,
    cancel: bool,
    close: bool,
    capturing: Option<u8>,
    tab: usize,
    /// 样式是否已在首选项窗口首帧应用（避免每帧重建 visuals/style）。
    styled: bool,
    related_fetch_text: String,
    related_display_text: String,
    logo: Option<egui::TextureHandle>,
}

/// 解析气泡主题：只在这里读一次系统主题，渲染侧不再每帧访问注册表。
fn resolve_dark(cfg: &AppConfig) -> bool {
    match cfg.theme.as_str() {
        "dark" => true,
        "system" => crate::platform::system_dark(),
        _ => false,
    }
}

/// 鼠标点锚点：宽高为 1px，气泡会贴在该点下方并水平居中。
fn point_rect(x: i32, y: i32) -> Option<(f32, f32, f32, f32)> {
    Some((x as f32, y as f32, x as f32 + 1.0, y as f32 + 1.0))
}

fn setup_fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    let mut order: Vec<String> = Vec::new();
    if let Some(b) = ["segoeui.ttf", "arial.ttf"]
        .iter()
        .find_map(|f| std::fs::read(format!("C:/Windows/Fonts/{f}")).ok())
    {
        defs.font_data
            .insert("seg".to_owned(), Arc::new(egui::FontData::from_owned(b)));
        order.push("seg".to_owned());
    }
    if let Some(b) = ["Deng.ttf", "simhei.ttf", "simsun.ttc"]
        .iter()
        .find_map(|f| std::fs::read(format!("C:/Windows/Fonts/{f}")).ok())
    {
        defs.font_data
            .insert("cjk".to_owned(), Arc::new(egui::FontData::from_owned(b)));
        order.push("cjk".to_owned());
    }
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        if let Some(list) = defs.families.get_mut(&family) {
            for (i, n) in order.iter().enumerate() {
                list.insert(i, n.clone());
            }
        }
    }
    ctx.set_fonts(defs);
    log::info!("字体族置顶：{order:?}");
}

pub struct App {
    translator: Translator,
    cfg: AppConfig,
    hotkey: Option<HotkeyManager>,
    hotkey_retry: u8,
    tray: Option<Tray>,
    pending: Option<BubbleModel>,
    pending_replace: Option<String>,
    target_hwnd: isize,
    visible: bool,
    fading: Option<Instant>,
    shown_at: Option<Instant>,
    /// 文本锚点（鼠标选择点/键盘 caret，物理屏幕像素）。没有锚点就不显示气泡。
    anchor_rect: Option<(f32, f32, f32, f32)>,
    bubble_size: Vec2,
    bubble_content_w: f32,
    related_page: usize,
    placed_scale: f32,
    dark: bool,
    settings_open: bool,
    settings_titlebar_applied: bool,
    settings_shared: Arc<Mutex<SettingsState>>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, translator: Translator, cfg: AppConfig) -> Self {
        setup_fonts(&cc.egui_ctx);
        let tray = tray::spawn(cfg.hotkeys_disabled, &cfg.hotkey_translate);
        let meta = translator.metadata().clone();
        let settings_shared = Arc::new(Mutex::new(SettingsState {
            cfg: cfg.clone(),
            meta,
            save: false,
            cancel: false,
            close: false,
            capturing: None,
            tab: 0,
            styled: false,
            related_fetch_text: String::new(),
            related_display_text: String::new(),
            logo: None,
        }));
        cc.egui_ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(1.0, 1.0)));
        cc.egui_ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(-10000.0, -10000.0)));
        let dark = resolve_dark(&cfg);
        Self {
            translator,
            cfg,
            hotkey: None,
            hotkey_retry: 0,
            tray,
            pending: None,
            pending_replace: None,
            target_hwnd: 0,
            visible: false,
            fading: None,
            shown_at: None,
            anchor_rect: None,
            bubble_size: Vec2::ZERO,
            bubble_content_w: 0.0,
            related_page: 0,
            placed_scale: 1.0,
            dark,
            settings_open: false,
            settings_titlebar_applied: false,
            settings_shared,
        }
    }

    fn build_hotkeys(cfg: &AppConfig) -> Option<HotkeyManager> {
        if cfg.hotkeys_disabled {
            return None;
        }
        match HotkeyManager::new(cfg) {
            Ok(h) => Some(h),
            Err(e) => {
                log::warn!("注册全局热键失败：{e}");
                None
            }
        }
    }

    fn sync_tray(&mut self) {
        if let Some(t) = &self.tray {
            t.set_disabled(self.cfg.hotkeys_disabled);
            t.set_hotkey(&self.cfg.hotkey_translate);
        } else {
            self.tray = tray::spawn(self.cfg.hotkeys_disabled, &self.cfg.hotkey_translate);
        }
    }

    /// 应用快捷键：先注销旧热键（Drop），再注册新热键，并同步托盘显示。
    fn apply_hotkeys(&mut self) {
        self.hotkey_retry = 0;
        if self.cfg.hotkeys_disabled {
            if let Some(h) = &mut self.hotkey {
                h.pause();
            }
        } else if let Some(h) = &mut self.hotkey {
            if let Err(e) = h.apply(&self.cfg) {
                log::warn!("应用热键失败：{e}");
            }
        } else {
            self.hotkey = Self::build_hotkeys(&self.cfg);
        }
        self.sync_tray();
    }

    fn rebuild_after_toggle(&mut self) {
        self.cfg.save();
        if self.settings_open {
            // 设置窗口打开期间热键已暂停，保存/取消后再统一恢复。
            self.sync_tray();
        } else {
            self.apply_hotkeys();
        }
    }

    fn handle_translate(&mut self, ctx: &egui::Context) {
        self.target_hwnd = capture::foreground_hwnd();
        // 鼠标双击/拖动用钩子记录的点；键盘选择用 MSAA OBJID_CARET 的插入符位置。
        let request = crate::input::selection_tracker::anchor_request();
        let mut anchor = match request {
            Some(AnchorRequest::Point { x, y }) | Some(AnchorRequest::Center { x, y }) => {
                point_rect(x, y)
            }
            Some(AnchorRequest::Caret) => crate::input::caret::caret_rect(),
            None => None,
        };
        if anchor.is_none() {
            if let Some(AnchorRequest::Point { x, y } | AnchorRequest::Center { x, y }) =
                crate::input::selection_tracker::mouse_anchor()
            {
                anchor = point_rect(x, y);
            }
        }
        crate::platform::anchor_log(&format!(
            "hotkey fg={} request={request:?} anchor={anchor:?}",
            self.target_hwnd
        ));
        self.anchor_rect = anchor;
        match capture::read_selection() {
            Ok(text) => {
                let chars = text.chars().count();
                let r = self
                    .translator
                    .translate_with_limit(&text, self.cfg.related_fetch_count as usize);
                crate::platform::anchor_log(&format!(
                    "selection ok chars={chars} hit={}",
                    r.is_hit()
                ));
                if let Some(m) = r.model {
                    self.pending = Some(m);
                    self.pending_replace = r.replace_word;
                    self.show_bubble(ctx);
                }
            }
            Err(e) => {
                crate::platform::anchor_log(&format!("selection err={e}"));
                log::warn!("抓取选区失败：{e}");
            }
        }
    }

    fn do_replace(&mut self, ctx: &egui::Context) {
        let Some(word) = self.pending_replace.take() else {
            self.finalize_hide(ctx);
            return;
        };
        self.finalize_hide(ctx);
        capture::set_foreground(self.target_hwnd);
        if !capture::wait_foreground(self.target_hwnd, Duration::from_millis(300)) {
            log::warn!("替换失败：目标窗口未回到前台（hwnd={}）", self.target_hwnd);
            return;
        }
        // 等物理修饰键松开再注入 Unicode 字符，避免被目标应用当作快捷键组合；有超时上限。
        capture::wait_modifiers_released(Duration::from_millis(160));
        match capture::replace_selection(&word) {
            Ok(()) => log::debug!("已替换为：{word}"),
            Err(e) => log::debug!("替换失败（静默）：{e}"),
        }
    }

    fn hotkey_pressed(&self, ctx: &egui::Context, hotkey: &str) -> bool {
        let Some((mods, code)) = crate::config::parse_hotkey(hotkey) else {
            return false;
        };
        let Some(key) = code_to_egui(code) else {
            return false;
        };
        let ctrl = mods.contains(Modifiers::CONTROL);
        let alt = mods.contains(Modifiers::ALT);
        let shift = mods.contains(Modifiers::SHIFT);
        // 用按键事件自带的修饰键判断；全局 i.modifiers 在窗口刚获得焦点时可能滞后/卡住。
        ctx.input(|i| {
            i.events.iter().any(|ev| {
                matches!(
                    ev,
                    egui::Event::Key { key: k, pressed: true, modifiers, .. }
                        if *k == key
                            && modifiers.ctrl == ctrl
                            && modifiers.alt == alt
                            && modifiers.shift == shift
                )
            })
        })
    }

    fn replace_key_pressed(&self, ctx: &egui::Context) -> bool {
        self.hotkey_pressed(ctx, &self.cfg.hotkey_replace)
    }

    /// 按候选词快捷键，用当前页 related 的对应项执行替换。
    fn do_replace_candidate(&mut self, ctx: &egui::Context, index: usize) {
        let per = self.related_per_page();
        let Some(word) = self
            .pending
            .as_ref()
            .and_then(|m| m.related.get(self.related_page * per + index))
            .cloned()
        else {
            return;
        };
        let Some(word) = crate::engine::sanitize::sanitize_replace(&word) else {
            return;
        };
        self.pending_replace = Some(word);
        self.do_replace(ctx);
    }

    fn related_per_page(&self) -> usize {
        (self.cfg.related_display_count.clamp(1, 9)) as usize
    }

    fn related_page_count(&self) -> usize {
        let Some(m) = &self.pending else { return 0 };
        let per = self.related_per_page();
        if m.related.is_empty() {
            0
        } else {
            (m.related.len() + per - 1) / per
        }
    }

    fn related_page_len(&self) -> usize {
        let Some(m) = &self.pending else { return 0 };
        let per = self.related_per_page();
        let start = self.related_page * per;
        m.related.len().saturating_sub(start).min(per)
    }

    /// 渲染/测量用模型：只保留当前页的近义/候选。
    fn display_model(&self, m: &BubbleModel) -> BubbleModel {
        let per = self.related_per_page();
        let start = self.related_page * per;
        let mut out = m.clone();
        out.related = m.related.iter().skip(start).take(per).cloned().collect();
        out
    }

    fn refresh_bubble_layout(&mut self, ctx: &egui::Context) {
        let Some(m) = self.pending.clone() else { return };
        let display = self.display_model(&m);
        let layout = crate::ui::bubble::measure(ctx, &display);
        self.bubble_content_w = layout.content_w;
        self.bubble_size = layout.window;
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(layout.window));
        self.place_bubble(ctx);
        ctx.request_repaint();
    }

    /// `<`/`>`/PgUp/PgDn 翻页；没有多页时返回 None。
    fn page_nav(&self, ctx: &egui::Context) -> Option<i32> {
        if self.related_page_count() <= 1 {
            return None;
        }
        ctx.input(|i| {
            if i.key_pressed(egui::Key::PageUp)
                || i.key_pressed(egui::Key::Comma)
                || i.key_pressed(egui::Key::Minus)
            {
                Some(-1)
            } else if i.key_pressed(egui::Key::PageDown)
                || i.key_pressed(egui::Key::Period)
                || i.key_pressed(egui::Key::Equals)
            {
                Some(1)
            } else {
                None
            }
        })
    }

    fn turn_related_page(&mut self, ctx: &egui::Context, dir: i32) {
        let total = self.related_page_count();
        if total <= 1 {
            return;
        }
        let next = if dir < 0 {
            self.related_page.saturating_sub(1)
        } else {
            (self.related_page + 1).min(total - 1)
        };
        if next != self.related_page {
            self.related_page = next;
            self.refresh_bubble_layout(ctx);
        }
    }

    fn show_bubble(&mut self, ctx: &egui::Context) {
        if self.anchor_rect.is_none() {
            log::debug!("未获取到文本位置，不显示气泡");
            return;
        }
        let Some(_m) = self.pending.clone() else { return };
        self.related_page = 0;
        // 主题在“每次显示气泡”时解析一次；渲染时直接用缓存值，不每帧读注册表。
        self.dark = resolve_dark(&self.cfg);
        self.refresh_bubble_layout(ctx);
        self.visible = true;
        self.fading = None;
        self.shown_at = Some(Instant::now());
        // 气泡显示期间禁用输入法，避免中文 IME 吞掉 Tab/数字候选键。
        ctx.send_viewport_cmd(ViewportCommand::IMEAllowed(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        crate::platform::focus_window("Kztranslate");
        ctx.request_repaint();
    }

    /// 贴在锚点下方并水平居中（输入法候选窗行为）；下方放不下则翻到上方。
    /// 锚点是屏幕物理像素，按当前 DPI 换算为 egui 逻辑点。
    fn place_bubble(&mut self, ctx: &egui::Context) {
        let Some((l, t, r, b)) = self.anchor_rect else {
            return;
        };
        let scale = ctx.pixels_per_point();
        self.placed_scale = scale;
        let size = self.bubble_size;
        let bw = size.x * scale;
        let bh = size.y * scale;
        let cx = (l + r) / 2.0;
        let cy = (t + b) / 2.0;
        let gap = ANCHOR_GAP * scale;
        let mut x = cx - bw / 2.0;
        let mut y = b + gap;
        if let Some(wa) = crate::ui::placement::work_area_at(cx as i32, cy as i32) {
            let (left, top) = (wa.left as f32, wa.top as f32);
            let (right, bottom) = (wa.right as f32, wa.bottom as f32);
            if y + bh > bottom {
                y = t - gap - bh;
            }
            x = x.clamp(left, (right - bw).max(left));
            y = y.clamp(top, (bottom - bh).max(top));
        }
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(x / scale, y / scale)));
    }

    fn begin_fade(&mut self, ctx: &egui::Context) {
        if self.fading.is_none() {
            self.fading = Some(Instant::now());
            ctx.request_repaint();
        }
    }

    fn finalize_hide(&mut self, ctx: &egui::Context) {
        self.visible = false;
        self.pending = None;
        self.pending_replace = None;
        self.related_page = 0;
        self.fading = None;
        self.shown_at = None;
        self.anchor_rect = None;
        ctx.send_viewport_cmd(ViewportCommand::IMEAllowed(true));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(1.0, 1.0)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(-10000.0, -10000.0)));
        ctx.request_repaint();
    }

    fn poll_tray(&mut self) -> Option<TrayAct> {
        let mut act = None;
        while let Ok(ev) = tray_icon::menu::MenuEvent::receiver().try_recv() {
            if let Some(t) = &self.tray {
                if ev.id() == &t.ids.quit {
                    act = Some(TrayAct::Quit);
                } else if ev.id() == &t.ids.disable {
                    act = Some(TrayAct::Toggle);
                } else if ev.id() == &t.ids.settings {
                    act = Some(TrayAct::Settings);
                }
            }
        }
        while let Ok(ev) = tray_icon::TrayIconEvent::receiver().try_recv() {
            if let tray_icon::TrayIconEvent::Click {
                button: tray_icon::MouseButton::Left,
                button_state: tray_icon::MouseButtonState::Up,
                ..
            } = ev
            {
                act = Some(TrayAct::Toggle);
            }
        }
        act
    }

    fn open_settings(&mut self, ctx: &egui::Context) {
        // 打开设置期间“暂停”全局热键（注销但不销毁 manager，避免主线程阻塞），关闭时重新注册。
        if let Some(h) = &mut self.hotkey {
            h.pause();
        }
        if let Ok(mut s) = self.settings_shared.lock() {
            s.cfg = self.cfg.clone();
            s.cfg.normalize_related();
            s.meta = self.translator.metadata().clone();
            s.save = false;
            s.cancel = false;
            s.close = false;
            s.capturing = None;
            s.tab = 0;
            s.styled = false;
            s.related_fetch_text = s.cfg.related_fetch_count.to_string();
            s.related_display_text = s.cfg.related_display_count.to_string();
            s.logo = None;
        }
        self.settings_titlebar_applied = false;
        self.settings_open = true;
        ctx.request_repaint();
    }

    fn show_settings(&mut self, ctx: &egui::Context) {
        let scale = ctx.pixels_per_point();
        let size = [460.0_f32, 340.0_f32];
        let pos = match crate::ui::placement::work_area_at(0, 0) {
            Some(wa) => {
                let cx = (wa.left + wa.right) as f32 / 2.0;
                let cy = (wa.top + wa.bottom) as f32 / 2.0;
                egui::Pos2::new((cx - size[0] * scale / 2.0) / scale, (cy - size[1] * scale / 2.0) / scale)
            }
            None => egui::Pos2::new(200.0, 150.0),
        };
        let id = egui::ViewportId::from_hash_of("mm_settings");
        let builder = egui::ViewportBuilder::default()
            .with_title("Kztranslate 首选项")
            .with_inner_size(size)
            .with_position(pos)
            .with_resizable(false)
            .with_decorations(true)
            .with_minimize_button(false)
            .with_maximize_button(false)
            .with_active(true);
        let shared = self.settings_shared.clone();
        ctx.show_viewport_deferred(id, builder, move |ctx, _class| {
            let Ok(mut guard) = shared.lock() else { return };
            // 解引用一次，让 cfg / styled 等不同字段可以同时可变借用。
            let st = &mut *guard;
            let meta = st.meta.clone();
            let mut capturing = st.capturing;
            let mut tab = st.tab;
            if st.logo.is_none() {
                let bytes = include_bytes!("../../assets/icons/tray_on.rgba");
                let image = egui::ColorImage::from_rgba_unmultiplied([32, 32], bytes);
                st.logo = Some(ctx.load_texture(
                    "kz_diamond_logo",
                    image,
                    egui::TextureOptions::LINEAR,
                ));
            }
            let o = crate::ui::settings::draw(
                ctx,
                &mut st.cfg,
                &meta,
                &mut capturing,
                &mut tab,
                &mut st.styled,
                &mut st.related_fetch_text,
                &mut st.related_display_text,
                st.logo.as_ref(),
            );
            st.capturing = capturing;
            st.tab = tab;
            let x_close = ctx.input(|i| i.viewport().close_requested());
            // 只记录“意图”，由主线程下一帧统一处理（避免异步回调与立即读取的竞态）。
            if o.save {
                st.save = true;
            }
            if o.cancel {
                st.cancel = true;
            }
            if x_close {
                st.close = true; // 标题栏关闭 = 取消（丢弃改动）
            }
            if st.save || st.cancel || st.close {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        });
        // 首选项固定浅色：标题栏也强制浅色（标题需与窗口标题一致）。
        // deferred 窗口创建是异步的：首帧可能还找不到 HWND，找到并设置成功后不再重复查找。
        if !self.settings_titlebar_applied {
            self.settings_titlebar_applied =
                crate::platform::set_titlebar_dark("Kztranslate 首选项", false);
        }
    }

    /// 在主线程处理首选项的关闭意图：保存则应用，取消/关闭则丢弃，并恢复热键。
    fn process_settings_result(&mut self) {
        let (save, cancel, close, working) = {
            let Ok(mut st) = self.settings_shared.lock() else { return };
            let r = (st.save, st.cancel, st.close, st.cfg.clone());
            st.save = false;
            st.cancel = false;
            st.close = false;
            r
        };
        if save || cancel || close {
            self.settings_open = false;
            if save {
                let mut next = working;
                // 托盘开关不在首选项里：保留运行中的值，避免被打开时的旧快照覆盖。
                next.hotkeys_disabled = self.cfg.hotkeys_disabled;
                next.normalize_related();
                self.cfg = next;
                self.cfg.save();
                crate::platform::set_autostart(self.cfg.autostart);
                // 主题可能被改过：保存后立即刷新缓存，下一次显示气泡即生效。
                self.dark = resolve_dark(&self.cfg);
            }
            // 设置期间热键是暂停的：保存/取消/关闭后都按当前配置恢复。
            self.apply_hotkeys();
        }
    }
}

impl eframe::App for App {
    /// 让窗口清屏为“全透明”，圆角外/淡出时不会露出黑色底。
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 选区跟踪钩子：低级鼠标/键盘钩子需要在有消息循环的线程安装（幂等）。
        crate::input::selection_tracker::install();

        // 启动时多次尝试注册热键（事件循环就绪/热键偶发占用），成功后不再重试。
        if self.hotkey.is_none() && !self.cfg.hotkeys_disabled && self.hotkey_retry < 6 {
            self.hotkey = Self::build_hotkeys(&self.cfg);
            self.hotkey_retry += 1;
            if self.hotkey.is_some() {
                self.hotkey_retry = 0;
            }
        }

        let actions = self.hotkey.as_ref().map(|h| h.poll()).unwrap_or_default();
        for act in actions {
            match act {
                HotkeyAction::Translate => self.handle_translate(ctx),
            }
        }

        if let Some(a) = self.poll_tray() {
            match a {
                TrayAct::Quit => {
                    self.cfg.save();
                    self.tray = None;
                    std::process::exit(0);
                }
                TrayAct::Toggle => {
                    self.cfg.hotkeys_disabled = !self.cfg.hotkeys_disabled;
                    self.rebuild_after_toggle();
                    ctx.request_repaint();
                }
                TrayAct::Settings => self.open_settings(ctx),
            }
        }

        if self.visible {
            let page_len = self.related_page_len().min(9);
            let candidate = (0..page_len).find(|&i| {
                let hk = self.cfg.candidate_hotkey(i);
                !hk.is_empty() && self.hotkey_pressed(ctx, hk)
            });
            if self.replace_key_pressed(ctx) {
                self.do_replace(ctx);
            } else if let Some(i) = candidate {
                self.do_replace_candidate(ctx, i);
            } else if let Some(dir) = self.page_nav(ctx) {
                self.turn_related_page(ctx, dir);
            } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                // 关闭气泡时把焦点交还目标窗口，避免下一次抓取发到本程序自身。
                capture::set_foreground(self.target_hwnd);
                self.begin_fade(ctx);
            } else if let Some(fs) = self.fading {
                if fs.elapsed() >= Duration::from_millis(FADE_MS as u64) {
                    self.finalize_hide(ctx);
                }
            } else if self
                .shown_at
                .map(|t| t.elapsed() > Duration::from_millis(FOCUS_GRACE_MS))
                .unwrap_or(false)
                && !ctx.input(|i| i.focused)
            {
                // 失焦自动关闭
                self.begin_fade(ctx);
            }
        }

        if self.visible {
            // 窗口跨显示器后 DPI 可能变化：用更新后的换算比例重新贴一次文本位置。
            if (ctx.pixels_per_point() - self.placed_scale).abs() > 0.01 {
                self.place_bubble(ctx);
            }
            let alpha = if let Some(fs) = self.fading {
                (1.0 - fs.elapsed().as_secs_f32() * 1000.0 / FADE_MS).clamp(0.0, 1.0)
            } else {
                1.0
            };
            if let Some(m) = self.pending.clone() {
                let display = self.display_model(&m);
                let desired =
                    crate::ui::bubble::draw(ctx, &display, self.dark, alpha, self.bubble_content_w);
                // 以 Frame 的真实尺寸收敛窗口：宽度由测量固定，高度按实际换行结果校正。
                let target = Vec2::new(desired.x.max(1.0), desired.y.clamp(90.0, 620.0));
                if (target.x - self.bubble_size.x).abs() > 0.5
                    || (target.y - self.bubble_size.y).abs() > 0.5
                {
                    self.bubble_size = target;
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(target));
                    self.place_bubble(ctx);
                }
            }
        }

        if self.settings_open {
            self.process_settings_result();
        }
        if self.settings_open {
            self.show_settings(ctx);
        }

        if self.fading.is_some() {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }
}