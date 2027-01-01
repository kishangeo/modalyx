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
    /// The accent as text: lighter in the dark theme, where the fill of a button would be hard to read as letters.
    pub link: Color32,
    pub on_accent: Color32,
    /// Iron, the quantity Modalyx is about: the Fe deficit and its charts. Blue stays for what can be clicked.
    pub iron: Color32,
    pub teal: Color32,
    pub blue: Color32,
    pub slate: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub bad: Color32,
}

pub const fn rgb(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

/// Light and dark colours with one blue accent.
pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: rgb(0x1E1E1E),
            panel: rgb(0x2A2A2C),
            card: rgb(0x2C2C2E),
            field: rgb(0x1C1C1E),
            stroke: rgb(0x3A3A3C),
            text: rgb(0xF5F5F7),
            weak: rgb(0x98989D),
            accent: rgb(0x0A74E6),
            link: rgb(0x4DA3FF),
            on_accent: rgb(0xFFFFFF),
            iron: rgb(0xFF9F0A),
            teal: rgb(0x40C8E0),
            blue: rgb(0x7D7AFF),
            slate: rgb(0x8E8E93),
            good: rgb(0x30D158),
            warn: rgb(0xFF9F0A),
            bad: rgb(0xFF5F57),
        }
    } else {
        Palette {
            bg: rgb(0xFFFFFF),
            panel: rgb(0xF0F0F2),
            card: rgb(0xF5F5F7),
            field: rgb(0xFFFFFF),
            stroke: rgb(0xD8D8DC),
            text: rgb(0x1D1D1F),
            weak: rgb(0x6E6E73),
            accent: rgb(0x0066DB),
            link: rgb(0x0066DB),
            on_accent: rgb(0xFFFFFF),
            iron: rgb(0xB25F00),
            teal: rgb(0x0E7F92),
            blue: rgb(0x5856D6),
            slate: rgb(0x8E8E93),
            good: rgb(0x1E7D38),
            warn: rgb(0xC93400),
            bad: rgb(0xD70015),
        }
    }
}

pub fn pal(ui: &egui::Ui) -> Palette {
    palette(ui.visuals().dark_mode)
}

/// Draws a chart in secondary grey: egui_plot takes its grid and tick colour from the text colour,
/// so this turns black grid lines into light hairlines.
pub fn ink<R>(ui: &mut egui::Ui, f: impl FnOnce(&mut egui::Ui) -> egui_plot::PlotResponse<R>) -> egui_plot::PlotResponse<R> {
    let r = ui.scope(|ui| {
        ui.visuals_mut().override_text_color = Some(pal(ui).weak);
        f(ui)
    })
    .inner;
    pan_page(ui, &r.response);
    r
}

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Set at the start, from the system the window or the browser runs on.
static MAC: AtomicBool = AtomicBool::new(false);

/// Shortcuts as this system names them: Ctrl is the Command key on macOS.
pub fn keys(text: &str) -> String {
    named(text, MAC.load(Relaxed))
}

fn named(text: &str, mac: bool) -> String {
    if mac { text.replace("Ctrl", "Cmd") } else { text.into() }
}

/// A finger has been used: a swipe scrolls, and nothing is dragged.
pub fn touch(ui: &egui::Ui) -> bool {
    ui.input(|i| i.has_touch_screen())
}

/// A phone, or a window as narrow as one.
pub fn narrow(ui: &egui::Ui) -> bool {
    ui.ctx().screen_rect().width() < 720.0
}

/// A chart or a sideways table takes the swipe that starts on it: hand its up and down part to the page.
pub fn pan_page(ui: &egui::Ui, r: &egui::Response) {
    if touch(ui) && r.dragged() {
        pan(ui, egui::vec2(0.0, r.drag_delta().y));
    }
}

/// Kept for the end of the page: every scroll area drawn after this would take the movement for itself.
fn pan(ui: &egui::Ui, by: egui::Vec2) {
    ui.data_mut(|d| d.insert_temp(egui::Id::new("page pan"), by));
}

/// The scrolled body of a page, which also follows the swipes that its charts, tables and number boxes hand on.
pub fn page<R>(ui: &mut egui::Ui, area: egui::ScrollArea, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    area.auto_shrink(false).show(ui, |ui| {
        let r = add(ui);
        if let Some(by) = ui.data_mut(|d| d.remove_temp(egui::Id::new("page pan"))) {
            ui.scroll_with_delta_animation(by, egui::style::ScrollAnimation::none());
        }
        r
    })
    .inner
}

/// A table that may be wider than the page: it moves sideways on its own.
pub fn wide<R>(ui: &mut egui::Ui, salt: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let out = egui::ScrollArea::horizontal().id_salt(salt).show(ui, add);
    if let Some(r) = ui.ctx().read_response(out.id.with("area")) {
        pan_page(ui, &r);
    }
    out.inner
}

