//! Look and feel: palette, fonts, cards, tiles, navigation rows and the logo mark.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Margin, RichText, Stroke};

/// Shown in the sidebar and the window title: change here to rename the application.
pub const APP_NAME: &str = "Modalyx";
pub const TAGLINE: &str = "EPMA to phase modes";

pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub field: Color32,
    pub stroke: Color32,
    pub text: Color32,
    pub weak: Color32,
    /// Ember: the iron that left the charge. Primary actions and the headline number.
    pub accent: Color32,
    pub on_accent: Color32,
    pub teal: Color32,
    pub blue: Color32,
    pub slate: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub bad: Color32,
}

const fn rgb(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: rgb(0x0E1116),
            panel: rgb(0x131820),
            card: rgb(0x19202A),
            field: rgb(0x0F141B),
            stroke: rgb(0x29323F),
            text: rgb(0xE7EBF1),
            weak: rgb(0x8C98A9),
            accent: rgb(0xFF8A3D),
            on_accent: rgb(0x1A0E05),
            teal: rgb(0x35D0BA),
            blue: rgb(0x5B9DFF),
            slate: rgb(0x93A1B5),
            good: rgb(0x4ADE80),
            warn: rgb(0xFACC15),
            bad: rgb(0xFB7185),
        }
    } else {
        Palette {
            bg: rgb(0xF4F5F8),
            panel: rgb(0xFFFFFF),
            card: rgb(0xFFFFFF),
            field: rgb(0xF4F5F8),
            stroke: rgb(0xDDE1E8),
            text: rgb(0x18202B),
            weak: rgb(0x64707F),
            accent: rgb(0xD95F14),
            on_accent: rgb(0xFFFFFF),
            teal: rgb(0x0E9F8E),
            blue: rgb(0x2563EB),
            slate: rgb(0x64748B),
            good: rgb(0x15803D),
            warn: rgb(0xA16207),
            bad: rgb(0xBE123C),
        }
    }
}

pub fn pal(ui: &egui::Ui) -> Palette {
    palette(ui.visuals().dark_mode)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// Segoe UI when the system has it (Windows); egui's bundled font otherwise and in the browser.
pub fn fonts(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    let base = f.families[&FontFamily::Proportional].clone();
    f.families.insert(FontFamily::Name("bold".into()), base);
    for (name, file, family) in [("ui", "segoeui.ttf", FontFamily::Proportional), ("ui-bold", "seguisb.ttf", FontFamily::Name("bold".into()))] {
        if let Ok(bytes) = std::fs::read(format!("C:/Windows/Fonts/{file}")) {
            f.font_data.insert(name.into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
            f.families.entry(family).or_default().insert(0, name.into());
        }
    }
    ctx.set_fonts(f);
}

pub fn apply(ctx: &egui::Context, dark: bool) {
    let p = palette(dark);
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.extreme_bg_color = p.field;
    v.faint_bg_color = if dark { rgb(0x1E2632) } else { rgb(0xF6F7FA) };
    v.window_stroke = Stroke::new(1.0_f32, p.stroke);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.bad;
    v.selection.bg_fill = p.accent.gamma_multiply(if dark { 0.35 } else { 0.25 });
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);
    let button = if dark { rgb(0x232C39) } else { rgb(0xECEFF4) };
    let hover = if dark { rgb(0x2D3848) } else { rgb(0xE1E6EE) };
    let w = &mut v.widgets;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.stroke);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    for (s, fill, edge) in [(&mut w.inactive, button, p.stroke), (&mut w.hovered, hover, p.accent), (&mut w.active, hover, p.accent), (&mut w.open, hover, p.stroke)] {
        s.weak_bg_fill = fill;
        s.bg_fill = fill;
        s.bg_stroke = Stroke::new(1.0_f32, edge);
        s.fg_stroke = Stroke::new(1.0_f32, p.text);
        s.corner_radius = CornerRadius::same(7);
        s.expansion = 0.0;
    }
    w.noninteractive.corner_radius = CornerRadius::same(7);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(9.0, 7.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 28.0;
        s.spacing.scroll.bar_width = 9.0;
        use egui::TextStyle::*;
        s.text_styles = [
            (Heading, bold(20.0)),
            (Body, FontId::proportional(14.5)),
            (Button, FontId::proportional(14.5)),
            (Small, FontId::proportional(12.0)),
            (Monospace, FontId::monospace(13.0)),
        ]
        .into();
    });
}

pub fn section(ui: &mut egui::Ui, title: &str) {
    let p = pal(ui);
    ui.label(RichText::new(title).font(bold(16.0)).color(p.text));
    ui.add_space(2.0);
}

