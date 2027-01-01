//! Analyses page: import, a sortable and filterable table of every analysis, bulk naming of
//! selected rows, outlier flags and a chemistry chart.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::{assign, text, theme, App, Doc, Pick, SpotRow, Tab};
use eframe::egui::{self, RichText};
use egui_extras::{Column, TableBuilder};
use mb_core::comp::NAMES;
use mb_core::qc::{self, TotalFlag};
use mb_core::{bse, formula, project::{self, PhaseEntry}};
use std::collections::BTreeSet;

pub(crate) const QUICK: [&str; 7] = ["All analyses", "Unassigned", "Ambiguous (mineral or glass)", "Outside the total rule", "Outliers and formula", "Included", "Excluded"];

/// What a column sorts by.
#[derive(Clone, PartialEq)]
pub(crate) enum Key {
    Use,
    Spot,
    Total,
    Rule,
    Outlier,
    Suggested,
    Phase,
    Population,
    Mg,
    Oxide(String),
}

/// Included outliers, formula misfits and analyses with unreadable cells, with no note: they go into the phase means unless someone looks at them.
pub(crate) fn to_review(spots: &[SpotRow]) -> Vec<usize> {
    outlier_flags(spots).iter().enumerate().filter(|(i, f)| (f.is_some() || misfit(&spots[*i])) && spots[*i].include && spots[*i].reason.trim().is_empty()).map(|(i, _)| i).collect()
}

/// Goes into a phase mean: ticked, and named as a phase of the charge.
pub(crate) fn feeds_mean(r: &SpotRow) -> bool {
    r.include && r.phase != "Unidentified" && r.phase != qc::STANDARD
}

/// What to say when an analysis is ticked again whose note, perhaps written when it was excluded, still marks it as reviewed.
pub(crate) fn put_back(r: &SpotRow) -> Option<String> {
    let note = r.reason.trim();
    (!note.is_empty()).then(|| format!("{} is included again. Its note \"{note}\" still marks it as reviewed: clear the note if it should be checked again.", r.spot.id()))
}

/// The analysis does not fit the mineral formula of the phase it is named as, or has a cell that could not be read.
pub(crate) fn misfit(r: &SpotRow) -> bool {
    !r.spot.unread.is_empty() || mb_core::mineral::warning(&r.phase, &r.spot.comp()).is_some()
}

/// Of the analyses behind a phase mean: those still to review, and whether the included analyses of that phase
/// and population are no longer the ones it was built from.
pub(crate) fn mean_state(spots: &[SpotRow], e: &PhaseEntry, review: &[usize]) -> (BTreeSet<String>, bool) {
    let ids: BTreeSet<String> = e.spot_ids.iter().cloned().collect();
    let Some(first) = spots.iter().find(|r| ids.contains(&r.spot.id())) else { return Default::default() };
    let now: BTreeSet<String> = spots
        .iter()
        .filter(|r| feeds_mean(r) && r.phase == first.phase && r.population.trim() == first.population.trim())
        .map(|r| r.spot.id())
        .collect();
    (review.iter().map(|&i| spots[i].spot.id()).filter(|id| ids.contains(id)).collect(), now != ids || first.phase != e.choice)
}

/// The phases of the balance whose mean holds analyses still to review, with those analyses.
pub(crate) fn unreviewed(doc: &Doc) -> Vec<(String, BTreeSet<String>)> {
    let review = to_review(&doc.spots);
    doc.project.phases.iter().filter(|e| e.phase.active).map(|e| (e.phase.name.clone(), mean_state(&doc.spots, e, &review).0)).filter(|(_, ids)| !ids.is_empty()).collect()
}

/// The report of the engine, with a line for each mean that holds analyses still to review.
pub(crate) fn report_rows(doc: &Doc, r: &project::Results) -> Vec<Vec<String>> {
    let mut rows = project::report_rows(&doc.project, r);
    for (name, ids) in unreviewed(doc) {
        rows.insert(2, vec!["To review".into(), format!("{name}: {} in this mean, apart from the others of the phase, off its formula or with a cell that is no number, without a note: {}", count(ids.len()), ids.into_iter().collect::<Vec<_>>().join("; "))]);
    }
    rows
}

pub(crate) fn count(n: usize) -> String {
    format!("{n} {}", if n == 1 { "analysis" } else { "analyses" })
}

pub(crate) fn ambiguous(r: &SpotRow) -> bool {
    // A phase named in the comment settles it.
    r.phase == "Unidentified" && r.hint.len() > 1 && r.hint[1].0 == "Silicate glass/melt" && mb_core::phaseid::from_comment(&r.spot.comment).is_none()
}

/// Per analysis: the oxide and modified z-score that set it apart from the other analyses
/// of the same phase and population (`qc::outliers`).
pub(crate) fn outlier_flags(spots: &[SpotRow]) -> Vec<Option<(usize, f64)>> {
    let mut out = vec![None; spots.len()];
    let mut groups: std::collections::BTreeMap<(&str, &str), Vec<usize>> = Default::default();
    for (i, r) in spots.iter().enumerate().filter(|(_, r)| r.phase != "Unidentified") {
        groups.entry((r.phase.as_str(), r.population.trim())).or_default().push(i);
    }
    for idx in groups.values() {
        let comps: Vec<_> = idx.iter().map(|&i| spots[i].spot.comp()).collect();
        for (k, f) in qc::outliers(&comps).into_iter().enumerate() {
            out[idx[k]] = f;
        }
    }
    out
}

fn oxide(r: &SpotRow, name: &str) -> Option<f64> {
    r.spot.oxides.iter().find(|(k, _)| k == name).map(|(_, v)| *v)
}

/// Value of a chart axis: "Total", "Mg#", "FeOT" (all iron as FeO, however the table gives it) or an oxide as reported.
fn axis(r: &SpotRow, name: &str) -> Option<f64> {
    match name {
        "Total" => Some(r.spot.total),
        "Mg#" => formula::mg_number(&r.spot.comp()),
        "FeOT" => Some(r.spot.comp()[mb_core::comp::FE]),
        _ => oxide(r, name),
    }
}

