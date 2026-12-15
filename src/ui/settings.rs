//! 首选项窗口：常规 / 控制 / 关于。固定浅色；关于页文本可选中复制，其它页禁止。

use eframe::egui;

use crate::config::AppConfig;
use crate::engine::db::DictMeta;

const TEXT: egui::Color32 = egui::Color32::from_rgb(0x33, 0x33, 0x33);
const MUTED: egui::Color32 = egui::Color32::from_rgb(0x66, 0x66, 0x66);
const BORDER: egui::Color32 = egui::Color32::from_rgb(0xe5, 0xe5, 0xe5);
const HINT: egui::Color32 = egui::Color32::from_rgb(0x99, 0x99, 0x99);
const BLUE: egui::Color32 = egui::Color32::from_rgb(0x3b, 0x7c, 0xff);
const SEL_BG: egui::Color32 = egui::Color32::from_rgb(0xd6, 0xe4, 0xff); // 淡蓝白选区
const LIST_SEL: egui::Color32 = egui::Color32::from_rgb(0xcc, 0xe8, 0xff); // 下拉列表 hover/选中
const COMBO_HOVER: egui::Color32 = egui::Color32::from_rgb(0xe5, 0xf1, 0xfb); // 下拉显示块 hover
const ARROW: egui::Color32 = egui::Color32::from_rgb(0x99, 0x99, 0x99); // 下拉三角灰
const CHECK_EMPTY_BG: egui::Color32 = egui::Color32::from_rgb(0xf2, 0xf3, 0xf5);
const CHECK_EMPTY_BORDER: egui::Color32 = egui::Color32::from_rgb(0xc9, 0xce, 0xd6);
const WHITE: egui::Color32 = egui::Color32::WHITE;
const GITHUB_URL: &str = "https://github.com/lijia200706-web/Kztranslate";
const ISSUES_URL: &str = "https://github.com/lijia200706-web/Kztranslate/issues";
const ECDICT_URL: &str = "https://github.com/skywind3000/ECDICT";

#[derive(Default)]
pub struct Outcome {
    pub save: bool,
    pub cancel: bool,
}

fn setup_style(ctx: &egui::Context) {
    let mut v = egui::Visuals::light();
    v.panel_fill = WHITE;
    v.window_fill = WHITE;
    v.extreme_bg_color = WHITE;
    v.override_text_color = Some(TEXT);
    v.menu_corner_radius = egui::CornerRadius::ZERO; // 下拉列表直角（与显示块连在一起）
    v.widgets.noninteractive.bg_fill = WHITE;
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    v.widgets.inactive.bg_fill = WHITE;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, ARROW);
    v.widgets.hovered.bg_fill = COMBO_HOVER;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, BLUE);
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    v.widgets.active.bg_fill = COMBO_HOVER;
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, BLUE);
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    v.selection.bg_fill = SEL_BG;
    v.selection.stroke = egui::Stroke::new(0.0_f32, egui::Color32::TRANSPARENT);
    ctx.set_visuals(v);
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 12.0);
    ctx.set_style(style);
}

fn key_token(key: egui::Key) -> Option<&'static str> {
    Some(match key {
        egui::Key::A => "A", egui::Key::B => "B", egui::Key::C => "C", egui::Key::D => "D",
        egui::Key::E => "E", egui::Key::F => "F", egui::Key::G => "G", egui::Key::H => "H",
        egui::Key::I => "I", egui::Key::J => "J", egui::Key::K => "K", egui::Key::L => "L",
        egui::Key::M => "M", egui::Key::N => "N", egui::Key::O => "O", egui::Key::P => "P",
        egui::Key::Q => "Q", egui::Key::R => "R", egui::Key::S => "S", egui::Key::T => "T",
        egui::Key::U => "U", egui::Key::V => "V", egui::Key::W => "W", egui::Key::X => "X",
        egui::Key::Y => "Y", egui::Key::Z => "Z",
        egui::Key::Num0 => "0", egui::Key::Num1 => "1", egui::Key::Num2 => "2",
        egui::Key::Num3 => "3", egui::Key::Num4 => "4", egui::Key::Num5 => "5",
        egui::Key::Num6 => "6", egui::Key::Num7 => "7", egui::Key::Num8 => "8",
        egui::Key::Num9 => "9",
        egui::Key::Space => "space",
        egui::Key::Enter => "enter",
        egui::Key::Tab => "tab",
        _ => return None,
    })
}

fn fmt_hotkey(s: &str) -> String {
    s.split('+')
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" + ")
}

