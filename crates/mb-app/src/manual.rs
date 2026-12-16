//! In-app user manual: shows docs/manual.md, the file GitHub also displays, with its screenshots.
//!
//! Only the Markdown the manual uses is understood: "## " sections, "### " headings, paragraphs
//! (one per line), "- " bullets, "> " notes, tables and "![caption](img/file.png)" pictures.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::{theme, App};
use eframe::egui::{self, RichText};

const TEXT: &str = include_str!("../../../docs/manual.md");

#[cfg(not(target_arch = "wasm32"))]
macro_rules! shots {
    ($($n:literal),* $(,)?) => { &[$(($n, include_bytes!(concat!("../../../docs/img/", $n)) as &[u8])),*] };
}
// The web version fetches the pictures from the website (site/img) when a section shows them: 2 MB less to load at the start.
#[cfg(target_arch = "wasm32")]
macro_rules! shots {
    ($($n:literal),* $(,)?) => { &[$(($n, &[] as &[u8])),*] };
}
const SHOTS: &[(&str, &[u8])] = shots![
    "01-start.png",
    "02-analyses-imported.png",
    "03-analyses-assigned.png",
    "04-images.png",
    "05-phases.png",
    "06-charge.png",
    "07-results.png",
    "08-comparison.png",
    "09-restoration-monte-carlo.png",
    "10-cipw.png",
    "11-sandwich-charge.png",
    "12-sandwich-result.png",
    "13-analyses-chart.png",
    "14-analyses-outliers.png",
    "15-image-levels.png",
    "16-fit-settings.png",
    "17-residuals.png",
    "18-heterogeneity.png",
    "19-monte-carlo-charts.png",
    "20-unsaved-changes.png",
    "21-run-series.png",
    "22-image-ruler.png",
    "23-minor-oxide-row.png",
    "24-import-preview.png",
    "25-secondary-standards.png",
    "26-classification-diagrams.png",
];

/// (title, lines) of each "## " section; the text before the first one is the introduction.
pub(crate) fn sections() -> Vec<(&'static str, Vec<&'static str>)> {
    let mut out = vec![("Introduction", vec![])];
    for line in TEXT.lines().filter(|l| !l.starts_with("# ")) {
        match line.strip_prefix("## ") {
            Some(t) => out.push((t, vec![])),
            None => out.last_mut().unwrap().1.push(line),
        }
    }
    out
}

/// Lines of a section (its title included) that contain the lower-case words `q`; 0 for an empty search.
fn hits(q: &str, title: &str, lines: &[&str]) -> usize {
    if q.is_empty() {
        return 0;
    }
    std::iter::once(&title).chain(lines).filter(|l| l.to_lowercase().contains(q)).count()
}

/// The section with the most marked lines, the first of equals.
fn most(hits: &[usize]) -> Option<usize> {
    (0..hits.len()).filter(|&k| hits[k] > 0).max_by_key(|&k| (hits[k], std::cmp::Reverse(k)))
}

fn cells(row: &str) -> Vec<String> {
    row.trim().trim_matches('|').replace("\\|", "\u{1}").split('|').map(|c| c.trim().replace('\u{1}', "|")).collect()
}

/// Text of the manual with formulas set properly (SiO2, K_D, Fe3+), and a faint accent background
/// when it contains the search words `q`.
fn mark(ui: &egui::Ui, q: &str, t: &str) -> egui::text::LayoutJob {
    let mut job = theme::sci(ui, &t.replace("+/-", "\u{b1}"));
    if !q.is_empty() && t.to_lowercase().contains(q) {
        for s in &mut job.sections {
            s.format.background = theme::pal(ui).accent.gamma_multiply(0.3);
        }
    }
    job
}

/// `jump`: scroll to the first row that contains the words searched for; true when there was one.
fn table(ui: &mut egui::Ui, id: usize, rows: &[&str], q: &str, mut jump: bool) -> bool {
    let asked = jump;
    let cols = cells(rows[0]).len().max(1);
    let width = ((ui.available_width() - 40.0) / cols as f32).max(120.0);
    theme::card(ui, "", |ui| {
        egui::Grid::new(("manual table", id)).striped(true).max_col_width(width).spacing([18.0, 8.0]).show(ui, |ui| {
            for (k, row) in rows.iter().filter(|r| !r.contains("---")).enumerate() {
                for c in cells(row) {
                    let cell = ui.add(egui::Label::new(if k == 0 { theme::sci_job(&c, 15.0, ui.visuals().strong_text_color(), true) } else { mark(ui, q, &c) }).wrap());
                    if jump && !q.is_empty() && c.to_lowercase().contains(q) {
                        cell.scroll_to_me(Some(egui::Align::Center));
                        jump = false;
                    }
                }
                ui.end_row();
            }
        });
    });
    asked && !jump
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    /// Pictures asked from the website: None while on the way, empty when the fetch failed.
    static FETCHED: std::cell::RefCell<std::collections::HashMap<&'static str, Option<Vec<u8>>>> = Default::default();
}