/// Eleven colours for phases, in turn.
pub(crate) fn colour_cycle(dark: bool) -> [egui::Color32; 11] {
    let p = theme::palette(dark);
    // A yellow of its own: in the dark theme the warning colour is the same orange as iron.
    let yellow = theme::rgb(if dark { 0xFFE14D } else { 0x8F7600 });
    // Lighter than the blue of the tiles: circles of this colour lie on grey photos.
    let blue = if dark { theme::rgb(0x829BFF) } else { p.blue };
    [p.teal, blue, p.iron, p.good, yellow, p.bad, theme::rgb(if dark { 0xB07CF5 } else { 0x9A5FE8 }), theme::rgb(if dark { 0xE879C4 } else { 0xC2519B }),
     theme::rgb(if dark { 0xB0855A } else { 0x9C7347 }), theme::rgb(if dark { 0xD7D7DB } else { 0x3A3A3C }), theme::rgb(if dark { 0xB5E61D } else { 0x6B8E00 })]
}

/// A colour for each phase name, the same on every page: the usual phases have a fixed place in the cycle,
/// any other phase, or a second one of its kind, takes the next free place.
pub(crate) fn colours_of(names: &[String], dark: bool) -> Vec<egui::Color32> {
    const FIXED: [(&str, usize); 13] = [("melt", 0), ("glass", 0), ("liquid", 0), ("clinopyroxene", 1), ("cpx", 1), ("orthopyroxene", 2), ("opx", 2), ("olivine", 3), ("plagioclase", 4), ("garnet", 5), ("spinel", 6), ("chromite", 6), ("pigeonite", 7)];
    let cycle = colour_cycle(dark);
    let mut at: Vec<Option<usize>> = vec![];
    for n in names {
        let n = n.to_lowercase();
        let k = FIXED.iter().find(|f| n.contains(f.0)).map(|f| f.1);
        at.push(k.filter(|k| !at.contains(&Some(*k))));
    }
    for j in 0..at.len() {
        if at[j].is_none() {
            at[j] = Some((0..cycle.len()).find(|k| !at.contains(&Some(*k))).unwrap_or(j % cycle.len()));
        }
    }
    at.into_iter().flatten().map(|k| cycle[k]).collect()
}

pub(crate) fn phase_colors(spots: &[SpotRow], dark: bool) -> Vec<(String, egui::Color32)> {
    let p = theme::palette(dark);
    let mut names: Vec<String> = vec![];
    for r in spots {
        if r.phase != "Unidentified" && !names.contains(&r.phase) {
            names.push(r.phase.clone());
        }
    }
    names.sort();
    let mut out: Vec<(String, egui::Color32)> = {
        let cols = colours_of(&names, dark);
        names.into_iter().zip(cols).collect()
    };
    out.push(("Unidentified".into(), p.slate));
    out
}

impl App {
    /// Name, include, exclude or group the selected analyses together. A line of its own,
    /// so the page does not jump when the first analysis is selected; `hint` fills it until then.
    pub(crate) fn bulk_bar(&mut self, ui: &mut egui::Ui, hint: &str) {
        let c = theme::pal(ui);
        ui.horizontal_wrapped(|ui| {
            if !self.picked.is_empty() {
                theme::pill(ui, &format!("{} selected", self.picked.len()), c.link);
                let mut name = None;
                crate::theme::combo("bulk phase").selected_text("Name as...").width(170.0).show_ui(ui, |ui| {
                    for (choice, _) in qc::CHOICES {
                        if crate::theme::item(ui, false, choice).clicked() {
                            name = Some(choice);
                        }
                    }
                });
                let (mut include, mut pop) = (None, false);
                // The box shows the note the selection shares, and what is typed is stored as it is typed.
                let id = egui::Id::new("bulk note");
                if !ui.memory(|m| m.has_focus(id)) {
                    let mut notes = self.picked.iter().filter_map(|&i| self.doc.spots.get(i)).map(|r| r.reason.as_str());
                    let first = notes.next().unwrap_or_default();
                    self.bulk_note = if notes.all(|n| n == first) { first.to_string() } else { String::new() };
                }
                if ui.button("Include").clicked() {
                    include = Some(true);
                }
                if ui.button("Exclude").on_hover_text("Unticks Use. Write why in the box beside it.").clicked() {
                    include = Some(false);
                }
                let entered = |r: egui::Response| r.lost_focus() && r.ctx.input(|i| i.key_pressed(egui::Key::Enter));
                let note = ui.add(egui::TextEdit::singleline(&mut self.bulk_note).id(id).margin(egui::Margin::symmetric(6, 5)).hint_text("reason / note").desired_width(150.0)).on_hover_text("Reason / note of the selected analyses: stored as you type.").changed();
                pop |= entered(ui.add(egui::TextEdit::singleline(&mut self.bulk_pop).margin(egui::Margin::symmetric(6, 5)).hint_text("population").desired_width(72.0)).on_hover_text("Enter sets it for the selected analyses, like Set population."));
                if ui.button("Set population").clicked() {
                    pop = true;
                }
                for &i in &self.picked {
                    let Some(r) = self.doc.spots.get_mut(i) else { continue };
                    if let Some(choice) = name {
                        assign(r, choice);
                    }
                    if let Some(v) = include {
                        if let Some(m) = put_back(r).filter(|_| v && !r.include) {
                            self.status = m;
                        }
                        r.include = v;
                    }
                    if pop {
                        r.population = self.bulk_pop.trim().to_string();
                    }
                    if note {
                        r.reason = self.bulk_note.clone();
                    }
                }
                if ui.button("Clear selection").clicked() {
                    self.picked.clear();
                }
            } else {
                // As tall as the buttons that replace the hint, so the rows below stay where they are.
                ui.set_min_height((ui.text_style_height(&egui::TextStyle::Button) + 2.0 * ui.spacing().button_padding.y).max(ui.spacing().interact_size.y));
                ui.label(RichText::new(hint).size(13.0).color(c.weak));
            }
        });
    }