/// 热键录入按钮：捕获中显示灰字占位；常态显示当前快捷键。
fn hotkey_button(ui: &mut egui::Ui, value: &str, capturing: bool) -> egui::Response {
    let text = if capturing { "按下组合键…".to_string() } else { fmt_hotkey(value) };
    let color = if capturing { HINT } else { TEXT };
    ui.add(
        egui::Button::new(egui::RichText::new(text).size(13.0).color(color))
            .fill(WHITE)
            .stroke(egui::Stroke::new(1.0_f32, BORDER))
            .corner_radius(egui::CornerRadius::same(5))
            .min_size(egui::Vec2::new(160.0, 28.0)),
    )
}

fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn btn(ui: &mut egui::Ui, text: &str, fg: egui::Color32, fill: egui::Color32, stroke: egui::Color32) -> bool {
    ui.add(
        egui::Button::new(egui::RichText::new(text).size(13.0).color(fg))
            .fill(fill)
            .stroke(egui::Stroke::new(1.0_f32, stroke))
            .corner_radius(egui::CornerRadius::same(5))
            .min_size(egui::Vec2::new(72.0, 28.0)),
    )
    .clicked()
}

/// 字段行统一高度：标签/控件居中，灰色提示底部与标签底部对齐。
const ROW_H: f32 = 28.0;

fn field_row_impl(
    ui: &mut egui::Ui,
    label: &str,
    hint: Option<&str>,
    widget: impl FnOnce(&mut egui::Ui),
) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::Vec2::new(width, ROW_H),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.label(egui::RichText::new(label).size(13.5).color(TEXT));
            if let Some(h) = hint {
                ui.add_space(6.0);
                // 按真实行高计算：提示底边 = 标签底边（不靠固定空格猜）。
                let label_h = ui.fonts(|f| f.row_height(&egui::FontId::proportional(13.5)));
                let hint_h = ui.fonts(|f| f.row_height(&egui::FontId::proportional(11.5)));
                let top = ((ROW_H - label_h) / 2.0 + label_h - hint_h).max(0.0);
                ui.vertical(|ui| {
                    ui.add_space(top);
                    ui.label(egui::RichText::new(h).size(11.5).color(HINT));
                });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), widget);
        },
    );
}

fn field_row(ui: &mut egui::Ui, label: &str, widget: impl FnOnce(&mut egui::Ui)) {
    field_row_impl(ui, label, None, widget);
}

fn field_row_hint(
    ui: &mut egui::Ui,
    label: &str,
    hint: &str,
    widget: impl FnOnce(&mut egui::Ui),
) {
    field_row_impl(ui, label, Some(hint), widget);
}

fn hline(ui: &mut egui::Ui, color: egui::Color32) {
    let rect = ui.available_rect_before_wrap();
    ui.painter()
        .hline(rect.x_range(), rect.top(), egui::Stroke::new(1.0_f32, color));
}

fn checkbox(ui: &mut egui::Ui, value: &mut bool) {
    let (rect, resp) = ui.allocate_exact_size(egui::Vec2::splat(16.0), egui::Sense::click());
    let (fill, stroke) = if *value {
        (BLUE, egui::Stroke::new(1.0_f32, BLUE))
    } else {
        (CHECK_EMPTY_BG, egui::Stroke::new(1.0_f32, CHECK_EMPTY_BORDER))
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(3), fill);
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(3),
        stroke,
        egui::StrokeKind::Inside,
    );
    if *value {
        let c = rect.center();
        ui.painter().line_segment(
            [egui::pos2(rect.left() + 3.5, c.y), egui::pos2(rect.left() + 6.5, rect.bottom() - 4.0)],
            egui::Stroke::new(2.0_f32, WHITE),
        );
        ui.painter().line_segment(
            [egui::pos2(rect.left() + 6.5, rect.bottom() - 4.0), egui::pos2(rect.right() - 3.0, rect.top() + 4.5)],
            egui::Stroke::new(2.0_f32, WHITE),
        );
    }
    if resp.clicked() {
        *value = !*value;
    }
}

fn tabs(ui: &mut egui::Ui, tab: &mut usize) -> Option<egui::Rect> {
    let mut selected_rect = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        for (i, name) in ["常规", "控制", "关于"].iter().enumerate() {
            let selected = *tab == i;
            let resp = ui.add(
                egui::Button::new(
                    egui::RichText::new(*name)
                        .size(13.5)
                        .color(if selected { TEXT } else { MUTED }),
                )
                .frame(false)
                .min_size(egui::Vec2::new(44.0, 26.0)),
            );
            if selected {
                selected_rect = Some(resp.rect);
            }
            if resp.clicked() {
                *tab = i;
            }
        }
    });
    selected_rect
}