/// What the desktop program keeps from one start to the next, in one line: "light 1.2 1400 900 max".
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub dark: bool,
    /// Size of the whole interface (Ctrl++ and Ctrl+-).
    pub zoom: f32,
    /// Window size, and whether the window filled the screen.
    pub size: [f32; 2],
    pub max: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for Look {
    fn default() -> Self {
        Look { dark: true, zoom: 1.0, size: [1280.0, 760.0], max: false }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Look {
    /// Whatever cannot be read, or is no sensible size, takes its usual value.
    pub fn read(line: &str) -> Look {
        let (mut words, usual) = (line.split_whitespace(), Look::default());
        let dark = words.next() != Some("light");
        let mut number = |lo: f32, hi: f32, usual: f32| words.next().and_then(|v| v.parse().ok()).filter(|v| (lo..=hi).contains(v)).unwrap_or(usual);
        let zoom = number(0.5, 3.0, usual.zoom);
        let size = [number(980.0, 10000.0, usual.size[0]), number(680.0, 10000.0, usual.size[1])];
        Look { dark, zoom, size, max: words.next() == Some("max") }
    }

    pub fn text(&self) -> String {
        // Whole points: 979.9999 would be under the smallest size and read as nonsense.
        format!("{} {} {} {}{}\n", if self.dark { "dark" } else { "light" }, self.zoom, self.size[0].round(), self.size[1].round(), if self.max { " max" } else { "" })
    }
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// The system's own interface font where it can be read (Segoe UI with Semibold on Windows, drawn for
/// screens), else the bundled Liberation Sans (the figures' font) with its bold. egui's fonts stay behind for symbols.
pub fn fonts(ctx: &egui::Context) {
    MAC.store(ctx.os() == egui::os::OperatingSystem::Mac, Relaxed);
    let mut f = egui::FontDefinitions::default();
    let base = f.families[&FontFamily::Proportional].clone();
    f.families.insert(FontFamily::Name("bold".into()), base);
    let system = |n: &str| std::fs::read(format!("{}\\Fonts\\{n}", std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()))).ok();
    let pair = match (cfg!(windows).then(|| system("segoeui.ttf")).flatten(), cfg!(windows).then(|| system("seguisb.ttf")).flatten()) {
        // Segoe UI leaves more room above its capitals than below: raised, they sit in the middle of a button.
        (Some(r), Some(b)) => [r, b].map(|d| egui::FontData::from_owned(d).tweak(egui::FontTweak { y_offset_factor: -0.06, ..Default::default() })),
        _ => crate::svg::SANS.map(egui::FontData::from_static),
    };
    for ((name, family), data) in [("ui", FontFamily::Proportional), ("ui-bold", FontFamily::Name("bold".into()))].into_iter().zip(pair) {
        f.font_data.insert(name.into(), std::sync::Arc::new(data));
        f.families.entry(family).or_default().insert(0, name.into());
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
    // Alternating rows: visible both on the window and inside a grouped box.
    v.faint_bg_color = if dark { rgb(0x252527) } else { rgb(0xEBEBEF) };
    v.window_stroke = Stroke::new(1.0_f32, p.stroke);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = egui::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(if dark { 110 } else { 40 }) };
    v.popup_shadow = egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(if dark { 90 } else { 30 }) };
    v.hyperlink_color = p.link;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.bad;
    v.selection.bg_fill = p.accent.gamma_multiply(if dark { 0.45 } else { 0.22 });
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);
    // Push buttons: white with a hairline in light mode, a raised grey in dark mode; hover only shades.
    let button = if dark { rgb(0x3A3A3C) } else { rgb(0xFFFFFF) };
    let hover = if dark { rgb(0x48484A) } else { rgb(0xF2F2F7) };
    let press = if dark { rgb(0x545456) } else { rgb(0xE5E5EA) };
    // The hairline also outlines check boxes, so it must show on a striped row. In dark mode it takes the
    // button's own fill: buttons look borderless, text fields (darker fill) get a visible edge.
    let edge = |fill: Color32| if dark { fill } else { rgb(0xC4C4C9) };
    let w = &mut v.widgets;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.stroke);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    for (s, fill) in [(&mut w.inactive, button), (&mut w.hovered, hover), (&mut w.active, press), (&mut w.open, hover)] {
        s.weak_bg_fill = fill;
        s.bg_fill = fill;
        s.bg_stroke = Stroke::new(1.0_f32, edge(fill));
        s.fg_stroke = Stroke::new(1.0_f32, p.text);
        s.corner_radius = CornerRadius::same(6);
        s.expansion = 0.0;
    }
    w.noninteractive.corner_radius = CornerRadius::same(6);
    // Slider rails and check boxes take bg_fill (buttons take weak_bg_fill): grey, so a rail shows on white.
    if !dark {
        w.inactive.bg_fill = rgb(0xE3E3E8);
    }
    v.slider_trailing_fill = true;
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.window_margin = Margin::same(16);
        s.spacing.button_padding = egui::vec2(12.0, 5.0);
        s.spacing.interact_size.y = 28.0;
        s.visuals.indent_has_left_vline = false; // opened sections are indented only, with no rule beside them
        // Thin scroll bars over the content that widen under the pointer.
        // Grey rounded handle, 6 px when shown, 9 px under the pointer, no track until hovered.
        s.spacing.scroll = egui::style::ScrollStyle {
            bar_width: 9.0,
            floating_width: 6.0,
            bar_outer_margin: 3.0,
            active_handle_opacity: 0.35,
            interact_handle_opacity: 0.5,
            active_background_opacity: 0.0,
            interact_background_opacity: 0.1,
            ..egui::style::ScrollStyle::floating()
        };
        use egui::TextStyle::*;
        s.text_styles = [
            (Heading, bold(24.0)),
            (Body, FontId::proportional(14.0)),
            (Button, FontId::proportional(14.0)),
            (Small, FontId::proportional(12.0)),
            (Monospace, FontId::monospace(13.0)),
        ]
        .into();
    });
}