/// The picture `name` from ../img/ of the website, or None while it is being fetched.
#[cfg(target_arch = "wasm32")]
fn fetched(ctx: &egui::Context, name: &'static str) -> Option<Vec<u8>> {
    if let Some(got) = FETCHED.with(|f| f.borrow().get(name).cloned()) {
        return got;
    }
    FETCHED.with(|f| f.borrow_mut().insert(name, None));
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        use eframe::wasm_bindgen::JsCast as _;
        let get = async {
            let w = eframe::web_sys::window()?;
            let r: eframe::web_sys::Response = wasm_bindgen_futures::JsFuture::from(w.fetch_with_str(&format!("../img/{name}"))).await.ok()?.dyn_into().ok()?;
            let buf = wasm_bindgen_futures::JsFuture::from(r.array_buffer().ok()?).await.ok()?;
            r.ok().then(|| js_sys::Uint8Array::new(&buf).to_vec())
        };
        let bytes = get.await.unwrap_or_default();
        FETCHED.with(|f| f.borrow_mut().insert(name, Some(bytes)));
        ctx.request_repaint();
    });
    None
}

impl App {
    fn shot(&mut self, ctx: &egui::Context, name: &'static str) -> Option<egui::TextureHandle> {
        if let Some(t) = self.shots.get(name) {
            return Some(t.clone());
        }
        let bytes = SHOTS.iter().find(|s| s.0 == name)?.1;
        #[cfg(target_arch = "wasm32")]
        let got = (bytes.is_empty()).then(|| fetched(ctx, name)).flatten()?;
        #[cfg(target_arch = "wasm32")]
        let bytes = &got[..];
        let im = image::load_from_memory(bytes).ok()?.to_rgba8();
        let size = [im.width() as usize, im.height() as usize];
        let t = ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied(size, &im), egui::TextureOptions::LINEAR);
        self.shots.insert(name, t.clone());
        Some(t)
    }

    pub(crate) fn ui_manual(&mut self, ui: &mut egui::Ui) {
        let secs = sections();
        self.manual = self.manual.min(secs.len() - 1);
        let c = theme::pal(ui);
        // Sections that mention the words in the search box, with the number of lines that do.
        let q = self.manual_find.trim().to_lowercase();
        let hits: Vec<usize> = secs.iter().map(|(t, lines)| hits(&q, t, lines)).collect();
        let listed = |k: usize| q.is_empty() || hits[k] > 0;
        let label = |k: usize| if q.is_empty() { secs[k].0.to_string() } else { format!("{}  ({})", secs[k].0, hits[k]) };
        let find = |ui: &mut egui::Ui, text: &mut String| {
            let r = ui.add(egui::TextEdit::singleline(text).margin(egui::Margin::symmetric(6, 5)).hint_text("Search the manual").desired_width(f32::INFINITY))
                .on_hover_text("Lists the sections that contain these words, with the number of lines that do, and marks those lines in the text. Enter opens the section with the most.");
            r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
        };
        // Set when a section is opened from a search: the text then scrolls to its first marked line.
        let moved = ui.input(|i| i.pointer.any_down() || i.smooth_scroll_delta != egui::Vec2::ZERO);
        let mut jump = !moved && ui.data(|d| d.get_temp(egui::Id::new("manual jump"))).unwrap_or(false);
        if ui.available_width() < 620.0 {
            // A narrow window has no room for the contents beside the text: search and a list above it.
            if find(ui, &mut self.manual_find) {
                if let Some(k) = most(&hits) {
                    self.manual = k;
                    jump = true;
                }
            }
            crate::theme::combo("manual section").selected_text(secs[self.manual].0).width(ui.available_width()).show_ui(ui, |ui| {
                for k in (0..secs.len()).filter(|&k| listed(k)) {
                    jump |= crate::theme::pick(ui, &mut self.manual, k, label(k)).clicked();
                }
            });
            if ui.add(theme::side_action("Save the manual as PDF")).clicked() {
                self.save_manual_pdf();
            }
            ui.add_space(6.0);
        } else {
        egui::SidePanel::left("manual contents").resizable(false).exact_width(250.0).frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 14, top: 0, bottom: 0 })).show_inside(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                    if ui.add(theme::side_action("Save the manual as PDF")).on_hover_text("This manual with its pictures as an A4 PDF, to keep or print. Fetched from the Modalyx website.").clicked() {
                        self.save_manual_pdf();
                    }
                    ui.add_space(8.0);
                    if find(ui, &mut self.manual_find) {
                        if let Some(k) = most(&hits) {
                            self.manual = k;
                            jump = true;
                        }
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new("CONTENTS").size(11.0).color(c.weak));
                    // neutral grey for the open section, like the sidebar, instead of the blue text selection
                    let v = ui.visuals_mut();
                    v.selection.bg_fill = if v.dark_mode { theme::rgb(0x464649) } else { theme::rgb(0xDCDCE0) };
                    v.selection.stroke.color = c.text;
                    for k in (0..secs.len()).filter(|&k| listed(k)) {
                        if ui.selectable_label(self.manual == k, label(k)).clicked() {
                            self.manual = k;
                            jump = true;
                        }
                    }
                    if !q.is_empty() && hits.iter().all(|&h| h == 0) {
                        ui.label(RichText::new("No section contains that.").size(13.0).color(c.weak));
                    }
                });
            });
        });
        }
        let (title, lines) = &secs[self.manual];
        let mut go = None;
        egui::ScrollArea::vertical().id_salt(("manual", self.manual)).show(ui, |ui| { egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 16, top: 0, bottom: 0 }).show(ui, |ui| {
            ui.set_max_width((ui.available_width() - 4.0).min(900.0));
            ui.label(RichText::new(*title).font(theme::bold(21.0)));
            ui.add_space(6.0);
            let mut k = 0;
            // In the browser the pictures arrive later and push the text down: the jump is repeated until those above are there.
            let (mut waiting, mut again) = (false, false);
            while k < lines.len() {
                let line = lines[k].trim_end();
                if line.starts_with('|') {
                    let n = lines[k..].iter().take_while(|l| l.starts_with('|')).count();
                    if table(ui, k, &lines[k..k + n], &q, jump) {
                        jump = false;
                        again = waiting;
                    }
                    k += n;
                    continue;
                }
                if jump && !q.is_empty() && line.to_lowercase().contains(&q) {
                    ui.scroll_to_cursor(Some(egui::Align::TOP));
                    jump = false;
                    again = waiting;
                }
                k += 1;
                if line.is_empty() {
                    ui.add_space(3.0);
                } else if let Some(t) = line.strip_prefix("### ") {
                    ui.add_space(10.0);
                    ui.label(theme::sci_job(t, 17.0, ui.visuals().strong_text_color(), true));
                } else if let Some(t) = line.strip_prefix("- ") {
                    theme::bullet(ui, mark(ui, &q, t));
                } else if let Some(t) = line.strip_prefix("> ") {
                    egui::Frame::new().fill(c.accent.gamma_multiply(0.12)).corner_radius(egui::CornerRadius::same(8)).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                        ui.add(egui::Label::new(mark(ui, &q, t)).wrap());
                    });
                } else if let Some((caption, file)) = line.strip_prefix("![").and_then(|r| r.strip_suffix(')')).and_then(|r| r.split_once("](")) {
                    let name = SHOTS.iter().map(|s| s.0).find(|n| file.ends_with(n));
                    if let Some(t) = name.and_then(|n| self.shot(ui.ctx(), n)) {
                        let w = ui.available_width().min(t.size_vec2().x);
                        ui.add_space(4.0);
                        ui.add(egui::Image::new(&t).fit_to_exact_size(egui::vec2(w, w * t.size_vec2().y / t.size_vec2().x)).corner_radius(egui::CornerRadius::same(8)));
                    } else {
                        waiting = true;
                    }
                    ui.label(theme::sci_job(caption, 13.0, c.weak, false));
                    ui.add_space(4.0);
                } else {
                    ui.add(egui::Label::new(mark(ui, &q, line)).wrap());
                }
            }
            ui.data_mut(|d| d.insert_temp(egui::Id::new("manual jump"), again));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if self.manual > 0 && ui.button(format!("Back: {}", secs[self.manual - 1].0)).clicked() {
                    go = Some(self.manual - 1);
                }
                if self.manual + 1 < secs.len() && theme::primary(ui, &format!("Next: {}", secs[self.manual + 1].0)).clicked() {
                    go = Some(self.manual + 1);
                }
            });
            ui.add_space(20.0);
        }); });
        if let Some(k) = go {
            self.manual = k;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every picture the manual names is bundled, and every bundled picture is used.
    #[test]
    fn manual_and_screenshots_agree() {
        let mut named: Vec<&str> = TEXT.lines().filter_map(|l| l.strip_prefix("![")?.rsplit_once("](img/")?.1.strip_suffix(')')).collect();
        named.sort();
        assert_eq!(named, SHOTS.iter().map(|s| s.0).collect::<Vec<_>>());
        assert!(sections().len() > 10);
        let secs = sections();
        assert!(secs.iter().any(|(t, l)| hits("monte carlo", t, l) > 0));
        assert!(secs.iter().all(|(t, l)| hits("", t, l) == 0 && hits("zzzqqq", t, l) == 0));
        assert_eq!(cells("| A \\| B | c |"), vec!["A | B", "c"]);
    }
}
