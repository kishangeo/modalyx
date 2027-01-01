//! Secondary standards: analyses named "Standard" stay out of every phase mean and are
//! compared with a reference composition entered by the user (recovery and drift).
//! The population of such an analysis is the name of the standard.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::{copy, theme, App, Doc};
use eframe::egui::{self, RichText};
use mb_core::comp::{self, Comp, N, NAMES};
use mb_core::qc;
use serde::{Deserialize, Serialize};

/// The accepted composition of one standard, in the 14 components (wt.%); zero where none is given.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Standard {
    pub name: String,
    pub reference: Comp,
}

pub struct Row {
    pub oxide: usize,
    pub reference: f64,
    pub mean: f64,
    pub sd: Option<f64>,
    /// 100 x mean / reference.
    pub recovery: Option<f64>,
    /// Last analysis minus first, in % of the reference: a trend through the session.
    pub drift: Option<f64>,
}

/// One row per component that the reference or the analyses hold. `analyses` in acquisition order.
pub fn recovery(reference: &Comp, analyses: &[Comp]) -> Vec<Row> {
    if analyses.is_empty() {
        return vec![];
    }
    let (mean, sd) = (comp::mean(analyses), comp::sd(analyses));
    (0..N)
        .filter(|&i| reference[i] > 0.0 || mean[i] > 0.0)
        .map(|i| {
            let known = reference[i] > 0.0;
            Row {
                oxide: i,
                reference: reference[i],
                mean: mean[i],
                sd: sd.map(|s| s[i]),
                recovery: known.then(|| 100.0 * mean[i] / reference[i]),
                drift: (known && analyses.len() >= 2).then(|| 100.0 * (analyses[analyses.len() - 1][i] - analyses[0][i]) / reference[i]),
            }
        })
        .collect()
}

fn name_of(population: &str) -> String {
    if population.trim().is_empty() { qc::STANDARD.to_string() } else { population.trim().to_string() }
}