pub fn section(ui: &mut egui::Ui, title: &str) {
    let p = pal(ui);
    ui.label(RichText::new(title).font(bold(15.0)).color(p.text));
    ui.add_space(4.0);
}

/// Grouped box: a quiet fill and no border, its title above it.
pub fn card<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = pal(ui);
    ui.vertical(|ui| {
        if !title.is_empty() {
            ui.add_space(4.0);
            section(ui, title);
        }
        egui::Frame::new().fill(p.card).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(16)).show(ui, add).inner
    })
    .inner
}

/// The one filled button of a view: the next thing to do.
pub fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let p = pal(ui);
    ui.add(egui::Button::new(RichText::new(text).font(bold(14.0)).color(p.on_accent)).fill(p.accent).stroke(Stroke::NONE).corner_radius(CornerRadius::same(6)))
}

/// An accent ring around the focused field. Painted after the frame, on the
/// field's own layer and clipped to what is visible of it, so a field scrolled away gets none.
pub fn focus_ring(ctx: &egui::Context) {
    let Some(r) = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)) else { return };
    if !r.interact_rect.is_positive() {
        return;
    }
    let link = palette(ctx.style().visuals.dark_mode).link;
    ctx.layer_painter(r.layer_id).with_clip_rect(r.interact_rect.expand(4.0)).rect_stroke(
        r.rect.expand(1.5),
        CornerRadius::same(6),
        Stroke::new(2.0_f32, link.gamma_multiply(0.85)),
        egui::StrokeKind::Middle,
    );
}

/// A table cell for a number, right-aligned so the digits line up.
/// In a Grid the cell spans its column's width, so this aligns to the column's right edge.
pub fn num_cell(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(text)).inner
}

/// A column heading over numbers: right-aligned like the numbers below it.
pub fn head_num(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| head(ui, text)).inner
}

/// The box of a question, with the margin of the cards.
pub fn dialog(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::popup(&ctx.style()).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(16))
}

/// The buttons of a dialog, right-aligned. Add the default button first: it lands on the right.
pub fn actions(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    // One row high: with_layout would take all the height left, and a dialog window grows to the screen.
    let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), add);
}

/// A button that throws work away: red text.
pub fn danger(ui: &egui::Ui, text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).color(pal(ui).bad))
}

pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    // Sized before it is placed: a frame in a wrapping row does not move to the next line, its text breaks instead.
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(13.0), color);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + egui::vec2(20.0, 6.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(11), color.gamma_multiply(0.16));
    ui.painter().galley(rect.min + egui::vec2(10.0, 3.0), galley, color);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
    resp
}

/// A headline number with its label and a line of context.
pub fn kpi(ui: &mut egui::Ui, label: &str, value: &str, note: &str, color: Color32, note_height: f32) -> egui::Response {
    let p = pal(ui);
    egui::Frame::new().fill(p.card).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(14)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.vertical(|ui| {
            ui.label(RichText::new(label).size(13.0).color(p.weak));
            ui.label(RichText::new(value).font(bold(27.0)).color(color));
            let own = ui.label(RichText::new(note).size(12.0).color(p.weak)).rect.height();
            ui.add_space((note_height - own).max(0.0));
        });
    }).response
}

/// Height of the tallest of these tile notes, for tiles `width` wide: the tiles of a row then end together.
pub fn note_height<'a>(ui: &egui::Ui, notes: impl Iterator<Item = &'a String>, width: f32) -> f32 {
    notes.map(|n| ui.painter().layout(n.clone(), egui::FontId::proportional(12.0), Color32::WHITE, width - 28.0).size().y).fold(0.0, f32::max)
}