    /// Builds the phase means, after the question when analyses to review would go into them.
    pub(crate) fn ask_to_build(&mut self) {
        if !self.doc.spots.iter().any(feeds_mean) {
            self.status = "Nothing to build from: tick and name at least one analysis on the Analyses page.".into();
        } else if to_review(&self.doc.spots).is_empty() {
            self.build_means();
        } else {
            self.ask_build = true;
        }
    }

    /// The questions of the toolbar: clear every analysis, or build means that include unreviewed outliers.
    /// Drawn by `update` before the panels, like the question about unsaved changes.
    pub(crate) fn ui_spot_questions(&mut self, ctx: &egui::Context) {
        // A modal sits in the middle of the window and blocks the page below until it is answered.
        let window = |title: &'static str, ctx: &egui::Context, body: &mut dyn FnMut(&mut egui::Ui)| {
            egui::Modal::new(egui::Id::new(title)).frame(theme::dialog(ctx)).show(ctx, |ui| {
                ui.set_max_width(460.0_f32.min(ctx.screen_rect().width() - 48.0));
                ui.label(RichText::new(title).font(theme::bold(16.0)));
                ui.add_space(4.0);
                body(ui);
            })
            .should_close()
        };
        if self.ask_clear {
            let n = self.doc.spots.len();
            let mut answer = None;
            if window("Clear analyses", ctx, &mut |ui| {
                ui.label(format!("Remove all {n} analyses, the images and their decisions from the project? Undo brings them back."));
                ui.add_space(6.0);
                theme::actions(ui, |ui| {
                    if ui.add(crate::theme::danger(ui, "Clear analyses")).clicked() {
                        answer = Some(true);
                    }
                    if ui.button("Cancel").clicked() {
                        answer = Some(false);
                    }
                });
            }) {
                answer.get_or_insert(false);
            }
            if let Some(clear) = answer {
                self.ask_clear = false;
                if clear {
                    self.doc.spots.clear();
                    self.doc.images.clear();
                    self.doc.decisions.clear();
                    self.status = theme::keys("Analyses cleared. Undo (Ctrl+Z) brings them back.");
                }
            }
        }
        if self.ask_build {
            let odd = to_review(&self.doc.spots);
            let ids: Vec<String> = odd.iter().take(8).map(|&i| self.doc.spots[i].spot.id()).collect();
            let mut answer = None;
            if window("Analyses to check in the phase means", ctx, &mut |ui| {
                let one = odd.len() == 1;
                ui.label(format!(
                    "{} included {} apart from the other analyses of {} phase, {} not fit its formula or {} a cell without a number: {}{}. {} would go into the phase means as {} {}, and the balance would still report Solved.",
                    odd.len(),
                    if one { "analysis stands" } else { "analyses stand" },
                    if one { "its" } else { "their" },
                    if one { "does" } else { "do" },
                    if one { "has" } else { "have" },
                    ids.join(", "),
                    if odd.len() > ids.len() { ", ..." } else { "" },
                    if one { "It" } else { "They" },
                    if one { "it" } else { "they" },
                    if one { "is" } else { "are" },
                ));
                ui.label("Exclude the ones that are mixed spots or another phase, or write in Reason / note why they stay.");
                ui.add_space(6.0);
                theme::actions(ui, |ui| {
                    if theme::primary(ui, "Show them").clicked() {
                        answer = Some(1);
                    }
                    if ui.button("Cancel").clicked() {
                        answer = Some(0);
                    }
                    if ui.button("Build anyway").clicked() {
                        answer = Some(2);
                    }
                });
            }) {
                answer.get_or_insert(0);
            }
            if let Some(a) = answer {
                self.ask_build = false;
                match a {
                    1 => {
                        self.show_rows(4);
                        self.tab = Tab::Spots;
                    }
                    2 => self.build_means(),
                    _ => {}
                }
            }
        }
    }

    pub(crate) fn ui_spots(&mut self, ui: &mut egui::Ui) {
        // One blue button at a time: the next step.
        let first = self.doc.spots.is_empty();
        let import = |ui: &mut egui::Ui| if first { theme::primary(ui, "Import JEOL session folder") } else { ui.button("Import JEOL session folder") };
        ui.horizontal_wrapped(|ui| {
            #[cfg(not(target_arch = "wasm32"))]
            if import(ui).on_hover_text("Reads every *_QNT folder below the chosen folder (elem.qnt, wt.qnt, stg.qnt, summary.qnt).").clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    let (mut spots, mut images) = (vec![], vec![]);
                    crate::read_folder(&dir, &mut spots, &mut images);
                    self.add_folder(spots, images);
                }
            }
            #[cfg(target_arch = "wasm32")]
            if import(ui).on_hover_text("Reads every *_QNT folder below the chosen folder (elem.qnt, wt.qnt, stg.qnt, summary.qnt) and its BSE images. The files stay on this computer.").clicked() {
                self.pick_folder(ui.ctx());
            }
            if ui.button("Open table (CSV, Excel)").on_hover_text("JEOL *_mass.csv, a Cameca-style point table, or any CSV, tab-separated or Excel table that names the oxides in its header row or first column. Several files can be chosen; every sheet of a workbook is read. Cells copied from a spreadsheet can also be pasted on this page. Mean, SD, min and max rows are left out. A picture (PNG, TIFF, JPEG, BMP) chosen here goes to Images, to be placed by its centre and width.").clicked() {
                self.pick(Pick::Table, ui.ctx());
            }
            // Every button keeps its place: one that does not apply is greyed out, never removed,
            // so the next click cannot land on a different button.
            let any = !self.doc.spots.is_empty();
            // The blue button is the next step: name the phases first, then build the means.
            let ready = self.doc.spots.iter().any(feeds_mean);
            let label = "Accept suggestions for unassigned";
            let accept = if any && !ready { theme::primary(ui, label) } else { ui.add_enabled(any, egui::Button::new(label)) };
            if accept.clicked() {
                let mut left = 0;
                for r in self.doc.spots.iter_mut().filter(|r| r.phase == "Unidentified") {
                    // A hydrous mineral with glass as the alternative is ambiguous: leave it for review.
                    if ambiguous(r) {
                        left += 1;
                    } else if let Some(h) = r.hint.first().map(|h| h.0.clone()) {
                        assign(r, &h);
                    }
                }
                self.status = format!("Suggestions accepted; {left} ambiguous analyses (mineral or glass) left for review.");
            }
            // Glass and hydrous minerals overlap chemically; texture decides. One click for the common case.
            if ui
                .add_enabled(self.doc.spots.iter().any(ambiguous), egui::Button::new("Name ambiguous as glass"))
                .on_hover_text("Assigns Silicate glass/melt to every unassigned analysis whose chemistry fits a hydrous mineral or a glass. Some may be mineral grains or mixed spots: check the Outliers and formula filter afterwards.")
                .on_disabled_hover_text("No unassigned analysis is ambiguous between a mineral and glass.")
                .clicked()
            {
                for r in self.doc.spots.iter_mut().filter(|r| ambiguous(r)) {
                    assign(r, "Silicate glass/melt");
                }
                let n = to_review(&self.doc.spots).len();
                let check = if self.doc.images.is_empty() { "" } else { " and on the Images page" };
                self.status = format!("Ambiguous analyses named Silicate glass/melt. Check them with the Outliers and formula filter{check}: {n} to review.");
            }
            let build = if ready {
                theme::primary(ui, "Build phase means")
            } else {
                ui.add_enabled(false, egui::Button::new("Build phase means")).on_disabled_hover_text("Name the phase of at least one ticked analysis first, for example with Accept suggestions for unassigned.")
            };
            if build.clicked() {
                self.ask_to_build();
            }
            if ui.add_enabled(any, egui::Button::new("Chart").selected(self.chart_on).corner_radius(6)).on_hover_text("Plot any two measured quantities, coloured by phase. Click a point to select its row.").clicked() {
                self.chart_on = !self.chart_on;
            }
            if ui.add_enabled(any, crate::theme::danger(ui, "Clear analyses")).clicked() {
                self.ask_clear = true;
            }
        });
        let c = theme::pal(ui);
        if self.doc.spots.is_empty() {
            self.picked.clear();
            theme::card(ui, "Start here", |ui| {
                let n = self.doc.project.phases.len();
                if n > 0 {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("This project already has {n} phase{}; analyses are needed only to build phase means from a session.", if n == 1 { "" } else { "s" }));
                        if ui.link("Go to Phases").clicked() {
                            self.tab = Tab::Phases;
                        }
                    });
                    ui.add_space(6.0);
                }
                #[cfg(not(target_arch = "wasm32"))]
                ui.label("Drop a JEOL session folder on this window, or press Import JEOL session folder.");
                #[cfg(target_arch = "wasm32")]
                ui.label("Press Import JEOL session folder and choose the session folder; the files are read in this browser and never leave the computer.");
                ui.label(theme::keys("Every *_QNT folder below it is read, together with its BSE images and point positions. A CSV or Excel table (JEOL, Cameca or any table that names the oxides, or the elements in wt.%) opens with Open table, or paste its cells here with Ctrl+V."));
                ui.add_space(6.0);
                for (n, t) in [
                    ("1", "Name the phase of each analysis: accept the suggestion or choose from the list."),
                    ("2", "Check the points on the Images page."),
                    ("3", "Build phase means, then describe the charge and calculate."),
                ] {
                    ui.horizontal(|ui| {
                        theme::pill(ui, n, c.link);
                        ui.add(egui::Label::new(t).wrap());
                    });
                }
                ui.add_space(6.0);
                ui.label(RichText::new("No session at hand? \"Demo session\" in the sidebar loads a synthetic session to practise on; \"Example\" shows a finished balance. The Manual explains every page.").color(c.weak));
                if ui.link("Walk through the demo session step by step (Manual, Quick tour)").clicked() {
                    self.manual = crate::manual::sections().iter().position(|s| s.0.contains("Quick tour")).unwrap_or(0);
                    self.tab = Tab::Manual;
                }
            });
            return;
        }
        let n = self.doc.spots.len();
        self.picked.retain(|&i| i < n);
        let flags = outlier_flags(&self.doc.spots);
        let rule = |r: &SpotRow| qc::total_flag(&r.phase, r.spot.total);
        let n_in = self.doc.spots.iter().filter(|r| r.include).count();
        let n_rule = self.doc.spots.iter().filter(|r| rule(r) == TotalFlag::OutsideLabRange).count();
        let n_out = to_review(&self.doc.spots).len();
        ui.horizontal_wrapped(|ui| {
            theme::pill(ui, &format!("{n} analyses"), c.blue);
            theme::pill(ui, &format!("{n_in} included"), c.good);
            if n_rule > 0 {
                theme::pill(ui, &format!("{n_rule} outside 98.5-101.5 wt.%"), c.bad);
            }
            if n_out > 0 {
                theme::pill(ui, &format!("{n_out} to review"), c.warn).on_hover_text("Included analyses that stand apart from the others of their phase, do not fit its formula or have a cell without a number, and have no Reason / note. Exclude them, or write why they stay; the Outliers and formula list shows every flagged analysis, reviewed or not.");
            }
            let n_std = self.doc.spots.iter().filter(|r| r.phase == qc::STANDARD).count();
            if n_std > 0 {
                theme::pill(ui, &format!("{n_std} standard"), c.slate);
            }
            let mut few: std::collections::BTreeMap<String, usize> = Default::default();
            for r in self.doc.spots.iter().filter(|r| feeds_mean(r)) {
                *few.entry(if r.population.trim().is_empty() { r.phase.clone() } else { format!("{} ({})", r.phase, r.population.trim()) }).or_default() += 1;
            }
            let few: Vec<String> = few.into_iter().filter(|f| f.1 < 5).map(|f| format!("{}: {}", f.0, f.1)).collect();
            if !few.is_empty() {
                ui.label(RichText::new(format!("Too few analyses for an outlier check (fewer than 5): {}.", few.join(", "))).size(13.0).color(c.warn)).on_hover_text("The check compares each analysis with the others of its phase, which needs at least five. Compare these by eye: a mixed spot among them is not flagged.");
            }
            ui.label(RichText::new("The total rule applies to nominally anhydrous minerals only; hydrous, carbonate and melt analyses are never rejected on total.").size(13.0).color(c.weak));
        });

        self.ui_standards(ui);

        // Rows shown: filtered, then sorted.
        let needle = self.filter.trim().to_lowercase();
        let quick = self.quick;
        let mut view: Vec<usize> = (0..n)
            .filter(|&i| {
                let r = &self.doc.spots[i];
                let pass = match quick {
                    1 => r.phase == "Unidentified",
                    2 => ambiguous(r),
                    3 => rule(r) == TotalFlag::OutsideLabRange,
                    4 => flags[i].is_some() || misfit(r),
                    5 => r.include,
                    6 => !r.include,
                    _ => true,
                };
                pass && self.only.as_ref().is_none_or(|o| o.1.contains(&r.spot.id())) && (needle.is_empty()
                    || [r.spot.id(), r.phase.clone(), r.population.clone(), r.spot.comment.clone(), r.reason.clone(), r.hint.first().map(|h| h.0.clone()).unwrap_or_default()]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&needle)))
            })
            .collect();
        // A selected row that a filter hides is dropped from the selection: Exclude must not reach rows that are not shown.
        self.picked.retain(|i| view.contains(i));
        if let Some((key, asc)) = self.sort.clone() {
            let spots = &self.doc.spots;
            let num = |i: usize| -> f64 {
                let r = &spots[i];
                match &key {
                    Key::Use => r.include as u8 as f64,
                    Key::Total => r.spot.total,
                    Key::Outlier => flags[i].map_or(if misfit(r) { 3.5 } else { 0.0 }, |f| f.1.abs()),
                    Key::Mg => formula::mg_number(&r.spot.comp()).unwrap_or(f64::NEG_INFINITY),
                    Key::Oxide(o) => oxide(r, o).unwrap_or(f64::NEG_INFINITY),
                    _ => 0.0,
                }
            };
            let txt = |i: usize| -> String {
                let r = &spots[i];
                match &key {
                    Key::Rule => rule(r).label().to_string(),
                    Key::Suggested => r.hint.first().map(|h| h.0.clone()).unwrap_or_default(),
                    Key::Phase => r.phase.clone(),
                    Key::Population => r.population.clone(),
                    _ => String::new(),
                }
            };
            if key == Key::Spot {
                // R2 before R10.
                view.sort_by_cached_key(|&i| (crate::series::natural(&spots[i].spot.sample), spots[i].spot.no));
                if !asc {
                    view.reverse();
                }
            } else {
              view.sort_by(|&a, &b| {
                let o = match &key {
                    Key::Rule | Key::Suggested | Key::Phase | Key::Population => txt(a).cmp(&txt(b)),
                    _ => num(a).total_cmp(&num(b)),
                };
                if asc { o } else { o.reverse() }
              });
            }
        }

        // Keys for a quick pass through the rows shown, when no field has the keyboard: Up and Down move,
        // Space includes or excludes, A takes the suggestion, N goes to the next analysis to review and
        // I opens its image.
        let mut scroll_to = None;
        if ui.ctx().memory(|m| m.focused().is_none()) && !view.is_empty() {
            let key = |k: egui::Key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
            let at = self.sel.and_then(|s| view.iter().position(|&v| v == s));
            let mut go = None;
            if key(egui::Key::ArrowDown) {
                go = Some(at.map_or(0, |p| (p + 1).min(view.len() - 1)));
            }
            if key(egui::Key::ArrowUp) {
                go = Some(at.map_or(0, |p| p.saturating_sub(1)));
            }
            if key(egui::Key::N) {
                let spots = &self.doc.spots;
                let review = |i: usize| ambiguous(&spots[i]) || spots[i].phase == "Unidentified" || (spots[i].include && spots[i].reason.trim().is_empty() && (flags[i].is_some() || misfit(&spots[i])));
                let from = at.map_or(0, |p| p + 1);
                go = (from..view.len()).chain(0..from).find(|&p| review(view[p]));
                if go.is_none() {
                    self.status = "No analysis to review among the rows shown: none unnamed, ambiguous, or an outlier or formula misfit without Reason / note.".into();
                }
            }
            if let Some(p) = go {
                let i = view[p];
                (self.sel, self.anchor, self.picked) = (Some(i), Some(i), [i].into());
                scroll_to = Some(p);
            }
            let rows: Vec<usize> = if self.picked.is_empty() { self.sel.into_iter().collect() } else { self.picked.iter().copied().collect() };
            if key(egui::Key::Space) && !rows.is_empty() {
                let on = !rows.iter().all(|&i| self.doc.spots[i].include);
                for &i in &rows {
                    let r = &mut self.doc.spots[i];
                    if let Some(m) = put_back(r).filter(|_| on && !r.include) {
                        self.status = m;
                    }
                    r.include = on;
                }
            }
            if key(egui::Key::A) {
                for &i in &rows {
                    if let Some(h) = self.doc.spots[i].hint.first().map(|h| h.0.clone()) {
                        assign(&mut self.doc.spots[i], &h);
                    }
                }
            }
            if key(egui::Key::I) {
                match self.sel.and_then(|i| bse::best(&self.doc.images, &self.doc.spots[i].spot)) {
                    Some(k) => (self.img, self.tab, self.fit) = (k, Tab::Images, true),
                    None => self.status = "The selected analysis is on no image.".into(),
                }
            }
        }

        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.filter).margin(egui::Margin::symmetric(6, 5)).hint_text("Filter: sample, phase, comment, note").desired_width(260.0));
            theme::fit(ui, 210.0);
            crate::theme::combo("quick filter").selected_text(QUICK[self.quick]).width(210.0).show_ui(ui, |ui| {
                for (k, name) in QUICK.iter().enumerate() {
                    crate::theme::pick(ui, &mut self.quick, k, *name);
                }
            });
            let only = self.only.as_ref().map_or(String::new(), |o| format!(": {}", o.0));
            ui.label(RichText::new(format!("showing {} of {n}{only}", view.len())).color(c.weak));
            if (self.only.is_some() || !self.filter.is_empty() || self.quick != 0) && theme::link(ui, "show all").on_hover_text("Clears the filters.").clicked() {
                self.show_rows(0);
            }
            if n_out > 0 && self.quick != 4 && theme::link(ui, format!("show the {n_out} to review")).clicked() {
                self.show_rows(4);
            }
        });
        self.bulk_bar(ui, &theme::keys(if theme::touch(ui) { "Tap a row to select it; swipe sideways for the phase and the oxides." } else { "Click a row to select it; Ctrl-click adds, Shift-click selects a range. Keys: Up/Down move, Space includes or excludes, A takes the suggestion, N goes to the next to review, I opens the image." }));

        let mut oxides: Vec<String> = vec![];
        for r in &self.doc.spots {
            for (k, _) in &r.spot.oxides {
                if !oxides.contains(k) {
                    oxides.push(k.clone());
                }
            }
        }
        let mods = ui.input(|i| i.modifiers);
        // (index into `view`, add to the selection)
        let mut clicked: Option<usize> = None;
        if self.chart_on {
            clicked = self.spot_chart(ui, &view, &oxides).and_then(|i| view.iter().position(|&v| v == i));
        }

        let mut jump = None;
        let (mut resort, mut said) = (None, None);
        let sort = self.sort.clone();
        let App { doc, picked, .. } = self;
        let Doc { spots, images, .. } = doc;
        // The widths bring the whole Phase column into a 1280 px window.
        let fixed: [(&str, Key, f32); 10] = [
            ("Use", Key::Use, 30.0),
            ("Spot and comment", Key::Spot, 240.0),
            ("Total", Key::Total, 52.0),
            ("Total rule", Key::Rule, 114.0),
            ("Outlier / formula", Key::Outlier, 165.0),
            ("Suggested (RockMin ID)", Key::Suggested, 175.0),
            ("Phase", Key::Phase, 172.0),
            ("Population", Key::Population, 85.0),
            ("Reason / note", Key::Use, 155.0),
            ("Mg#", Key::Mg, 55.0),
        ];
        ui.add_space(4.0);
        // Dragging selects and resizes here; it must not pan the table, except under a finger.
        let (narrow, pan) = (theme::narrow(ui), theme::touch(ui));
        egui::ScrollArea::horizontal().drag_to_scroll(pan).show(ui, |ui| {
            // A tint, not a fill: every cell of a selected row must stay readable.
            ui.visuals_mut().selection.bg_fill = c.accent.gamma_multiply(0.22);
            ui.visuals_mut().selection.stroke.color = c.text;
            // Selectable text swallows the click, so a click on a row's text would not select the row.
            ui.style_mut().interaction.selectable_labels = false;
            // No column lines; the resize line shows only under the pointer.
            ui.visuals_mut().widgets.noninteractive.bg_stroke.color = egui::Color32::TRANSPARENT;
            // Room below the rows for the sideways scroll bar, which would otherwise lie on the last row.
            let room = if narrow { 420.0 } else { (ui.available_height() - 14.0).max(120.0) };
            let mut table = TableBuilder::new(ui).striped(true).sense(egui::Sense::click()).cell_layout(egui::Layout::left_to_right(egui::Align::Center)).min_scrolled_height(if narrow { room } else { 120.0 }).max_scroll_height(room).drag_to_scroll(pan);
            if let Some(p) = scroll_to {
                table = table.scroll_to_row(p, Some(egui::Align::Center));
            }
            for (_, _, w) in &fixed {
                table = table.column(Column::initial(*w).resizable(!pan).clip(true));
            }
            for _ in &oxides {
                table = table.column(Column::initial(66.0).resizable(!pan).clip(true));
            }
            let body = table
                .header(28.0, |mut h| {
                    let mut head = |h: &mut egui_extras::TableRow, label: &str, key: Option<Key>| {
                        h.col(|ui| {
                            let arrow = match (&sort, &key) {
                                (Some((k, asc)), Some(key)) if k == key => if *asc { "  ^" } else { "  v" },
                                _ => "",
                            };
                            let text = RichText::new(format!("{label}{arrow}")).font(theme::bold(14.0));
                            match key {
                                Some(key) => {
                                    let tip = if key == Key::Outlier {
                                        "The oxide that sets the analysis apart from the others of its phase, and by how much (modified z-score; beyond 3.5 is an outlier; \"far high\" or \"far low\" is off the scale), \"formula\" when the analysis does not fit the mineral formula of its phase, and \"no number\" when the table held text in an oxide cell. Exclude it, or write in Reason / note why it stays.\nClick to sort; click again to reverse."
                                    } else {
                                        "Click to sort; click again to reverse."
                                    };
                                    if ui.add(egui::Button::new(text).frame(false)).on_hover_text(tip).clicked() {
                                        resort = Some(key);
                                    }
                                }
                                None => {
                                    ui.label(text);
                                }
                            }
                        });
                    };
                    for (k, (label, key, _)) in fixed.iter().enumerate() {
                        head(&mut h, label, (k != 8).then(|| key.clone()));
                    }
                    for o in &oxides {
                        head(&mut h, o, Some(Key::Oxide(o.clone())));
                    }
                })
                .body(|body| {
                    body.rows(32.0, view.len(), |mut row| {
                        let pos = row.index();
                        let i = view[pos];
                        row.set_selected(picked.contains(&i));
                        let r = &mut spots[i];
                        row.col(|ui| {
                            if crate::theme::check(ui, &mut r.include, "").changed() && r.include {
                                said = put_back(r).or(said.take());
                            }
                        });
                        row.col(|ui| {
                            // The button first: a long sample name must not push it out of the column.
                            if let Some(k) = bse::best(images, &r.spot) {
                                if crate::theme::link(ui, "image").on_hover_text(images[k].status(&r.spot).label()).clicked() {
                                    jump = Some((k, i));
                                }
                            }
                            ui.label(r.spot.id()).on_hover_text(format!("{}\n{}\n{}", r.spot.source, r.spot.time, r.spot.comment));
                            ui.weak(&r.spot.comment);
                        });
                        row.col(|ui| {
                            ui.label(format!("{:.2}", r.spot.total));
                        });
                        row.col(|ui| {
                            let flag = qc::total_flag(&r.phase, r.spot.total);
                            // The heading says "Total rule": without "total" the Phase column stays in a 1280 px window.
                            let text = flag.label().trim_start_matches("total ");
                            if flag == TotalFlag::OutsideLabRange {
                                ui.colored_label(ui.visuals().error_fg_color, text);
                            } else {
                                ui.weak(text);
                            }
                        });
                        row.col(|ui| {
                            if let Some((ox, z)) = flags[i] {
                                // A score, not wt.%: said in words, and in words only when it is off the scale.
                                let text = if z.abs() >= 99.0 { format!("{} far {}", NAMES[ox], if z > 0.0 { "high" } else { "low" }) } else { format!("{} {}, z {:.1}", NAMES[ox], if z > 0.0 { "high" } else { "low" }, z.abs()) };
                                ui.label(crate::theme::sci_job(&text, 14.0, ui.visuals().warn_fg_color, false)).on_hover_text(crate::theme::sci(ui, &format!(
                                    "{} is {:.1} robust standard deviations from the median of the other {} analyses (modified z-score; flagged beyond 3.5). Look at the point before deciding.",
                                    NAMES[ox],
                                    z.abs(),
                                    r.phase
                                )));
                            }
                            if let Some(w) = r.spot.unread_note() {
                                ui.colored_label(ui.visuals().warn_fg_color, "no number").on_hover_text(format!("The analysis {w}. Exclude it, or correct the table and open it again."));
                            }
                            if let Some(w) = mb_core::mineral::warning(&r.phase, &r.spot.comp()) {
                                ui.colored_label(ui.visuals().warn_fg_color, "formula").on_hover_text(format!("The analysis {w}."));
                            }
                        });
                        row.col(|ui| match r.hint.first().cloned() {
                            Some((choice, _)) => {
                                let all: Vec<&str> = r.hint.iter().map(|h| h.1.as_str()).collect();
                                // A long name is cut, never the links behind it.
                                let links = if r.phase != choice { 34.0 } else { 0.0 } + if ambiguous(r) { 48.0 } else { 0.0 };
                                let width = (ui.available_width() - links).max(40.0);
                                ui.scope(|ui| {
                                    ui.set_max_width(width);
                                    ui.add(egui::Label::new(crate::with_species(&choice, &r.spot.comp())).truncate()).on_hover_text(all.join("\n\n"));
                                });
                                if r.phase != choice && crate::theme::link(ui, "use").clicked() {
                                    assign(r, &choice);
                                }
                                if ambiguous(r) && crate::theme::link(ui, "glass").clicked() {
                                    assign(r, "Silicate glass/melt");
                                }
                            }
                            None => {
                                ui.weak("no match");
                            }
                        });
                        row.col(|ui| {
                            crate::theme::combo(("phase", i)).selected_text(r.phase.clone()).width(165.0).show_ui(ui, |ui| {
                                for (name, _) in qc::CHOICES {
                                    if crate::theme::item(ui, r.phase == name, name).clicked() {
                                        assign(r, name);
                                    }
                                }
                            });
                        });
                        row.col(|ui| {
                            ui.add(text(&mut r.population, 70.0));
                        });
                        row.col(|ui| {
                            ui.add(text(&mut r.reason, 140.0));
                        });
                        row.col(|ui| {
                            ui.label(formula::mg_number(&r.spot.comp()).map_or(String::new(), |m| format!("{m:.1}")));
                        });
                        for o in &oxides {
                            row.col(|ui| match oxide(r, o) {
                                Some(v) => {
                                    ui.label(format!("{v:.3}"));
                                }
                                None => {
                                    ui.weak("n.a.");
                                }
                            });
                        }
                        if row.response().clicked() {
                            clicked = Some(pos);
                        }
                    });
                });
            // The rows take the finger's swipe and use only its up and down part: its sideways part is for the columns.
            if let Some(r) = ui.ctx().read_response(body.id.with("area")).filter(|r| pan && r.dragged()) {
                ui.scroll_with_delta_animation(egui::vec2(r.drag_delta().x, 0.0), egui::style::ScrollAnimation::none());
            }
            ui.add_space(14.0);
        });
        if let Some(m) = said {
            self.status = m;
        }
        if let Some(key) = resort {
            self.sort = match &self.sort {
                Some((k, true)) if *k == key => Some((key, false)),
                Some((k, false)) if *k == key => None,
                _ => Some((key, true)),
            };
        }
        if let Some(pos) = clicked {
            let i = view[pos];
            let from = self.anchor.and_then(|a| view.iter().position(|&v| v == a));
            match (mods.shift, mods.command, from) {
                (true, _, Some(a)) => self.picked.extend(view[a.min(pos)..=a.max(pos)].iter().copied()),
                (_, true, _) => {
                    if !self.picked.remove(&i) {
                        self.picked.insert(i);
                    }
                }
                _ => self.picked = [i].into(),
            }
            self.anchor = Some(i);
            self.sel = Some(i);
        }
        if let Some((k, i)) = jump {
            (self.img, self.sel, self.tab) = (k, Some(i), Tab::Images);
        }
    }

    /// Scatter of the rows shown, coloured by phase. Returns the analysis clicked.
    fn spot_chart(&mut self, ui: &mut egui::Ui, view: &[usize], oxides: &[String]) -> Option<usize> {
        use egui_plot::{Legend, Plot, PlotPoint, Points};
        let options: Vec<String> = ["Total", "Mg#", "FeOT"].into_iter().map(String::from).chain(oxides.iter().filter(|o| *o != "FeOT").cloned()).collect();
        for (axis, fallback) in [(&mut self.chart_x, "SiO2"), (&mut self.chart_y, "MgO")] {
            if !options.contains(axis) {
                *axis = if options.iter().any(|o| o == fallback) { fallback.into() } else { options[0].clone() };
            }
        }
        let c = theme::pal(ui);
        ui.horizontal_wrapped(|ui| {
            for (label, value) in [("X", &mut self.chart_x), ("Y", &mut self.chart_y)] {
                ui.label(label);
                crate::theme::combo(("chart axis", label)).selected_text(crate::theme::sci(ui, value)).show_ui(ui, |ui| {
                    for o in &options {
                        crate::theme::pick(ui, value, o.clone(), crate::theme::sci(ui, o));
                    }
                });
            }
            ui.label(RichText::new(theme::keys(if theme::touch(ui) { "Rows shown in the table are plotted. Tap a point to select its row." } else { "Rows shown in the table are plotted. Click a point to select its row; drag to pan, Ctrl + scroll to zoom, double-click to reset." })).size(13.0).color(c.weak));
        });
        let spots = &self.doc.spots;
        let unit = |a: &str| if a == "Mg#" { a.to_string() } else { format!("{a} (wt.%)") };
        let xy = |i: usize| Some([axis(&spots[i], &self.chart_x)?, axis(&spots[i], &self.chart_y)?]);
        let colors = phase_colors(spots, ui.visuals().dark_mode);
        let mut export = None;
        let scope = ui.scope(|ui| { ui.visuals_mut().override_text_color = Some(c.weak); Plot::new("spot chart").custom_x_axes(crate::charts::x_axes())
            .height(250.0)
            .legend(Legend::default())
            .x_axis_label(crate::theme::sci_job(&unit(&self.chart_x), 14.0, c.weak, false))
            .y_axis_label(crate::theme::sci_job(&unit(&self.chart_y), 14.0, c.weak, false))
            .x_grid_spacer(egui_plot::uniform_grid_spacer(crate::charts::nice_steps))
            .x_axis_formatter(crate::charts::nice_tick)
            .y_grid_spacer(egui_plot::uniform_grid_spacer(crate::charts::nice_steps))
            .y_axis_formatter(crate::charts::nice_tick)
            .grid_spacing(crate::charts::GRID)
            .allow_scroll(false)
            .allow_drag(!theme::touch(ui))
            .allow_zoom(!theme::touch(ui))
            .show(ui, |pu| {
                for (name, col) in &colors {
                    let pts: Vec<[f64; 2]> = view.iter().filter(|&&i| &spots[i].phase == name).filter_map(|&i| xy(i)).collect();
                    if !pts.is_empty() {
                        pu.points(Points::new(pts).name(name).color(*col).radius(3.5_f32));
                    }
                }
                let sel: Vec<[f64; 2]> = self.picked.iter().filter_map(|&i| xy(i)).collect();
                if !sel.is_empty() {
                    pu.points(Points::new(sel).name("selected").color(c.text).radius(7.0_f32).filled(false));
                }
            }) });
        let resp = scope.inner;
        theme::pan_page(ui, &resp.response);
        let table = || {
            let mut s = vec![["analysis", "phase", "population", "included", &self.chart_x, &self.chart_y].map(String::from).to_vec()];
            for &i in view {
                if let Some(p) = xy(i) {
                    let r = &spots[i];
                    s.push(vec![r.spot.id(), r.phase.clone(), r.population.clone(), if r.include { "yes" } else { "no" }.into(), p[0].to_string(), p[1].to_string()]);
                }
            }
            mb_core::project::csv(s)
        };
        let drawing = || {
            let series = colors
                .iter()
                .enumerate()
                .map(|(k, (name, _))| crate::svg::Series {
                    name: name.clone(),
                    color: if name == "Unidentified" { crate::svg::PALETTE[7] } else { crate::svg::PALETTE[k % 7] },
                    kind: crate::svg::Kind::Marks(3.0, k),
                    pts: view.iter().filter(|&&i| &spots[i].phase == name).filter_map(|&i| xy(i)).collect(),
                })
                .filter(|s| !s.pts.is_empty())
                .collect();
            crate::svg::chart(&[crate::svg::Chart { x: unit(&self.chart_x), y: unit(&self.chart_y), series, ..Default::default() }])
        };
        crate::charts::export_buttons(ui, "analyses_chart", &drawing, Some(&table), &mut export);
        ui.add_space(4.0);
        let hit = resp.response.interact_pointer_pos().filter(|_| resp.response.clicked()).and_then(|at| {
            view.iter()
                .filter_map(|&i| xy(i).map(|p| (i, resp.transform.position_from_point(&PlotPoint::new(p[0], p[1])).distance(at))))
                .filter(|(_, d)| *d < 12.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        });
        if export.is_some() {
            self.export = export;
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn total_iron_is_an_axis_whatever_the_table_calls_it() {
        for (name, want) in [("FeO", 10.0), ("FeOT", 10.0), ("Fe2O3", 8.9981)] {
            let mut r = crate::SpotRow::default();
            r.spot.oxides = vec![("SiO2".into(), 40.0), (name.into(), 10.0)];
            assert!((super::axis(&r, "FeOT").unwrap() - want).abs() < 1e-6, "{name}");
        }
    }

    /// The melt and the usual minerals look the same whatever else is in the charge, and no two phases share a colour.
    #[test]
    fn phase_colours_are_fixed_and_distinct() {
        let of = |n: &[&str], dark| super::colours_of(&n.iter().map(|s| s.to_string()).collect::<Vec<_>>(), dark);
        for dark in [true, false] {
            let a = of(&["Silicate glass/melt", "Olivine"], dark);
            let b = of(&["Quartz", "Olivine", "Olivine rim", "Clinopyroxene", "Orthopyroxene", "Garnet", "Spinel", "Silicate glass/melt"], dark);
            assert_eq!((a[0], a[1]), (b[7], b[1]));
            assert!((0..b.len()).all(|i| !b[..i].contains(&b[i])));
        }
        assert_eq!(of(&["x"; 12], true).len(), 12);
    }
}
