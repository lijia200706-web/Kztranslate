//! 气泡渲染：词汇 + 音标(同一行，音标在右) + 按行释义 + 近义(纯文字，无背景块)。
//! 背景 #fff；无快捷键提示、无关闭按钮。窗口背景透明（圆角外/淡出时不发黑）。
//!
//! 尺寸：先按真实字体测量每一行的自然宽度，窗口宽度 = 内容宽度 + 边框/内边距；
//! 只有超过上限的内容才换行。渲染后把 Frame 的真实尺寸回传给调用方做最终校正。
//!
//! 淡化：对整个气泡层调用 `ui.set_opacity(alpha)`，让背景/文字/分割线/圆角**统一淡化**。

use eframe::egui;

use crate::engine::bubble_model::{BubbleModel, DefLine};

/// 内边距（Frame inner_margin）与边框宽度（stroke）。
const MARGIN: f32 = 12.0;
const STROKE: f32 = 1.0;
/// 窗口尺寸 = 内容尺寸 + 左右/上下各一份 (margin + stroke)。
const CHROME: f32 = 2.0 * (MARGIN + STROKE);

/// 窗口宽度的上下限；内容宽度相应减去 CHROME。
const MIN_WINDOW_W: f32 = 220.0;
const MAX_WINDOW_W: f32 = 540.0;
const MIN_CONTENT_W: f32 = MIN_WINDOW_W - CHROME;
const MAX_CONTENT_W: f32 = MAX_WINDOW_W - CHROME;

/// 词汇与音标之间的间距；近义标签与内容之间的间距。
const HEADER_SPACING: f32 = 6.0;
const RELATED_SPACING: f32 = 6.0;
/// 同一行里各个独立中文义项之间的间距。
const DEF_UNIT_SPACING: f32 = 6.0;

struct Palette {
    bg: egui::Color32,
    fg: egui::Color32,
    sub: egui::Color32,
    line: egui::Color32,
    pos: egui::Color32,
    label: egui::Color32,
}

fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: egui::Color32::from_rgb(0x1f, 0x1f, 0x1f),
            fg: egui::Color32::from_rgb(0xf2, 0xf2, 0xf2),
            sub: egui::Color32::from_rgb(0xc8, 0xc8, 0xc8),
            line: egui::Color32::from_rgb(0x3a, 0x3a, 0x3a),
            pos: egui::Color32::from_rgb(0x9c, 0xc8, 0xff),
            label: egui::Color32::from_rgb(0x8f, 0x8f, 0x8f),
        }
    } else {
        Palette {
            bg: egui::Color32::WHITE,
            fg: egui::Color32::from_rgb(0x33, 0x33, 0x33),
            sub: egui::Color32::from_rgb(0x55, 0x55, 0x55),
            line: egui::Color32::from_rgb(0xec, 0xec, 0xec),
            pos: egui::Color32::from_rgb(0x99, 0x99, 0x99),
            label: egui::Color32::from_rgb(0xa0, 0xa0, 0xa0),
        }
    }
}

fn hline(ui: &mut egui::Ui, color: egui::Color32) {
    let rect = ui.available_rect_before_wrap();
    ui.painter()
        .hline(rect.x_range(), rect.top(), egui::Stroke::new(1.0_f32, color));
    ui.add_space(6.0);
}

/// 用与渲染完全相同的字体做离屏排版，返回文本尺寸。
fn laid_out_size(ctx: &egui::Context, text: &str, font: egui::FontId) -> egui::Vec2 {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        text,
        0.0,
        egui::text::TextFormat {
            font_id: font,
            color: egui::Color32::WHITE,
            ..Default::default()
        },
    );
    ctx.fonts(|fonts| fonts.layout_job(job)).size()
}

fn text_w(ctx: &egui::Context, text: &str, size: f32) -> f32 {
    laid_out_size(ctx, text, egui::FontId::proportional(size)).x
}

fn row_h(ctx: &egui::Context, size: f32) -> f32 {
    ctx.fonts(|fonts| fonts.row_height(&egui::FontId::proportional(size)))
}

/// 一行释义的自然宽度：词性 + 每个独立义项（含义项间距）。
fn def_row_width(ctx: &egui::Context, l: &DefLine) -> f32 {
    let mut w = 0.0_f32;
    let mut has = false;
    if !l.pos.is_empty() {
        w += text_w(ctx, &l.pos, 12.5);
        has = true;
    }
    for u in l.units() {
        if has {
            w += DEF_UNIT_SPACING;
        }
        w += text_w(ctx, u, 14.0);
        has = true;
    }
    if has {
        w
    } else {
        text_w(ctx, &l.text, 14.0)
    }
}