/// One row of a horizontal bar chart: label, bar (fraction 0..1), value.
pub fn bar(ui: &mut egui::Ui, label: &str, frac: f64, value: &str, color: Color32) {
    let p = pal(ui);
    ui.horizontal(|ui| {
        // Label and bar give way in a narrow window; the value (about 80 px) keeps its room.
        let room = ui.available_width();
        let name = (room * 0.3).clamp(70.0, 150.0);
        ui.allocate_ui_with_layout(egui::vec2(name, 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(name);
            ui.add(egui::Label::new(label).truncate()).on_hover_text(label);
        });
        let (rect, _) = ui.allocate_exact_size(egui::vec2((room - name - 100.0).clamp(40.0, 280.0), 12.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(6), if ui.visuals().dark_mode { rgb(0x3A3A3C) } else { rgb(0xE3E3E8) });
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
    // Sidebar: a neutral rounded highlight, accent-coloured glyphs, regular-weight labels.
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
    let painter = ui.painter();
    let dark = ui.visuals().dark_mode;
    if selected {
        painter.rect_filled(rect, CornerRadius::same(6), if dark { rgb(0x464649) } else { rgb(0xDCDCE0) });
    } else if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(6), if dark { rgb(0x3A3A3C) } else { rgb(0xE6E6EA) });
    }
    let c = rect.left_center() + egui::vec2(20.0, 0.0);
    painter.circle_filled(c, 10.0, if selected { p.accent } else { p.accent.gamma_multiply(0.15) });
    painter.text(c, egui::Align2::CENTER_CENTER, badge, bold(12.0), if selected { p.on_accent } else { p.link });
    painter.text(rect.left_center() + egui::vec2(38.0, 0.0), egui::Align2::LEFT_CENTER, label, FontId::proportional(14.0), p.text);
    painter.text(rect.right_center() - egui::vec2(10.0, 0.0), egui::Align2::RIGHT_CENTER, count, FontId::proportional(12.0), p.weak);
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    match flag {
        Some((col, why)) => {
            painter.circle_filled(c + egui::vec2(9.0, -9.0), 5.0, p.panel);
            painter.circle_filled(c + egui::vec2(9.0, -9.0), 3.8, col);
            let why = sci(ui, &why);
            resp.on_hover_text(why).clicked()
        }
        None => resp.clicked(),
    }
}

/// Plain sidebar action: accent-coloured text without a box, a rounded highlight under the pointer.
/// Takes the width it is given (add_sized for half rows); greys out inside add_enabled(false, ..).
pub fn side_action(text: &str) -> impl egui::Widget + '_ {
    move |ui: &mut egui::Ui| {
        let p = pal(ui);
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 28.0), egui::Sense::click());
        let on = ui.is_enabled();
        if on && resp.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::same(6), if ui.visuals().dark_mode { rgb(0x3A3A3C) } else { rgb(0xE3E3E8) });
        }
        ui.painter().text(rect.left_center() + egui::vec2(10.0, 0.0), egui::Align2::LEFT_CENTER, text, FontId::proportional(14.0), if on { p.link } else { p.text }); // a disabled ui already fades its painter
        if on { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
    }
}

/// Small inline action (table rows, under charts): accent text without a box.
pub fn link(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    let c = pal(ui).link;
    ui.add(egui::Button::new(RichText::new(text.into()).color(c)).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Starts a new line of a wrapping row when less than `width` is left: a drop-down does not wrap by itself,
/// and one that overflows widens the whole page.
pub fn fit(ui: &mut egui::Ui, width: f32) {
    if ui.available_size_before_wrap().x < width {
        ui.end_row();
    }
}

/// Drop-down menu marked with a small up and down chevron instead of egui's triangle.
pub fn combo(id: impl std::hash::Hash) -> egui::ComboBox {
    egui::ComboBox::from_id_salt(id).height(440.0).icon(|ui, rect, v, _open, _side| {
        let (c, w, h) = (rect.center(), 3.5, 3.0);
        let s = Stroke::new(1.5_f32, v.fg_stroke.color);
        for d in [-1.0_f32, 1.0] {
            let y = c.y + d * 1.5;
            ui.painter().add(egui::Shape::line(vec![egui::pos2(c.x - w, y), egui::pos2(c.x, y + d * h), egui::pos2(c.x + w, y)], s));
        }
    })
}

/// Bulleted line with a hanging indent (accent bullet).
pub fn bullet(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) {
    let c = pal(ui).link;
    ui.horizontal_top(|ui| {
        ui.label(RichText::new("  \u{2022}").color(c));
        ui.add(egui::Label::new(text).wrap());
    });
}

/// Check box: when ticked, an accent-filled box with a white tick (egui keeps it grey).
pub fn check(ui: &mut egui::Ui, on: &mut bool, text: &str) -> egui::Response {
    let resp = ui.checkbox(on, text);
    if *on {
        let (small, big) = ui.spacing().icon_rectangles(resp.rect);
        let big = big.expand(ui.style().interact(&resp).expansion);
        ui.painter().rect_filled(big, CornerRadius::same(4), pal(ui).accent);
        ui.painter().add(egui::Shape::line(
            vec![egui::pos2(small.left(), small.center().y), egui::pos2(small.center().x, small.bottom()), egui::pos2(small.right(), small.top())],
            Stroke::new(2.0_f32, Color32::WHITE),
        ));
    } else {
        let (_, big) = ui.spacing().icon_rectangles(resp.rect);
        let (fill, edge) = blank(ui);
        ui.painter().rect(big, CornerRadius::same(4), fill, edge, egui::StrokeKind::Inside);
    }
    resp
}

/// Fill and edge of an empty check box or radio button: white with a grey hairline.
fn blank(ui: &egui::Ui) -> (Color32, Stroke) {
    let dark = ui.visuals().dark_mode;
    (if dark { rgb(0x3A3A3C) } else { Color32::WHITE }, Stroke::new(1.0_f32, if dark { rgb(0x58585C) } else { rgb(0xC2C2C7) }))
}

/// Radio button: the chosen one is an accent disc with a white centre.
pub fn radio<T: PartialEq + Clone>(ui: &mut egui::Ui, current: &mut T, value: T, text: &str) -> egui::Response {
    let resp = ui.radio_value(current, value.clone(), text);
    if *current == value {
        let (small, big) = ui.spacing().icon_rectangles(resp.rect);
        let r = big.width() / 2.0 + ui.style().interact(&resp).expansion;
        ui.painter().circle_filled(big.center(), r, pal(ui).accent);
        ui.painter().circle_filled(big.center(), small.width() / 3.0, Color32::WHITE);
    } else {
        let (_, big) = ui.spacing().icon_rectangles(resp.rect);
        let (fill, edge) = blank(ui);
        ui.painter().circle(big.center(), big.width() / 2.0 - 0.5, fill, edge);
    }
    resp
}

/// Segmented control: a grey track, the chosen segment raised in white (grey in dark mode).
/// Items are (value, label, hover text); returns true when the choice changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, items: &[(T, &str, &str)]) -> bool {
    let p = pal(ui);
    let dark = ui.visuals().dark_mode;
    let font = FontId::proportional(13.0);
    let widths: Vec<f32> = items.iter().map(|(_, t, _)| ui.fonts(|f| f.layout_no_wrap(t.to_string(), font.clone(), p.text).size().x) + 20.0).collect();
    let (track, _) = ui.allocate_exact_size(egui::vec2(widths.iter().sum::<f32>() + 4.0, 26.0), egui::Sense::hover());
    ui.painter().rect_filled(track, CornerRadius::same(6), if dark { rgb(0x3A3A3C) } else { rgb(0xE3E3E8) });
    let mut x = track.left() + 2.0;
    let mut changed = false;
    for ((v, text, hover), w) in items.iter().zip(&widths) {
        let r = egui::Rect::from_min_size(egui::pos2(x, track.top() + 2.0), egui::vec2(*w, 22.0));
        x += w;
        let resp = ui.interact(r, ui.id().with(("seg", *text)), egui::Sense::click());
        let on = *value == *v;
        if on {
            ui.painter().add(egui::Shadow { offset: [0, 1], blur: 2, spread: 0, color: Color32::from_black_alpha(40) }.as_shape(r, CornerRadius::same(5)));
            ui.painter().rect_filled(r, CornerRadius::same(5), if dark { rgb(0x636366) } else { Color32::WHITE });
        } else if resp.hovered() {
            ui.painter().rect_filled(r, CornerRadius::same(5), if dark { rgb(0x48484A) } else { rgb(0xD8D8DC) });
        }
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *text, font.clone(), p.text);
        let resp = if hover.is_empty() { resp } else { resp.on_hover_text(sci(ui, &keys(hover))) };
        if resp.clicked() && !on {
            *value = *v;
            changed = true;
        }
    }
    changed
}