pub fn card<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.stroke))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            if !title.is_empty() {
                section(ui, title);
            }
            add(ui)
        })
        .inner
}

/// The one filled button of a view: the next thing to do.
pub fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let p = pal(ui);
    ui.add(egui::Button::new(RichText::new(text).font(bold(14.5)).color(p.on_accent)).fill(p.accent).corner_radius(CornerRadius::same(7)))
}

pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new().fill(color.gamma_multiply(0.16)).corner_radius(CornerRadius::same(11)).inner_margin(Margin::symmetric(10, 3)).show(ui, |ui| {
        ui.label(RichText::new(text).size(12.5).color(color));
    });
}

/// A headline number with its label and a line of context.
pub fn kpi(ui: &mut egui::Ui, label: &str, value: &str, note: &str, color: Color32) {
    let p = pal(ui);
    egui::Frame::new().fill(p.card).stroke(Stroke::new(1.0_f32, p.stroke)).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(14)).show(ui, |ui| {
        ui.set_min_width(168.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(label).size(12.5).color(p.weak));
            ui.label(RichText::new(value).font(bold(27.0)).color(color));
            ui.label(RichText::new(note).size(12.0).color(p.weak));
        });
    });
}

/// One row of a horizontal bar chart: label, bar (fraction 0..1), value.
pub fn bar(ui: &mut egui::Ui, label: &str, frac: f64, value: &str, color: Color32) {
    let p = pal(ui);
    ui.horizontal(|ui| {
        ui.add_sized([150.0, 18.0], egui::Label::new(label).truncate());
        let (rect, _) = ui.allocate_exact_size(egui::vec2(280.0, 12.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(6), p.field);
        let mut fill = rect;
        fill.set_width(rect.width() * frac.clamp(0.0, 1.0) as f32);
        ui.painter().rect_filled(fill, CornerRadius::same(6), color);
        ui.label(RichText::new(value).color(p.text));
    });
}

/// Sidebar row: step badge, label and a quiet count. Returns true when clicked.
/// `flag` puts a dot on the badge (something on that page needs a look) and gives the reason on hover.
pub fn nav(ui: &mut egui::Ui, selected: bool, badge: &str, label: &str, count: &str, flag: Option<(egui::Color32, String)>) -> bool {
    let p = pal(ui);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), egui::Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, CornerRadius::same(9), p.accent.gamma_multiply(0.16));
        painter.rect_filled(egui::Rect::from_min_size(rect.min + egui::vec2(0.0, 9.0), egui::vec2(3.0, 20.0)), CornerRadius::same(2), p.accent);
    } else if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(9), p.stroke.gamma_multiply(0.5));
    }
    let c = rect.left_center() + egui::vec2(24.0, 0.0);
    painter.circle_filled(c, 11.0, if selected { p.accent } else { p.stroke });
    painter.text(c, egui::Align2::CENTER_CENTER, badge, bold(12.0), if selected { p.on_accent } else { p.text });
    painter.text(rect.left_center() + egui::vec2(46.0, 0.0), egui::Align2::LEFT_CENTER, label, if selected { bold(14.5) } else { FontId::proportional(14.5) }, p.text);
    painter.text(rect.right_center() - egui::vec2(10.0, 0.0), egui::Align2::RIGHT_CENTER, count, FontId::proportional(12.0), p.weak);
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    match flag {
        Some((col, why)) => {
            painter.circle_filled(c + egui::vec2(9.0, -9.0), 5.0, p.panel);
            painter.circle_filled(c + egui::vec2(9.0, -9.0), 3.8, col);
            resp.on_hover_text(why).clicked()
        }
        None => resp.clicked(),
    }
}

/// Logo mark: a ring of phase proportions that does not close; the gap is the iron
/// that left the charge, marked by one ember dot. Same geometry as assets/logo.svg.
pub fn logo(painter: &egui::Painter, c: egui::Pos2, r: f32, dark: bool) {
    let p = palette(dark);
    let at = |deg: f32, rad: f32| c + rad * egui::vec2(deg.to_radians().sin(), -deg.to_radians().cos());
    for (a, b, col) in [(8.0, 150.0, p.teal), (166.0, 252.0, p.blue), (268.0, 312.0, p.slate)] {
        let n = ((b - a) / 4.0) as usize + 1;
        let pts: Vec<egui::Pos2> = (0..=n).map(|k| at(a + (b - a) * k as f32 / n as f32, r)).collect();
        painter.add(egui::Shape::line(pts, Stroke::new(r * 0.36, col)));
    }
    painter.circle_filled(at(338.0, r), r * 0.2, p.accent);
}
