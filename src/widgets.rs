//! Theme (Dark & Light modes), native Windows font setup (Segoe UI + Consolas + Symbol fallback),
//! and reusable diagnostic UI widgets.
use crate::icons::{self, Icon};
use crate::score::{Buy, Level};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Margin, Rounding, Sense, Shape, Stroke, TextStyle, Ui};
use std::sync::atomic::{AtomicBool, Ordering};

static IS_DARK: AtomicBool = AtomicBool::new(true);

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub card2: Color32,
    pub line: Color32,
    pub text: Color32,
    pub text_soft: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent2: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub bad: Color32,
    pub chart_bg: Color32,
}

pub const DARK: Palette = Palette {
    bg: Color32::from_rgb(10, 14, 22),
    sidebar: Color32::from_rgb(13, 18, 28),
    card: Color32::from_rgb(19, 26, 39),
    card2: Color32::from_rgb(28, 37, 54),
    line: Color32::from_rgb(38, 49, 70),
    text: Color32::from_rgb(230, 236, 244),
    text_soft: Color32::from_rgb(198, 208, 224),
    muted: Color32::from_rgb(138, 152, 175),
    accent: Color32::from_rgb(56, 189, 248),
    accent2: Color32::from_rgb(139, 118, 255),
    good: Color32::from_rgb(52, 211, 153),
    warn: Color32::from_rgb(251, 191, 36),
    bad: Color32::from_rgb(248, 113, 113),
    chart_bg: Color32::from_rgb(13, 18, 28),
};

pub const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(241, 245, 249),
    sidebar: Color32::from_rgb(255, 255, 255),
    card: Color32::from_rgb(255, 255, 255),
    card2: Color32::from_rgb(226, 232, 240),
    line: Color32::from_rgb(203, 213, 225),
    text: Color32::from_rgb(15, 23, 42),
    text_soft: Color32::from_rgb(51, 65, 85),
    muted: Color32::from_rgb(100, 116, 139),
    accent: Color32::from_rgb(2, 132, 199),
    accent2: Color32::from_rgb(109, 40, 217),
    good: Color32::from_rgb(5, 150, 105),
    warn: Color32::from_rgb(217, 119, 6),
    bad: Color32::from_rgb(220, 38, 38),
    chart_bg: Color32::from_rgb(248, 250, 252),
};

pub fn is_dark() -> bool {
    IS_DARK.load(Ordering::Relaxed)
}

pub fn pal() -> Palette {
    if is_dark() { DARK } else { LIGHT }
}

fn load_system_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts.font_data.insert("segoe_ui".into(), FontData::from_owned(bytes));
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
            fam.insert(0, "segoe_ui".into());
        }
    }
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\seguisym.ttf") {
        fonts.font_data.insert("segoe_sym".into(), FontData::from_owned(bytes));
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
            fam.push("segoe_sym".into());
        }
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
            fam.push("segoe_sym".into());
        }
    }
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts.font_data.insert("consolas".into(), FontData::from_owned(bytes));
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
            fam.insert(0, "consolas".into());
        }
    }
    ctx.set_fonts(fonts);
}

pub fn setup(ctx: &egui::Context) {
    load_system_fonts(ctx);
    apply_theme(ctx, true);
}

pub fn apply_theme(ctx: &egui::Context, dark: bool) {
    IS_DARK.store(dark, Ordering::Relaxed);
    let p = if dark { DARK } else { LIGHT };
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.extreme_bg_color = p.chart_bg;
    v.faint_bg_color = p.card;
    v.override_text_color = Some(p.text);
    v.window_rounding = Rounding::same(12.0);
    v.window_stroke = Stroke::new(1.0_f32, p.line);
    let r = Rounding::same(8.0);
    let hover_bg = if dark { Color32::from_rgb(39, 51, 74) } else { Color32::from_rgb(203, 213, 225) };
    let active_bg = if dark { Color32::from_rgb(48, 64, 92) } else { Color32::from_rgb(186, 200, 220) };
    v.widgets.noninteractive.bg_fill = p.card;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.line);
    v.widgets.noninteractive.rounding = r;
    v.widgets.inactive.bg_fill = p.card2;
    v.widgets.inactive.weak_bg_fill = p.card2;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.line);
    v.widgets.inactive.rounding = r;
    v.widgets.hovered.bg_fill = hover_bg;
    v.widgets.hovered.weak_bg_fill = hover_bg;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.hovered.rounding = r;
    v.widgets.active.bg_fill = active_bg;
    v.widgets.active.weak_bg_fill = active_bg;
    v.widgets.active.rounding = r;
    v.widgets.open.rounding = r;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 60);
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(10.0, 10.0);
        s.spacing.button_padding = vec2(13.0, 7.0);
        s.spacing.interact_size.y = 30.0;
        s.text_styles.insert(TextStyle::Body, FontId::proportional(14.5));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(14.0));
        s.text_styles.insert(TextStyle::Heading, FontId::proportional(24.0));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.5));
    });
}