/// Slider: thin grey rail filled in accent up to a white knob, then the value box.
pub fn slider(ui: &mut egui::Ui, value: &mut f32, range: std::ops::RangeInclusive<f32>, log: bool, decimals: Option<usize>) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let accent = pal(ui).accent;
    let r = ui.scope(|ui| {
        let s = ui.style_mut();
        s.spacing.slider_rail_height = 4.0;
        s.visuals.selection.bg_fill = accent;
        s.visuals.widgets.inactive.bg_fill = if dark { rgb(0x48484A) } else { rgb(0xD8D8DC) };
        ui.add(egui::Slider::new(value, range.clone()).logarithmic(log).trailing_fill(true).show_value(false))
    }).inner;
    let (lo, hi) = (*range.start(), *range.end());
    let t = if log { (*value / lo).ln() / (hi / lo).ln() } else { (*value - lo) / (hi - lo) };
    let rad = r.rect.height() / 2.5;
    let c = egui::pos2(egui::lerp(r.rect.left() + rad..=r.rect.right() - rad, t.clamp(0.0, 1.0)), r.rect.center().y);
    let p = ui.painter();
    p.circle_filled(c + egui::vec2(0.0, 0.5), rad + 1.5, Color32::from_black_alpha(if dark { 90 } else { 45 }));
    p.circle(c, rad + 1.0, if dark { rgb(0xE5E5EA) } else { Color32::WHITE }, Stroke::new(0.5_f32, if dark { Color32::TRANSPARENT } else { rgb(0xC4C4C9) }));
    let mut d = drag(value, range).speed(if log { 0.01 } else { (hi - lo) / 200.0 });
    if let Some(n) = decimals {
        d = d.fixed_decimals(n);
    }
    r | num(ui, None, d)
}

/// A number box that takes a decimal comma. Text that is no number, or lies outside `range`, leaves the old value.
pub fn drag<T: egui::emath::Numeric>(value: &mut T, range: std::ops::RangeInclusive<T>) -> egui::DragValue<'_> {
    let (lo, hi) = (range.start().to_f64(), range.end().to_f64());
    egui::DragValue::new(value).range(range).custom_parser(move |s| mb_core::comp::number(s).filter(|v| (lo..=hi).contains(v)))
}

/// A number box drawn as a text field (field fill, hairline edge), not as a raised button: egui
/// paints a DragValue with the button colours, which in dark mode made it a grey key among dark fields.
pub fn num(ui: &mut egui::Ui, size: Option<egui::Vec2>, w: egui::DragValue<'_>) -> egui::Response {
    // Swapped in and back rather than drawn in a child scope: a scope in a Grid cell sat a pixel low.
    let dark = ui.visuals().dark_mode;
    let field = pal(ui).field;
    let edge = if dark { rgb(0x3A3A3C) } else { rgb(0xC4C4C9) };
    let saved = ui.visuals().widgets.clone();
    let ws = &mut ui.visuals_mut().widgets;
    for s in [&mut ws.inactive, &mut ws.hovered, &mut ws.active] {
        s.weak_bg_fill = field;
        s.bg_stroke = Stroke::new(1.0_f32, edge);
    }
    let r = match size {
        Some(sz) => ui.add_sized(sz, w),
        None => ui.add(w),
    };
    // Reached with Tab or a finger, the old value is selected, so typing replaces it. A click does this in egui itself.
    let select = |ui: &egui::Ui| {
        let mut st = egui::TextEdit::load_state(ui.ctx(), r.id).unwrap_or_default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(64))));
        st.store(ui.ctx(), r.id);
    };
    if r.gained_focus() {
        select(ui);
    }
    ui.visuals_mut().widgets = saved;
    // Under a finger the box must scroll the page like everything around it, not change its value: a layer on
    // top takes the touch, passes a swipe on to the scroll area and a tap on to the box.
    // ponytail: from the first touch on, a mouse in the same session scrolls too instead of dragging the value.
    if touch(ui) && !r.has_focus() {
        let over = ui.interact(r.rect, r.id.with("touch"), egui::Sense::CLICK | egui::Sense::DRAG); // Tab must not stop here
        if over.dragged() {
            pan(ui, over.drag_delta());
        } else if over.clicked() {
            r.request_focus();
            select(ui);
        }
    }
    r
}