/// Names of the standards among the analyses, in order of first appearance.
pub fn names(doc: &Doc) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for r in doc.spots.iter().filter(|r| r.phase == qc::STANDARD) {
        let n = name_of(&r.population);
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// Analyses of one standard in acquisition order (time, then sample and point number);
/// in the order of the table when a time is written in a way that does not sort (day first, month names).
fn analyses(doc: &Doc, name: &str) -> Vec<Comp> {
    let mut rows: Vec<_> = doc.spots.iter().filter(|r| r.phase == qc::STANDARD && name_of(&r.population) == name).collect();
    if rows.iter().all(|r| r.spot.time.is_empty() || mb_core::bse::minutes(&r.spot.time).is_some()) {
        // By the time itself: as text, 9:05 would stand after 10:30.
        rows.sort_by(|a, b| {
            let key = |r: &'_ crate::SpotRow| mb_core::bse::minutes(&r.spot.time);
            (key(a), &a.spot.time, &a.spot.sample, a.spot.no).cmp(&(key(b), &b.spot.time, &b.spot.sample, b.spot.no))
        });
    }
    rows.iter().map(|r| r.spot.comp()).collect()
}

fn reference(doc: &Doc, name: &str) -> Comp {
    doc.standards.iter().find(|s| s.name == name).map_or([0.0; N], |s| s.reference)
}

/// Every standard as a table, for the clipboard and the workbook.
pub fn table(doc: &Doc) -> Vec<Vec<String>> {
    let mut rows = vec![["Standard", "Component", "Reference (wt.%)", "Measured mean (wt.%)", "SD", "n", "Recovery (%)", "First to last (% of reference)"].map(String::from).to_vec()];
    for name in names(doc) {
        let a = analyses(doc, &name);
        for r in recovery(&reference(doc, &name), &a) {
            let opt = |v: Option<f64>, d: usize| v.map_or(String::new(), |v| format!("{v:.d$}"));
            rows.push(vec![
                name.clone(),
                NAMES[r.oxide].to_string(),
                if r.reference > 0.0 { format!("{:.3}", r.reference) } else { String::new() },
                format!("{:.3}", r.mean),
                opt(r.sd, 3),
                a.len().to_string(),
                opt(r.recovery, 1),
                opt(r.drift, 1),
            ]);
        }
    }
    rows
}

impl App {
    /// Recovery table of the secondary standards, on the Analyses page while any analysis is named Standard.
    pub(crate) fn ui_standards(&mut self, ui: &mut egui::Ui) {
        let names = names(&self.doc);
        if names.is_empty() {
            return;
        }
        let c = theme::pal(ui);
        crate::theme::fold("Secondary standards").default_open(true).show(ui, |ui| {
            ui.label(RichText::new("Analyses named Standard never enter a phase mean. Their population is the name of the standard. Enter the accepted composition to see the recovery (100 x measured / reference) and the change from the first to the last analysis.").size(13.0).color(c.weak));
            for name in &names {
                let a = analyses(&self.doc, name);
                let at = self.doc.standards.iter().position(|s| s.name == *name).unwrap_or_else(|| {
                    self.doc.standards.push(Standard { name: name.clone(), reference: [0.0; N] });
                    self.doc.standards.len() - 1
                });
                let refc = &mut self.doc.standards[at].reference;
                let rows = recovery(refc, &a);
                ui.add_space(4.0);
                ui.label(RichText::new(format!("{name} (n = {})", a.len())).strong());
                egui::Grid::new(("standard", name.as_str())).striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                    for h in ["Component", "Reference", "Measured", "SD", "Recovery (%)", "First to last (%)"] {
                        crate::theme::head(ui, h);
                    }
                    ui.end_row();
                    for r in &rows {
                        ui.label(crate::theme::sci(ui, NAMES[r.oxide]));
                        crate::theme::num(ui, None, crate::theme::drag(&mut refc[r.oxide], 0.0..=100.0).speed(0.01).max_decimals(3));
                        ui.label(format!("{:.3}", r.mean));
                        ui.label(r.sd.map_or(String::new(), |v| format!("{v:.3}")));
                        // Colour only where the reference is at least 1 wt.%: below that the relative error of the probe dominates.
                        let tone = |v: f64| if r.reference < 1.0 { c.text } else if v.abs() <= 2.0 { c.good } else if v.abs() <= 5.0 { c.warn } else { c.bad };
                        match r.recovery {
                            Some(v) => ui.label(RichText::new(format!("{v:.1}")).color(tone(v - 100.0))),
                            None => ui.label(""),
                        };
                        match r.drift {
                            Some(v) => ui.label(RichText::new(format!("{v:+.1}")).color(tone(v))),
                            None => ui.label(""),
                        };
                        ui.end_row();
                    }
                });
            }
            ui.add_space(4.0);
            crate::theme::fold("Paste a reference composition").show(ui, |ui| {
                ui.label("Copy the accepted composition of a standard from a spreadsheet or its certificate and paste it here: a column with or without the oxide names beside it, or a row of names over a row of values.");
                ui.add(egui::TextEdit::multiline(&mut self.paste).desired_rows(5).desired_width(320.0).hint_text("SiO2\t50.9\nTiO2\t4.1\nAl2O3\t12.5\n..."));
                ui.horizontal_wrapped(|ui| {
                    for s in self.doc.standards.iter_mut().filter(|s| names.contains(&s.name)) {
                        if ui.add_enabled(!self.paste.trim().is_empty(), egui::Button::new(format!("Fill {}", s.name))).clicked() {
                            self.status = match mb_core::comp::from_text(&self.paste) {
                                Ok(c) => {
                                    s.reference = c;
                                    self.paste.clear();
                                    format!("{}: reference filled, total {:.2} wt.%. Check it in the table.", s.name, mb_core::comp::total(&c))
                                }
                                Err(e) => e,
                            };
                        }
                    }
                });
            });
            if ui.button("Copy standards table (Markdown)").clicked() {
                ui.ctx().copy_text(copy::markdown(&table(&self.doc)));
                self.status = "Standards table copied to the clipboard.".into();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standards_stay_out_of_the_means() {
        let mut app = App::default();
        app.demo();
        for r in &mut app.doc.spots {
            if let Some(h) = r.hint.first().map(|h| h.0.clone()) {
                crate::assign(r, &h);
            }
        }
        // Olivine analyses that enter the mean (point 8 is left out by its low total).
        let n_ol = app.doc.spots.iter().filter(|r| r.phase == "Olivine" && r.include).count();
        // Two olivine analyses become the standard "SC olivine".
        let picked: Vec<usize> = app.doc.spots.iter().enumerate().filter(|(_, r)| r.phase == "Olivine").map(|(i, _)| i).take(2).collect();
        for &i in &picked {
            crate::assign(&mut app.doc.spots[i], qc::STANDARD);
            app.doc.spots[i].population = "SC olivine".into();
            assert!(!app.doc.spots[i].include);
            app.doc.spots[i].include = true; // even when ticked by hand
        }
        app.build_means();
        let ol = app.doc.project.phases.iter().find(|e| e.choice == "Olivine").unwrap();
        assert_eq!(ol.spots.len(), n_ol - 2);
        assert!(!app.doc.project.phases.iter().any(|e| e.choice == qc::STANDARD));
        assert_eq!(names(&app.doc), vec!["SC olivine".to_string()]);
        // Reference = first analysis: its recovery is the mean over the first, the drift is last minus first.
        let a = analyses(&app.doc, "SC olivine");
        let (first, second) = (app.doc.spots[picked[0]].spot.time.clone(), app.doc.spots[picked[1]].spot.time.clone());
        app.doc.spots[picked[0]].spot.time = "31/12/2025".into();
        app.doc.spots[picked[1]].spot.time = "02/01/2026".into();
        assert!(analyses(&app.doc, "SC olivine")[0] == app.doc.spots[picked[0]].spot.comp());
        app.doc.spots[picked[0]].spot.time = "2026-01-05 10:30".into();
        app.doc.spots[picked[1]].spot.time = "2026-01-05 9:05".into();
        assert!(analyses(&app.doc, "SC olivine")[0] == app.doc.spots[picked[1]].spot.comp());
        app.doc.spots[picked[1]].spot.time = second;
        app.doc.spots[picked[0]].spot.time = first;
        app.doc.standards.push(Standard { name: "SC olivine".into(), reference: a[0] });
        let rows = recovery(&a[0], &a);
        let mg = rows.iter().find(|r| NAMES[r.oxide] == "MgO").unwrap();
        assert!((mg.recovery.unwrap() - 100.0 * (a[0][mg.oxide] + a[1][mg.oxide]) / 2.0 / a[0][mg.oxide]).abs() < 1e-9);
        assert!((mg.drift.unwrap() - 100.0 * (a[1][mg.oxide] - a[0][mg.oxide]) / a[0][mg.oxide]).abs() < 1e-9);
        let t = table(&app.doc);
        assert!(t.len() > 3 && t[1][0] == "SC olivine" && t[1][5] == "2");
        // Without a reference only the measured values are listed.
        assert!(recovery(&[0.0; N], &a).iter().all(|r| r.recovery.is_none() && r.drift.is_none()));
    }
}