const THEMES: [(&str, &str); 3] = [("light", "浅色"), ("dark", "深色"), ("system", "跟随系统")];

fn theme_text(theme: &str) -> &'static str {
    match theme {
        "dark" => "深色",
        "system" => "跟随系统",
        _ => "浅色",
    }
}

/// 下拉 chevron（自绘：灰线条，不用默认实心三角）。
fn chevron_down(ui: &egui::Ui, center: egui::Pos2, color: egui::Color32) {
    let stroke = egui::Stroke::new(1.5_f32, color);
    ui.painter().line_segment(
        [egui::pos2(center.x - 4.5, center.y - 2.0), egui::pos2(center.x, center.y + 2.5)],
        stroke,
    );
    ui.painter().line_segment(
        [egui::pos2(center.x, center.y + 2.5), egui::pos2(center.x + 4.5, center.y - 2.0)],
        stroke,
    );
}

/// 自绘下拉显示块：常态白底 + #e5e5e5 边框 + 灰 chevron；
/// 悬停/展开时 #e5f1fb 底 + 蓝边框；列表直角、整项 #cce8ff。
fn theme_combo(ui: &mut egui::Ui, cfg: &mut AppConfig) {
    const W: f32 = 120.0;
    const H: f32 = 28.0;
    let open_id = ui.make_persistent_id("theme_dropdown_open");
    let mut open = ui.memory(|m| m.data.get_temp::<bool>(open_id)).unwrap_or(false);

    let (rect, resp) = ui.allocate_exact_size(egui::Vec2::new(W, H), egui::Sense::click());
    let hovered = resp.hovered() || open;
    let (fill, border) = if hovered { (COMBO_HOVER, BLUE) } else { (WHITE, BORDER) };
    ui.painter().rect_filled(rect, egui::CornerRadius::same(5), fill);
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(5),
        egui::Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 10.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        theme_text(&cfg.theme),
        egui::FontId::proportional(13.0),
        TEXT,
    );
    chevron_down(ui, egui::pos2(rect.right() - 14.0, rect.center().y), ARROW);
    if resp.clicked() {
        open = !open;
    }

    let mut popup_rect = None;
    if open {
        let area = egui::Area::new(ui.make_persistent_id("theme_dropdown_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(rect.left(), rect.bottom() - 1.0));
        let shown = area.show(ui.ctx(), |ui| {
            egui::Frame {
                fill: WHITE,
                stroke: egui::Stroke::new(1.0_f32, BORDER),
                inner_margin: egui::Margin::same(0),
                corner_radius: egui::CornerRadius::ZERO,
                ..Default::default()
            }
            .show(ui, |ui| {
                ui.set_width(W);
                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                for (key, label) in THEMES {
                    let (r, ir) =
                        ui.allocate_exact_size(egui::Vec2::new(W, 26.0), egui::Sense::click());
                    if ir.hovered() || cfg.theme == key {
                        ui.painter().rect_filled(r, egui::CornerRadius::ZERO, LIST_SEL);
                    }
                    ui.painter().text(
                        egui::pos2(r.left() + 10.0, r.center().y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        egui::FontId::proportional(13.0),
                        TEXT,
                    );
                    if ir.clicked() {
                        cfg.theme = key.to_string();
                        open = false;
                    }
                }
            });
        });
        popup_rect = Some(shown.response.rect);
    }

    let pointer = ui.input(|i| i.pointer.interact_pos());
    let any_click = ui.input(|i| i.pointer.any_click());
    let outside = match (pointer, popup_rect) {
        (Some(p), Some(pr)) => !rect.contains(p) && !pr.contains(p),
        (Some(p), None) => !rect.contains(p),
        _ => false,
    };
    if open && any_click && outside {
        open = false;
    }
    if open && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        open = false;
    }
    ui.memory_mut(|m| m.data.insert_temp(open_id, open));
}

/// 常规页数字输入：外观与“翻译样式”下拉框一致（120×28、白底、1px 边框、5px 圆角，
/// 悬停/聚焦时蓝边 + #e5f1fb），只接受正整数；`max` 用于显示个数的 9 上限。
fn number_input(
    ui: &mut egui::Ui,
    id_salt: &'static str,
    text: &mut String,
    value: &mut u32,
    max: Option<u32>,
) {
    const W: f32 = 120.0;
    const H: f32 = 28.0;
    let id = ui.make_persistent_id(id_salt);
    let (rect, resp) = ui.allocate_exact_size(egui::Vec2::new(W, H), egui::Sense::click());
    if resp.clicked() {
        ui.memory_mut(|m| m.request_focus(id));
    }
    let focused = ui.memory(|m| m.has_focus(id));
    let (fill, border) = if resp.hovered() || focused {
        (COMBO_HOVER, BLUE)
    } else {
        (WHITE, BORDER)
    };
    ui.painter().rect_filled(rect, egui::CornerRadius::same(5), fill);
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(5),
        egui::Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );
    let text_rect = rect.shrink2(egui::vec2(10.0, 3.0));
    let te = ui.put(
        text_rect,
        egui::TextEdit::singleline(text)
            .id(id)
            .frame(false)
            .margin(egui::Margin::same(0))
            .font(egui::FontId::proportional(13.0))
            .vertical_align(egui::Align::Center)
            .desired_width(text_rect.width()),
    );
    if te.changed() {
        let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            // 留空等待继续输入；失焦时补回有效值。
        } else if let Ok(n) = digits.parse::<u32>() {
            let n = max.map_or(n.max(1), |m| n.clamp(1, m));
            *value = n;
            let s = n.to_string();
            if *text != s {
                *text = s;
            }
        } else {
            *text = value.to_string();
        }
    }
    if te.lost_focus() && text.trim().is_empty() {
        let n = (*value).max(1);
        *value = n;
        *text = n.to_string();
    }
}