/// The name of a table row, in bold. `row_names` after the table keeps it in sight when the table is scrolled sideways.
pub fn row_name(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    let text = text.into();
    let r = ui.label(text.clone());
    if r.rect.left() < ui.clip_rect().left() {
        let galley = text.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
        ui.data_mut(|d| d.get_temp_mut_or_default::<Vec<(egui::Rect, std::sync::Arc<egui::Galley>)>>(egui::Id::new("row names")).push((r.rect, galley)));
    }
    r
}

/// Draws the row names that have scrolled out on the left again, at the left edge. Called in the scrolled ui, after the table.
pub fn row_names(ui: &mut egui::Ui) {
    let names: Vec<(egui::Rect, std::sync::Arc<egui::Galley>)> = ui.data_mut(|d| d.remove_temp(egui::Id::new("row names"))).unwrap_or_default();
    let (p, left) = (pal(ui), ui.clip_rect().left());
    let width = names.iter().map(|n| n.1.size().x).fold(0.0, f32::max) + 12.0;
    for (rect, galley) in names {
        let at = egui::pos2(left + 4.0, rect.center().y - galley.size().y / 2.0);
        ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(left, rect.center().y - 15.0), egui::vec2(width, 30.0)), CornerRadius::ZERO, p.card);
        ui.painter().galley(at, galley, p.text);
    }
}

/// Menu row: a tick beside the chosen item, solid accent with white text under the pointer.
pub fn item(ui: &mut egui::Ui, selected: bool, text: impl Into<egui::WidgetText>) -> egui::Response {
    let galley = text.into().into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    ui.spacing_mut().item_spacing.y = 0.0; // rows touch, as in a menu
    let size = egui::vec2((galley.size().x + 30.0).max(ui.available_width()), galley.size().y + 7.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let p = pal(ui);
    let col = if resp.hovered() { Color32::WHITE } else { p.text };
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), p.accent);
    }
    if selected {
        let c = egui::pos2(rect.left() + 11.0, rect.center().y);
        ui.painter().line(vec![c + egui::vec2(-4.0, 0.0), c + egui::vec2(-1.0, 3.0), c + egui::vec2(4.0, -3.5)], Stroke::new(1.6_f32, col));
    }
    ui.painter().galley(egui::pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0), galley, col);
    resp
}

/// `ui.selectable_value` drawn as a menu row.
pub fn pick<T: PartialEq>(ui: &mut egui::Ui, current: &mut T, value: T, text: impl Into<egui::WidgetText>) -> egui::Response {
    let mut r = item(ui, *current == value, text);
    if r.clicked() && *current != value {
        *current = value;
        r.mark_changed();
    }
    r
}

/// Collapsing section with a disclosure chevron that turns from › to ⌄ as it opens.
pub fn fold(text: impl Into<egui::WidgetText>) -> egui::CollapsingHeader {
    egui::CollapsingHeader::new(text).icon(|ui, openness, resp| {
        let c = resp.rect.center();
        let rot = egui::emath::Rot2::from_angle(openness * std::f32::consts::FRAC_PI_2);
        let pts = [egui::vec2(-1.5, -4.0), egui::vec2(2.5, 0.0), egui::vec2(-1.5, 4.0)].map(|v| c + rot * v).to_vec();
        ui.painter().add(egui::Shape::line(pts, Stroke::new(1.6_f32, ui.style().interact(resp).fg_stroke.color)));
    })
}

/// Heading over the row names, which stays with them when the table is moved sideways.
pub fn head_name(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let c = pal(ui).weak;
    row_name(ui, RichText::new(text).font(bold(12.0)).color(c))
}

/// Column heading of a table: small, semibold and secondary.
pub fn head(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    let c = pal(ui).weak;
    ui.label(sci_job(&text.into(), 12.0, c, true))
}

/// How a piece of text sits on the line.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Script {
    Normal,
    Sub,
    Sup,
}

/// Elements that may start a formula. English-looking symbols (In, As, Be, No, I) are left out.
const ELEMENTS: [&str; 50] = [
    "H", "Li", "B", "C", "O", "F", "Na", "Mg", "Al", "Si", "P", "S", "Cl", "K", "Ca", "Sc", "Ti", "V", "Cr", "Mn", "Fe", "Co", "Ni", "Cu", "Zn",
    "Ga", "Rb", "Sr", "Y", "Zr", "Nb", "Mo", "Sn", "Cs", "Ba", "La", "Ce", "Pr", "Nd", "Sm", "Eu", "Gd", "Dy", "Er", "Yb", "Lu", "Hf", "Ta", "Pb", "Th",
];

