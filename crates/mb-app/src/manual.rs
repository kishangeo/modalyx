//! In-app user manual: shows docs/manual.md, the file GitHub also displays, with its screenshots.
//!
//! Only the Markdown the manual uses is understood: "## " sections, "### " headings, paragraphs
//! (one per line), "- " bullets, "> " notes, tables and "![caption](img/file.png)" pictures.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::{theme, App};
use eframe::egui::{self, RichText};

const TEXT: &str = include_str!("../../../docs/manual.md");

macro_rules! shots {
    ($($n:literal),* $(,)?) => { &[$(($n, include_bytes!(concat!("../../../docs/img/", $n)) as &[u8])),*] };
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

fn cells(row: &str) -> Vec<String> {
    row.trim().trim_matches('|').replace("\\|", "\u{1}").split('|').map(|c| c.trim().replace('\u{1}', "|")).collect()
}

fn table(ui: &mut egui::Ui, id: usize, rows: &[&str]) {
    let cols = cells(rows[0]).len().max(1);
    let width = ((ui.available_width() - 40.0) / cols as f32).max(120.0);
    theme::card(ui, "", |ui| {
        egui::Grid::new(("manual table", id)).striped(true).max_col_width(width).spacing([18.0, 8.0]).show(ui, |ui| {
            for (k, row) in rows.iter().filter(|r| !r.contains("---")).enumerate() {
                for c in cells(row) {
                    ui.add(egui::Label::new(if k == 0 { RichText::new(c).font(theme::bold(15.0)) } else { RichText::new(c) }).wrap());
                }
                ui.end_row();
            }
        });
    });
}

impl App {
    fn shot(&mut self, ctx: &egui::Context, name: &'static str) -> Option<egui::TextureHandle> {
        if let Some(t) = self.shots.get(name) {
            return Some(t.clone());
        }
        let bytes = SHOTS.iter().find(|s| s.0 == name)?.1;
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
        egui::SidePanel::left("manual contents").resizable(false).exact_width(250.0).frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 14, top: 0, bottom: 0 })).show_inside(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                    if ui.add(theme::side_action("Save the manual as PDF")).on_hover_text("This manual with its pictures as an A4 PDF, to keep or print. Fetched from the Modalyx website.").clicked() {
                        self.save_manual_pdf();
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new("CONTENTS").size(11.0).color(c.weak));
                    // neutral grey for the open section, like the sidebar, instead of the blue text selection
                    let v = ui.visuals_mut();
                    v.selection.bg_fill = if v.dark_mode { theme::rgb(0x464649) } else { theme::rgb(0xDCDCE0) };
                    v.selection.stroke.color = c.text;
                    for (k, (title, _)) in secs.iter().enumerate() {
                        if ui.selectable_label(self.manual == k, *title).clicked() {
                            self.manual = k;
                        }
                    }
                });
            });
        });
        let (title, lines) = &secs[self.manual];
        let mut go = None;
        egui::ScrollArea::vertical().id_salt(("manual", self.manual)).show(ui, |ui| { egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 16, top: 0, bottom: 0 }).show(ui, |ui| {
            ui.set_max_width((ui.available_width() - 4.0).min(900.0));
            ui.label(RichText::new(*title).font(theme::bold(21.0)));
            ui.add_space(6.0);
            let mut k = 0;
            while k < lines.len() {
                let line = lines[k].trim_end();
                if line.starts_with('|') {
                    let n = lines[k..].iter().take_while(|l| l.starts_with('|')).count();
                    table(ui, k, &lines[k..k + n]);
                    k += n;
                    continue;
                }
                k += 1;
                if line.is_empty() {
                    ui.add_space(3.0);
                } else if let Some(t) = line.strip_prefix("### ") {
                    ui.add_space(10.0);
                    ui.label(RichText::new(t).font(theme::bold(17.0)));
                } else if let Some(t) = line.strip_prefix("- ") {
                    theme::bullet(ui, t);
                } else if let Some(t) = line.strip_prefix("> ") {
                    egui::Frame::new().fill(c.accent.gamma_multiply(0.12)).corner_radius(egui::CornerRadius::same(8)).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                        ui.add(egui::Label::new(t).wrap());
                    });
                } else if let Some((caption, file)) = line.strip_prefix("![").and_then(|r| r.strip_suffix(')')).and_then(|r| r.split_once("](")) {
                    let name = SHOTS.iter().map(|s| s.0).find(|n| file.ends_with(n));
                    if let Some(t) = name.and_then(|n| self.shot(ui.ctx(), n)) {
                        let w = ui.available_width().min(t.size_vec2().x);
                        ui.add_space(4.0);
                        ui.add(egui::Image::new(&t).fit_to_exact_size(egui::vec2(w, w * t.size_vec2().y / t.size_vec2().x)).corner_radius(egui::CornerRadius::same(8)));
                    }
                    ui.label(RichText::new(caption).size(13.0).color(c.weak));
                    ui.add_space(4.0);
                } else {
                    ui.add(egui::Label::new(line).wrap());
                }
            }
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
        assert_eq!(cells("| A \\| B | c |"), vec!["A | B", "c"]);
    }
}