pub fn score_color(s: f64) -> Color32 {
    let p = pal();
    if s >= 70.0 {
        p.good
    } else if s >= 50.0 {
        p.accent
    } else if s >= 35.0 {
        p.warn
    } else {
        p.bad
    }
}

pub fn health_color(s: f64) -> Color32 {
    let p = pal();
    if s >= 85.0 {
        p.good
    } else if s >= 65.0 {
        p.warn
    } else {
        p.bad
    }
}

pub fn level_color(l: Level) -> Color32 {
    let p = pal();
    match l {
        Level::Good => p.good,
        Level::Info => p.accent,
        Level::Warn => p.warn,
        Level::Bad => p.bad,
    }
}

pub fn level_icon(l: Level) -> Icon {
    match l {
        Level::Good => Icon::Check,
        Level::Info => Icon::Info,
        Level::Warn => Icon::Warn,
        Level::Bad => Icon::Error,
    }
}

pub fn buy_color(b: Buy) -> Color32 {
    let p = pal();
    match b {
        Buy::Great => p.good,
        Buy::Good => if is_dark() { Color32::from_rgb(110, 231, 183) } else { Color32::from_rgb(16, 185, 129) },
        Buy::Caution => p.warn,
        Buy::Avoid => p.bad,
        Buy::Unknown => p.muted,
    }
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal();
    let w = (ui.available_width() - 2.0).max(120.0);
    egui::Frame::none()
        .fill(p.card)
        .rounding(Rounding::same(14.0))
        .stroke(Stroke::new(1.0_f32, p.line))
        .inner_margin(Margin::same(16.0))
        .show(ui, |ui| {
            ui.set_width((w - 32.0).max(80.0));
            add(ui)
        })
        .inner
}

pub fn card_titled<R>(ui: &mut Ui, icon: Icon, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal();
    card(ui, |ui| {
        ui.horizontal(|ui| {
            icons::draw_inline(ui, icon, 18.0, p.accent);
            ui.label(egui::RichText::new(title).size(16.0).strong());
        });
        ui.add_space(3.0);
        add(ui)
    })
}

pub fn muted(ui: &mut Ui, t: &str) {
    ui.label(egui::RichText::new(t).color(pal().muted));
}

pub fn heading(ui: &mut Ui, t: &str, sub: &str) {
    ui.label(egui::RichText::new(t).size(26.0).strong());
    if !sub.is_empty() {
        ui.label(egui::RichText::new(sub).color(pal().muted));
    }
    ui.add_space(6.0);
}

pub fn pill(ui: &mut Ui, text: &str, color: Color32) {
    let bg_a = if is_dark() { 36 } else { 26 };
    let st_a = if is_dark() { 70 } else { 90 };
    egui::Frame::none()
        .fill(Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), bg_a))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), st_a)))
        .rounding(Rounding::same(99.0))
        .inner_margin(Margin::symmetric(10.0, 2.5))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).color(color).size(12.0).strong());
        });
}

pub fn kv_grid(ui: &mut Ui, id: &str, rows: &[(&str, String)]) {
    let m = pal().muted;
    egui::Grid::new(id).num_columns(2).spacing([18.0, 7.0]).show(ui, |ui| {
        for (k, v) in rows {
            ui.label(egui::RichText::new(*k).color(m));
            ui.add(egui::Label::new(v.as_str()).wrap());
            ui.end_row();
        }
    });
}

pub fn bar(ui: &mut Ui, frac: f64, color: Color32, height: f32) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(height / 2.0), pal().card2);
    let mut f = rect;
    f.set_width((rect.width() * frac.clamp(0.0, 1.0) as f32).max(height));
    if frac > 0.0 {
        ui.painter().rect_filled(f, Rounding::same(height / 2.0), color);
    }
}