/// A formula at the start of `w` (SiO2, Fe2O3, FeOT, Fe2+) as pieces, with the bytes it takes.
/// None for anything else, so words and names (Clinopyroxene, CSV, DEMO_0001) stay as they are.
fn formula(w: &str) -> Option<(Vec<(String, Script)>, usize)> {
    let mut parts: Vec<(&str, &str)> = Vec::new();
    let mut j = 0;
    loop {
        let rest = &w[j..];
        let two = rest.get(..2).filter(|e| e.as_bytes()[1].is_ascii_lowercase() && ELEMENTS.contains(e));
        let Some(e) = two.or_else(|| rest.get(..1).filter(|e| ELEMENTS.contains(e))) else { break };
        j += e.len();
        let n = w[j..].bytes().take_while(u8::is_ascii_digit).count();
        parts.push((e, &w[j..j + n]));
        j += n;
    }
    let after = &w[j..];
    let alnum = |s: &str| s.chars().next().is_some_and(char::is_alphanumeric);
    let normal = |t: &str| (t.to_string(), Script::Normal);
    // Total iron as FeO: FeO with a superscript T.
    if parts == [("Fe", ""), ("O", "")] && after.starts_with('T') && !alnum(&after[1..]) {
        return Some((vec![normal("FeO"), ("T".into(), Script::Sup)], j + 1));
    }
    if alnum(after) || after.starts_with('_') {
        return None;
    }
    // An ion: Fe2+, Fe3+.
    if let [(e, n)] = parts[..] {
        return (!n.is_empty() && after.starts_with('+')).then(|| (vec![normal(e), (format!("{n}+"), Script::Sup)], j + 1));
    }
    if parts.len() < 2 || parts.iter().all(|p| p.1.is_empty()) {
        return None;
    }
    let mut out = Vec::new();
    for (e, n) in parts {
        out.push(normal(e));
        if !n.is_empty() {
            out.push((n.to_string(), Script::Sub));
        }
    }
    Some((out, j))
}

/// Text as it is set in print: formulas with their subscripts (SiO2, Al2O3), FeOT with a superscript T,
/// Fe2+ and Fe3+ with superscript charges, K_D with a subscript D, and `_{..}` / `^{..}` for any other index.
pub fn pieces(s: &str) -> Vec<(String, Script)> {
    let mut out: Vec<(String, Script)> = Vec::new();
    let mut push = |t: &str, k: Script| match out.last_mut() {
        Some((last, lk)) if *lk == k => last.push_str(t),
        _ => out.push((t.to_string(), k)),
    };
    let mut i = 0;
    while i < s.len() {
        let rest = &s[i..];
        let start = s[..i].chars().next_back().is_none_or(|c| !c.is_alphanumeric() && c != '_');
        if let (Some(k), Some(end)) = (rest.get(..2).and_then(|m| [("_{", Script::Sub), ("^{", Script::Sup)].into_iter().find(|p| p.0 == m)), rest.find('}')) {
            push(&rest[2..end], k.1);
            i += end + 1;
            continue;
        }
        if start {
            if rest.starts_with("K_D") && !rest[3..].chars().next().is_some_and(char::is_alphanumeric) {
                push("K", Script::Normal);
                push("D", Script::Sub);
                i += 3;
                continue;
            }
            if let Some((ps, n)) = formula(rest) {
                for (t, k) in ps {
                    push(&t, k);
                }
                i += n;
                continue;
            }
        }
        let c = rest.chars().next().unwrap_or(' ');
        push(&rest[..c.len_utf8()], Script::Normal);
        i += c.len_utf8();
    }
    out
}

/// `pieces` laid out for egui: indices at 72 % size, lowered or raised.
/// Color32::PLACEHOLDER takes the colour of the widget it is shown in.
pub fn sci_job(s: &str, size: f32, color: Color32, strong: bool) -> egui::text::LayoutJob {
    let family = if strong { FontFamily::Name("bold".into()) } else { FontFamily::Proportional };
    let mut job = egui::text::LayoutJob::default();
    for (t, k) in pieces(s) {
        let small = FontId::new(size * 0.72, family.clone());
        let (font_id, valign, line_height) = match k {
            Script::Normal => (FontId::new(size, family.clone()), egui::Align::BOTTOM, None),
            // Bottom-aligned with a shortened line: the baseline drops about a third of the small size below the text's.
            Script::Sub => (small, egui::Align::BOTTOM, Some(size * 0.66)),
            Script::Sup => (small, egui::Align::TOP, None),
        };
        job.append(&t, 0.0, egui::TextFormat { font_id, color, valign, line_height, ..Default::default() });
    }
    job
}

/// Body text with formulas and indices set properly (see `pieces`).
pub fn sci(ui: &egui::Ui, s: &str) -> egui::text::LayoutJob {
    sci_job(s, egui::TextStyle::Body.resolve(ui.style()).size, Color32::PLACEHOLDER, false)
}

/// Bold body text with formulas set properly.
pub fn sci_strong(ui: &egui::Ui, s: &str) -> egui::text::LayoutJob {
    sci_job(s, egui::TextStyle::Body.resolve(ui.style()).size, ui.visuals().strong_text_color(), true)
}