/// 首选项：`tab` = 0 常规 / 1 控制 / 2 关于。
/// `styled` 由调用方持有：样式只在该窗口首帧应用一次，不每帧重建 visuals/style。
pub fn draw(
    ctx: &egui::Context,
    cfg: &mut AppConfig,
    meta: &DictMeta,
    capturing: &mut Option<u8>,
    tab: &mut usize,
    styled: &mut bool,
    related_fetch_text: &mut String,
    related_display_text: &mut String,
    logo: Option<&egui::TextureHandle>,
) -> Outcome {
    let mut out = Outcome::default();
    if !*styled {
        setup_style(ctx);
        *styled = true;
    }

    if let Some(target) = *capturing {
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            if let egui::Event::Key { key, pressed: true, modifiers, .. } = ev {
                if key == egui::Key::Escape {
                    *capturing = None;
                    break;
                }
                if let Some(tok) = key_token(key) {
                    let mut parts: Vec<&str> = Vec::new();
                    if modifiers.ctrl {
                        parts.push("Ctrl");
                    }
                    if modifiers.alt {
                        parts.push("Alt");
                    }
                    if modifiers.shift {
                        parts.push("Shift");
                    }
                    parts.push(tok);
                    let comb = parts.join("+");
                    match target {
                        0 => cfg.hotkey_translate = comb,
                        1 => cfg.hotkey_replace = comb,
                        _ => {}
                    }
                    *capturing = None;
                    break;
                }
            }
        }
    }

    let frame = egui::Frame {
        fill: WHITE,
        inner_margin: egui::Margin { left: 16, right: 16, top: 16, bottom: 0 },
        ..Default::default()
    };
    egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let sel = tabs(ui, tab);
        let y = sel.map(|r| r.bottom()).unwrap_or(ui.cursor().top());
        let full = ui.max_rect();
        ui.painter().hline(full.x_range(), y, egui::Stroke::new(1.0_f32, BORDER));
        if let Some(r) = sel {
            ui.painter().hline(r.x_range(), y, egui::Stroke::new(2.0_f32, BLUE));
        }
        ui.spacing_mut().item_spacing.y = 12.0;
        ui.add_space(10.0);

        ui.style_mut().interaction.selectable_labels = *tab == 2;

        match *tab {
            0 => {
                field_row(ui, "翻译样式", |ui| theme_combo(ui, cfg));
                field_row(ui, "开机自启动", |ui| checkbox(ui, &mut cfg.autostart));
                field_row_hint(ui, "以管理员身份运行", "下次启动生效", |ui| {
                    checkbox(ui, &mut cfg.run_as_admin);
                });
                field_row(ui, "查找近义个数：", |ui| {
                    number_input(
                        ui,
                        "related_fetch",
                        related_fetch_text,
                        &mut cfg.related_fetch_count,
                        None,
                    );
                });
                field_row(ui, "显示近义个数：", |ui| {
                    number_input(
                        ui,
                        "related_display",
                        related_display_text,
                        &mut cfg.related_display_count,
                        Some(9),
                    );
                });
            }
            1 => {
                field_row(ui, "翻译：", |ui| {
                    if hotkey_button(ui, &cfg.hotkey_translate, *capturing == Some(0)).clicked() {
                        *capturing = Some(0);
                    }
                });
                // “翻译后可替换”紧贴“替换：”标签右侧（不是录音块右侧）。
                field_row_hint(ui, "替换：", "翻译后可替换", |ui| {
                    if hotkey_button(ui, &cfg.hotkey_replace, *capturing == Some(1)).clicked() {
                        *capturing = Some(1);
                    }
                });

                if capturing.is_some() {
                    ui.add_space(2.0);
                    // 提示右居中对齐到热键按钮（按钮宽 160，右对齐）。
                    let w = ui.available_width();
                    let hint_h = ui.fonts(|f| f.row_height(&egui::FontId::proportional(11.5)));
                    let (row, _) =
                        ui.allocate_exact_size(egui::Vec2::new(w, hint_h), egui::Sense::hover());
                    ui.painter().text(
                        egui::pos2(row.right() - 80.0, row.center().y),
                        egui::Align2::CENTER_CENTER,
                        "按 ESC 取消",
                        egui::FontId::proportional(11.5),
                        HINT,
                    );
                }
            }
            _ => {
                let arch = if cfg!(target_pointer_width = "64") {
                    "64 位"
                } else {
                    "32 位"
                };
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::hover());
                    if let Some(tex) = logo {
                        ui.painter().image(
                            tex.id(),
                            rect,
                            egui::Rect::from_min_max(
                                egui::pos2(0.0, 0.0),
                                egui::pos2(1.0, 1.0),
                            ),
                            egui::Color32::WHITE,
                        );
                    } else {
                        ui.painter()
                            .rect_filled(rect, egui::CornerRadius::same(10), BLUE);
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "Kz",
                            egui::FontId::proportional(18.0),
                            WHITE,
                        );
                    }
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("Kztranslate")
                                .size(18.0)
                                .strong()
                                .color(TEXT),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "版本 {} · Windows {}",
                                env!("CARGO_PKG_VERSION"),
                                arch
                            ))
                            .size(12.0)
                            .color(HINT),
                        );
                        ui.label(
                            egui::RichText::new("纯离线词汇级英汉/汉英翻译")
                                .size(12.0)
                                .color(MUTED),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        ui.vertical(|ui| {
                            ui.hyperlink_to(
                                egui::RichText::new("GitHub 仓库").size(12.5).color(BLUE),
                                GITHUB_URL,
                            );
                            ui.hyperlink_to(
                                egui::RichText::new("问题反馈").size(12.5).color(BLUE),
                                ISSUES_URL,
                            );
                        });
                    });
                });
                ui.add_space(12.0);
                hline(ui, BORDER);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("词典").size(12.0).strong().color(TEXT));
                    ui.label(
                        egui::RichText::new(format!(
                            "ECDICT · {} 词条 · {} 意思单元",
                            thousands(meta.entries),
                            thousands(meta.senses)
                        ))
                        .size(12.0)
                        .color(MUTED),
                    );
                });
                ui.add_space(4.0);
                ui.hyperlink_to(
                    egui::RichText::new("ECDICT 词典来源").size(12.0).color(BLUE),
                    ECDICT_URL,
                );
            }
        }

        let avail = ui.available_height();
        if avail > 46.0 {
            ui.add_space(avail - 46.0);
        }
        hline(ui, BORDER);
        ui.add_space(9.0);
        // 底部按钮：hover/active 与常态一致，不产生变化。
        ui.scope(|ui| {
            let mut v = ui.style().visuals.clone();
            v.widgets.hovered = v.widgets.inactive.clone();
            v.widgets.active = v.widgets.inactive.clone();
            ui.style_mut().visuals = v;
            ui.horizontal(|ui| {
                if btn(ui, "恢复默认", MUTED, WHITE, BORDER) {
                    cfg.reset_to_defaults();
                    *related_fetch_text = cfg.related_fetch_count.to_string();
                    *related_display_text = cfg.related_display_count.to_string();
                    *capturing = None;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if btn(ui, "保存", WHITE, BLUE, BLUE) {
                        out.save = true;
                    }
                    if btn(ui, "取消", MUTED, WHITE, BORDER) {
                        out.cancel = true;
                    }
                });
            });
        });
        ui.add_space(9.0);
    });
    out
}