/// 气泡的初始几何：`content_w` 是 Frame 内容区宽度，`window` 是窗口内尺寸。
pub struct BubbleLayout {
    pub content_w: f32,
    pub window: egui::Vec2,
}

/// 按实际字体测量内容，得到需要的最小窗口尺寸（宽高均含边框/内边距）。
///
/// 宽度：取所有行“不换行时的自然宽度”最大值；只有超过上限时才封顶并换行。
/// 高度：用字体行高逐行累加，渲染后调用方还会用 Frame 真实尺寸做一次收敛校正。
pub fn measure(ctx: &egui::Context, m: &BubbleModel) -> BubbleLayout {

    let spacing_y = ctx.style().spacing.item_spacing.y;

    let mut natural = 0.0_f32;

    // 标题行：词汇 + /音标/
    let mut header_h = row_h(ctx, 17.0);
    let mut header_w = text_w(ctx, &m.headline, 17.0);
    if let Some(ph) = &m.phonetic {
        if !ph.is_empty() {
            header_w += HEADER_SPACING + text_w(ctx, &format!("/{ph}/"), 13.0);
            header_h = header_h.max(row_h(ctx, 13.0));
        }
    }
    natural = natural.max(header_w);
    let mut height = header_h;

    // 分隔线区域：add_space(10) + 线 + add_space(6)，每个元素前都有一个行间距。
    height += 10.0 + 6.0 + 3.0 * spacing_y;

    let mut def_h = 0.0_f32;
    let mut def_rows = 0usize;
    for l in &m.def_lines {
        let w = def_row_width(ctx, l);
        natural = natural.max(w);
        def_h += row_h(ctx, 14.0).max(if l.pos.is_empty() { 0.0 } else { row_h(ctx, 12.5) });
        def_rows += 1;
    }
    if def_rows == 0 {
        natural = natural.max(text_w(ctx, "（无释义）", 13.0));
        def_h = row_h(ctx, 13.0);
        def_rows = 1;
    }
    height += def_h + def_rows as f32 * spacing_y;

    if !m.related.is_empty() {
        let label = if m.is_en { "近义" } else { "候选" };
        let joined = m.related.join(", ");
        natural = natural.max(text_w(ctx, label, 12.0) + RELATED_SPACING + text_w(ctx, &joined, 12.5));
        // add_space(12) + hline 内的 add_space(6) + add_space(4)，每段前各有一个行间距。
        height += 12.0 + 6.0 + 4.0 + 4.0 * spacing_y + row_h(ctx, 12.5);
    }

    let content_w = natural.ceil().clamp(MIN_CONTENT_W, MAX_CONTENT_W);
    BubbleLayout {
        content_w,
        window: egui::Vec2::new(content_w + CHROME, (height + CHROME).clamp(90.0, 620.0)),
    }
}