fn arc(p: &egui::Painter, c: egui::Pos2, r: f32, a0: f32, sweep: f32, color: Color32, w: f32) {
    let n = ((sweep / 3.0).ceil() as usize).max(2);
    let pts: Vec<_> = (0..=n)
        .map(|i| {
            let a = (a0 + sweep * i as f32 / n as f32).to_radians();
            pos2(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    p.add(Shape::line(pts, Stroke::new(w, color)));
}

/// Circular score gauge, 0..100.
pub fn gauge(ui: &mut Ui, score: Option<f64>, title: &str, size: f32, color_fn: fn(f64) -> Color32) {
    let pal = pal();
    let (rect, _) = ui.allocate_exact_size(vec2(size, size + 22.0), Sense::hover());
    let c = pos2(rect.center().x, rect.top() + size / 2.0);
    let r = size / 2.0 - 8.0;
    let p = ui.painter();
    arc(p, c, r, 135.0, 270.0, pal.card2, (size * 0.08).clamp(6.0, 10.0));
    match score {
        Some(s) => {
            let col = color_fn(s);
            let w = (size * 0.08).clamp(6.0, 10.0);
            arc(p, c, r, 135.0, 270.0 * (s / 100.0).clamp(0.01, 1.0) as f32, col, w);
            p.text(c, Align2::CENTER_CENTER, format!("{:.0}", s), FontId::proportional(size * 0.30), pal.text);
        }
        None => {
            p.text(c, Align2::CENTER_CENTER, "—", FontId::proportional(size * 0.30), pal.muted);
        }
    }
    p.text(pos2(c.x, rect.bottom() - 7.0), Align2::CENTER_CENTER, title, FontId::proportional(13.0), pal.muted);
}

pub fn sparkline(ui: &mut Ui, data: &[f64], max: f64, color: Color32, height: f32) {
    let pal = pal();
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(8.0), pal.chart_bg);
    p.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, pal.line));
    if data.len() < 2 || max <= 0.0 {
        return;
    }
    let n = data.len();
    let pts: Vec<_> = data
        .iter()
        .enumerate()
        .map(|(i, v)| {
            pos2(
                rect.left() + 2.0 + (rect.width() - 4.0) * i as f32 / (n - 1) as f32,
                rect.bottom() - 4.0 - (rect.height() - 8.0) * (*v / max).clamp(0.0, 1.0) as f32,
            )
        })
        .collect();
    p.add(Shape::line(pts, Stroke::new(2.0_f32, color)));
}

pub fn big_button(ui: &mut Ui, text: &str, color: Color32) -> egui::Response {
    let fg = if color.r() as u32 * 299 + color.g() as u32 * 587 + color.b() as u32 * 114 > 145_000 {
        Color32::from_rgb(8, 14, 24)
    } else {
        Color32::WHITE
    };
    ui.add(
        egui::Button::new(egui::RichText::new(text).strong().size(14.5).color(fg))
            .fill(color)
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(10.0))
            .min_size(vec2(0.0, 38.0)),
    )
}

/// Custom sidebar navigation row with a crisp vector icon and active highlight bar.
pub fn nav_item(ui: &mut Ui, icon: Icon, label: &str, selected: bool) -> bool {
    let pal = pal();
    let size = vec2(ui.available_width(), 37.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    if selected {
        p.rect(
            rect,
            Rounding::same(10.0),
            Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), if is_dark() { 28 } else { 22 }),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 85)),
        );
        let bar_rect = egui::Rect::from_min_size(pos2(rect.left() + 2.0, rect.top() + 8.0), vec2(3.0, rect.height() - 16.0));
        p.rect_filled(bar_rect, Rounding::same(2.0), pal.accent);
    } else if hovered {
        let hv = if is_dark() { Color32::from_rgba_unmultiplied(255, 255, 255, 10) } else { Color32::from_rgba_unmultiplied(15, 23, 42, 12) };
        p.rect_filled(rect, Rounding::same(10.0), hv);
    }
    let col = if selected { pal.accent } else if hovered { pal.text } else { pal.muted };
    let icon_rect = egui::Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(17.0, 17.0));
    icons::paint(p, icon_rect, icon, col);
    p.text(
        pos2(rect.left() + 42.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        if selected || hovered { pal.text } else { pal.text_soft },
    );
    resp.clicked()
}