/// Logo mark: a ring of phase proportions that does not close; the gap is the iron
/// that left the charge, marked by one ember dot. Same geometry as assets/logo.svg.
pub fn logo(painter: &egui::Painter, c: egui::Pos2, r: f32, dark: bool) {
    // The colours of assets/logo.svg, whatever the shades of the interface.
    let [teal, blue, iron] = if dark { [0x40C8E0, 0x5E5CE6, 0xFF9F0A] } else { [0x30B0C7, 0x5856D6, 0xE07800] }.map(rgb);
    let at = |deg: f32, rad: f32| c + rad * egui::vec2(deg.to_radians().sin(), -deg.to_radians().cos());
    for (a, b, col) in [(8.0, 150.0, teal), (166.0, 252.0, blue), (268.0, 312.0, rgb(0x8E8E93))] {
        let n = ((b - a) / 4.0) as usize + 1;
        let pts: Vec<egui::Pos2> = (0..=n).map(|k| at(a + (b - a) * k as f32 / n as f32, r)).collect();
        painter.add(egui::Shape::line(pts, Stroke::new(r * 0.36, col)));
    }
    painter.circle_filled(at(338.0, r), r * 0.2, iron);
}

#[cfg(test)]
mod tests {
    use super::{pieces, Script::*};

    fn show(s: &str) -> String {
        pieces(s).into_iter().map(|(t, k)| match k { Normal => t, Sub => format!("_{{{t}}}"), Sup => format!("^{{{t}}}") }).collect()
    }

    /// WCAG 2.1: text needs a contrast of 4.5 with what lies behind it, large numbers and marks 3.
    #[test]
    fn colours_can_be_read() {
        let light = |c: super::Color32| {
            let f = |v: u8| { let v = v as f64 / 255.0; if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
            0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
        };
        let contrast = |a, b| { let (a, b) = (light(a), light(b)); (f64::max(a, b) + 0.05) / (f64::min(a, b) + 0.05) };
        for dark in [true, false] {
            let p = super::palette(dark);
            for (k, back) in [p.bg, p.panel, p.card].into_iter().enumerate() {
                for (n, c) in [("text", p.text), ("weak", p.weak), ("link", p.link), ("good", p.good), ("warn", p.warn), ("bad", p.bad)] {
                    assert!(contrast(c, back) >= 4.45, "{n} on back {k}, dark {dark}: {:.2}", contrast(c, back));
                }
                for c in [p.iron, p.teal, p.blue].into_iter().chain(crate::spots::colour_cycle(dark)) {
                    assert!(contrast(c, back) >= 2.95, "{c:?} on back {k}, dark {dark}: {:.2}", contrast(c, back));
                }
            }
            assert!(contrast(p.on_accent, p.accent) >= 4.45);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_window_comes_back_as_it_was() {
        use super::Look;
        let l = Look { dark: false, zoom: 1.2, size: [979.99994, 900.0], max: true };
        let l = Look { size: [980.0, 900.0], ..Look::read(&l.text()) };
        assert_eq!((Look::read(&l.text()), l.dark, l.zoom, l.max), (l.clone(), false, 1.2, true));
        assert_eq!(Look::read(&Look::default().text()), Look::default());
        for bad in ["", "dark NaN 5 -3 maybe", "dark 90 0 0"] {
            assert_eq!(Look::read(bad), Look::default(), "{bad}");
        }
    }

    #[test]
    fn the_keyboard_enlarges_the_interface() {
        let ctx = eframe::egui::Context::default();
        let modifiers = eframe::egui::Modifiers::COMMAND | eframe::egui::Modifiers::CTRL;
        let key = eframe::egui::Event::Key { key: eframe::egui::Key::Plus, physical_key: None, pressed: true, repeat: false, modifiers };
        let _ = ctx.run(eframe::egui::RawInput { events: vec![key], modifiers, ..Default::default() }, |_| ());
        let _ = ctx.run(Default::default(), |_| ());
        assert!(ctx.zoom_factor() > 1.0);
    }

    #[test]
    fn shortcuts_carry_the_name_of_the_key() {
        assert_eq!(super::named("Ctrl+Y or Ctrl+Shift+Z", true), "Cmd+Y or Cmd+Shift+Z");
        assert_eq!(super::named("Ctrl+S", false), "Ctrl+S");
    }

    #[test]
    fn formulas_ions_and_indices() {
        assert_eq!(show("SiO2, Al2O3 and FeOT/MgO; P2O5 H2O CO2"), "SiO_{2}, Al_{2}O_{3} and FeO^{T}/MgO; P_{2}O_{5} H_{2}O CO_{2}");
        assert_eq!(show("K_D(Fe2+-Mg), melt Fe3+/total Fe"), "K_{D}(Fe^{2+}-Mg), melt Fe^{3+}/total Fe");
        assert_eq!(show("B_{i} = y_{j} C_{ij}, a^{2}"), "B_{i} = y_{j} C_{ij}, a^{2}");
        // Names, words and file labels stay as written.
        for plain in ["Dry_MB", "Selected_norm", "Clinopyroxene", "CSV", "DEMO_0001_QNT/25", "COMPO", "BSE", "CaO", "6 O, 4 cations", "S1", "image001", "MgO z -5.2"] {
            assert_eq!(show(plain), plain);
        }
    }
}