/// 绘制气泡，返回“内容 Frame 的真实尺寸”，供窗口自适应。
/// `content_w` 由 [`measure`] 给出，保证渲染换行宽度与测量一致。
pub fn draw(
    ctx: &egui::Context,
    m: &BubbleModel,
    dark: bool,
    alpha: f32,
    content_w: f32,
) -> egui::Vec2 {
    let p = palette(dark);

    let mut desired = egui::Vec2::new(0.0, 0.0);
    let outer = egui::Frame {
        fill: egui::Color32::TRANSPARENT,
        ..Default::default()
    };
    egui::CentralPanel::default().frame(outer).show(ctx, |ui| {
        // 整层透明度：气泡内所有内容（含分割线/圆角）一起淡化。
        ui.set_opacity(alpha.clamp(0.0, 1.0));

        let inner = egui::Frame {
            fill: p.bg,
            stroke: egui::Stroke::new(STROKE, p.line),
            inner_margin: egui::Margin::same(MARGIN as i8),
            corner_radius: egui::CornerRadius::same(8),
            ..Default::default()
        }
        .show(ui, |ui| {
            // 固定内容宽度：换行只发生在测量时已经封顶的行，避免窗口宽度与排版脱节。
            ui.set_width(content_w);
            ui.style_mut().interaction.selectable_labels = true;

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = HEADER_SPACING;
                ui.label(egui::RichText::new(&m.headline).strong().size(17.0).color(p.fg));
                if let Some(ph) = &m.phonetic {
                    if !ph.is_empty() {
                        ui.label(egui::RichText::new(format!("/{ph}/")).size(13.0).color(p.sub).italics());
                    }
                }
            });
            ui.add_space(10.0);
            hline(ui, p.line);

            if m.def_lines.is_empty() {
                ui.label(egui::RichText::new("（无释义）").size(13.0).color(p.sub));
            }
            for l in &m.def_lines {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = DEF_UNIT_SPACING;
                    if !l.pos.is_empty() {
                        ui.label(egui::RichText::new(&l.pos).size(12.5).color(p.pos).strong());
                    }
                    let units = l.units();
                    if units.is_empty() {
                        ui.label(egui::RichText::new(&l.text).size(14.0).color(p.sub));
                    } else {
                        for u in units {
                            ui.label(egui::RichText::new(u).size(14.0).color(p.sub));
                        }
                    }
                });
            }

            if !m.related.is_empty() {
                ui.add_space(12.0);
                hline(ui, p.line);
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = RELATED_SPACING;
                    let lab = if m.is_en { "近义" } else { "候选" };
                    ui.label(egui::RichText::new(lab).size(12.0).strong().color(p.label));
                    ui.label(
                        egui::RichText::new(m.related.join(", "))
                            .size(12.5)
                            .color(p.sub),
                    );
                });
            }
        });
        desired = inner.response.rect.size();
    });
    desired
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::bubble_model::DefLine;

    fn measure_in_pass(m: &BubbleModel) -> BubbleLayout {
        let ctx = egui::Context::default();
        ctx.begin_pass(egui::RawInput::default());
        let out = measure(&ctx, m);
        let _ = ctx.end_pass();
        out
    }

    #[test]
    fn width_tracks_content() {
        let short = BubbleModel {
            headline: "go".into(),
            def_lines: vec![DefLine { pos: "v.".into(), text: "去".into() }],
            ..Default::default()
        };
        let l = measure_in_pass(&short);
        assert!(
            (l.window.x - MIN_WINDOW_W).abs() < 0.5,
            "短内容应使用最小宽度，实际 {}",
            l.window.x
        );
        assert!(l.content_w + CHROME - l.window.x < 0.5);

        let long = BubbleModel {
            headline: "example".into(),
            def_lines: vec![DefLine {
                pos: "n.".into(),
                text: "a deliberately long definition line that cannot possibly fit \
                       inside the maximum bubble width in a single row"
                    .repeat(4),
            }],
            ..Default::default()
        };
        let l = measure_in_pass(&long);
        assert!(
            (l.window.x - MAX_WINDOW_W).abs() < 0.5,
            "超长内容应封顶到最大宽度，实际 {}",
            l.window.x
        );
    }

    #[test]
    fn draw_reports_measured_width_even_in_tiny_viewport() {
        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        // 模拟气泡窗口还是初始 1×1 时的那一帧：Frame 仍须按测量宽度完整排版。
        input.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1.0, 1.0),
        ));
        ctx.begin_pass(input);
        let m = BubbleModel {
            headline: "apple".into(),
            def_lines: vec![DefLine { pos: "n.".into(), text: "苹果".into() }],
            ..Default::default()
        };
        let layout = measure(&ctx, &m);
        let desired = draw(&ctx, &m, false, 1.0, layout.content_w);
        assert!(
            (desired.x - layout.window.x).abs() < 0.5,
            "Frame 实际宽度 {} 应等于测量窗口宽 {}",
            desired.x,
            layout.window.x
        );
        let _ = ctx.end_pass();
    }

    #[test]
    fn related_and_phonetic_are_measured() {
        let m = BubbleModel {
            headline: "translate".into(),
            phonetic: Some("trænsˈleɪt".into()),
            def_lines: vec![DefLine { pos: "v.".into(), text: "翻译；转化".into() }],
            related: vec!["interpret".into(), "render".into(), "convert".into()],
            is_en: true,
        };
        let l = measure_in_pass(&m);
        assert!(l.window.x >= MIN_WINDOW_W);
        assert!(l.window.x <= MAX_WINDOW_W);
        assert!(l.window.y >= 90.0 && l.window.y <= 620.0);
    }
}