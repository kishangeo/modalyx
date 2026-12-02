//! Modalyx: EPMA spot analyses to phase compositions, phase modes and Fe deficit.
//! One code base for the Windows desktop application and the browser (WebAssembly).
//! The numerical engine lives in `mb-core`; `modalyx run project.json [--mc]`
//! reproduces a saved analysis without the interface.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use eframe::egui;
use mb_core::balance::{Mode, Phase};
use mb_core::charge::Geometry;
use mb_core::comp::{self, Comp, N, NAMES};
use mb_core::jeol::{self, Spot};
use mb_core::project::{self, PhaseEntry, Project, Results};
use mb_core::qc::{self, TotalFlag};
use mb_core::{bse, formula, phaseid};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{channel, Receiver, Sender};

mod theme;
mod viewer;
mod xlsx;

#[derive(Clone, Serialize, Deserialize)]
struct SpotRow {
    spot: Spot,
    /// Assigned phase: one of `qc::CHOICES`. Identification stays with the user.
    phase: String,
    /// Separate population of the same phase (core, rim, zone ...).
    population: String,
    /// Inclusion decision, separate from identity and from the analytical flag.
    include: bool,
    /// Reason for including a flagged analysis or excluding a clean one.
    reason: String,
    /// GEOROC suggestions (choice, evidence); recomputed on load.
    #[serde(skip)]
    hint: Vec<(String, String)>,
}

#[derive(Default, Serialize, Deserialize)]
struct Doc {
    project: Project,
    spots: Vec<SpotRow>,
    /// BSE images of the imported sessions (paths and calibration; pixels stay on disk).
    #[serde(default)]
    images: Vec<bse::Image>,
    /// The user's own verdicts on point-image associations, kept beside the metadata evidence.
    #[serde(default)]
    decisions: Vec<Decision>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Decision {
    spot: String,
    image: String,
    confirmed: bool,
    reason: String,
}

fn hints(s: &Spot) -> Vec<(String, String)> {
    phaseid::suggest(&s.comp())
        .into_iter()
        .map(|h| {
            let d = if h.distance.is_finite() { format!(" (distance {:.2})", h.distance) } else { String::new() };
            (h.choice.to_string(), format!("{}{}: {}", h.choice, d, h.reason))
        })
        .collect()
}

/// Assigning a phase applies the lab total rule to the default inclusion.
fn assign(row: &mut SpotRow, choice: &str) {
    row.phase = choice.to_string();
    row.include = matches!(qc::total_flag(choice, row.spot.total), TotalFlag::InRange | TotalFlag::NoThreshold);
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Spots,
    Images,
    Phases,
    Charge,
    Results,
    About,
}

#[derive(Clone, Copy)]
enum Pick {
    Project,
    Table,
}

struct App {
    doc: Doc,
    tab: Tab,
    results: Option<Results>,
    /// Serialised project the results were computed from: detects stale results.
    ran_on: String,
    status: String,
    /// Image viewer: shown image, selected analysis, zoom, loaded picture.
    img: usize,
    sel: Option<usize>,
    zoom: f32,
    linked_only: bool,
    dark: bool,
    /// Theme the egui style was last built for.
    styled: Option<bool>,
    tex: Option<(String, Result<egui::TextureHandle, String>)>,
    tx: Sender<(Pick, String, String)>,
    rx: Receiver<(Pick, String, String)>,
}

impl Default for App {
    fn default() -> Self {
        let (tx, rx) = channel();
        App {
            doc: Doc::default(),
            tab: Tab::Spots,
            results: None,
            ran_on: String::new(),
            status: "Import a JEOL session or enter compositions directly on the Phases tab.".into(),
            img: 0,
            sel: None,
            zoom: 0.75,
            linked_only: false,
            dark: true,
            styled: None,
            tex: None,
            tx,
            rx,
        }
    }
}

fn save_text(name: &str, text: String) {
    save_bytes(name, text.into_bytes());
}

fn save_bytes(name: &str, text: Vec<u8>) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = rfd::FileDialog::new().set_file_name(name).save_file() {
        let _ = std::fs::write(p, text);
    }
    #[cfg(target_arch = "wasm32")]
    {
        let name = name.to_string();
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(h) = rfd::AsyncFileDialog::new().set_file_name(&name).save_file().await {
                let _ = h.write(&text).await;
            }
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn read_folder(dir: &std::path::Path, out: &mut Vec<Spot>, images: &mut Vec<bse::Image>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let entries: Vec<std::path::PathBuf> = entries.flatten().map(|e| e.path()).collect();
    let text = |p: std::path::PathBuf| std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
    let read = |n: &str| text(dir.join(n));
    // A picture with a JEOL sidecar (.txt) is a calibrated BSE image; .ipr and *_PosInfo.xml refine it.
    for p in entries.iter().filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("txt"))) {
        let Some(pic) = ["bmp", "tif", "tiff", "jpg", "png"].iter().map(|x| p.with_extension(x)).find(|q| q.is_file()) else { continue };
        let Some(mut im) = text(p.clone()).and_then(|t| bse::parse_sidecar(&t, text(p.with_extension("ipr")).as_deref())) else { continue };
        let name = |q: &std::path::Path| q.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        im.name = format!("{}/{}", name(dir), name(&pic));
        im.path = pic.display().to_string();
        let stem = p.file_stem().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(x) = read(&format!("{stem}_PosInfo.xml")) {
            im.links = bse::parse_posinfo(&x);
        }
        images.push(im);
    }
    if let (Some(e), Some(w)) = (read("elem.qnt"), read("wt.qnt")) {
        let mut spots =
            jeol::parse_qnt(&e, &w, read("stg.qnt").as_deref(), read("summary.qnt").as_deref(), &dir.display().to_string());
        let folder = dir.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        for s in &mut spots {
            if s.sample.is_empty() {
                s.sample = folder.clone();
            }
        }
        out.append(&mut spots);
    }
    for p in entries.iter().filter(|p| p.is_dir()) {
        read_folder(p, out, images);
    }
}

fn dv(v: &mut f64) -> egui::DragValue<'_> {
    egui::DragValue::new(v).speed(0.01).range(0.0..=1.0e6).max_decimals(4)
}

fn text(s: &mut String, width: f32) -> egui::TextEdit<'_> {
    // min_size as well: in a Grid column holding only text fields the available width starts at the
    // minimum cell size and a field sized by desired_width alone never grows.
    egui::TextEdit::singleline(s).desired_width(width).min_size(egui::vec2(width, 0.0))
}

impl App {
    fn pick(&self, what: Pick, ctx: &egui::Context) {
        let tx = self.tx.clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = ctx;
            if let Some(p) = rfd::FileDialog::new().pick_file() {
                if let Ok(b) = std::fs::read(&p) {
                    let _ = tx.send((what, p.display().to_string(), String::from_utf8_lossy(&b).into_owned()));
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let ctx = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                if let Some(h) = rfd::AsyncFileDialog::new().pick_file().await {
                    let b = h.read().await;
                    let _ = tx.send((what, h.file_name(), String::from_utf8_lossy(&b).into_owned()));
                    ctx.request_repaint();
                }
            });
        }
    }

    fn add_images(&mut self, new: Vec<bse::Image>) {
        for im in new {
            if !self.doc.images.iter().any(|o| o.path == im.path) {
                self.doc.images.push(im);
            }
        }
        self.doc.images.sort_by(|a, b| a.name.cmp(&b.name));
        self.status += &format!(" {} BSE images with calibration.", self.doc.images.len());
    }

    fn add_spots(&mut self, new: Vec<Spot>) {
        let (mut added, mut dup) = (0, 0);
        for s in new {
            // The same acquisition reached through two paths or exports is one analytical event.
            let seen = self.doc.spots.iter().any(|r| {
                r.spot.group == s.group && r.spot.sample == s.sample && r.spot.no == s.no && (r.spot.total - s.total).abs() < 1e-3
            });
            if seen {
                dup += 1;
                continue;
            }
            let hint = hints(&s);
            self.doc.spots.push(SpotRow {
                spot: s,
                phase: "Unidentified".into(),
                population: String::new(),
                include: false,
                reason: String::new(),
                hint,
            });
            added += 1;
        }
        self.status = format!("Imported {added} analyses; skipped {dup} already present.");
    }

    /// Arithmetic mean of the included analyses of each phase population.
    fn build_means(&mut self) {
        let mut groups: Vec<(String, String, Vec<Comp>, Vec<String>)> = vec![];
        for r in self.doc.spots.iter().filter(|r| r.include && r.phase != "Unidentified") {
            let name = if r.population.trim().is_empty() { r.phase.clone() } else { format!("{} ({})", r.phase, r.population.trim()) };
            let g = match groups.iter().position(|g| g.0 == name) {
                Some(i) => &mut groups[i],
                None => {
                    groups.push((name, r.phase.clone(), vec![], vec![]));
                    groups.last_mut().unwrap()
                }
            };
            g.2.push(r.spot.comp());
            g.3.push(r.spot.id());
        }
        let p = &mut self.doc.project;
        let melt_name = p.melt.and_then(|m| p.phases.get(m)).map(|e| e.phase.name.clone());
        let old = std::mem::take(&mut p.phases);
        // Directly entered compositions are kept; spot-derived entries are rebuilt.
        p.phases = old.iter().filter(|e| e.spots.is_empty()).cloned().collect();
        let n = groups.len();
        for (name, choice, spots, ids) in groups {
            let prev = old.iter().find(|e| e.phase.name == name);
            p.phases.push(PhaseEntry {
                phase: Phase {
                    name,
                    comp: comp::mean(&spots),
                    active: prev.map_or(true, |e| e.phase.active),
                    restore: prev.map_or(true, |e| e.phase.restore),
                    k_override: prev.and_then(|e| e.phase.k_override),
                },
                choice,
                domain: prev.map_or(String::new(), |e| e.domain.clone()),
                sd: comp::sd(&spots),
                spots,
                spot_ids: ids,
            });
        }
        p.melt = melt_name
            .and_then(|m| p.phases.iter().position(|e| e.phase.name == m))
            .or_else(|| p.phases.iter().position(|e| qc::is_melt(&e.choice)));
        self.status = format!("Built {n} phase means from the included analyses. Review them on the Phases tab.");
        self.tab = Tab::Phases;
    }

    fn example(&mut self) {
        // Public synthetic case with a known answer: yields 0.60 and 0.36, Fe deficit 23.26 %.
        let c = |si, mg, fe| comp::from_pairs([("SiO2", si), ("MgO", mg), ("FeOT", fe)]);
        let mut p = Project::default();
        p.meta.run_id = "Synthetic example".into();
        p.charge.materials[0].comp = c(50.4, 32.4, 17.2);
        for (name, choice, comp) in [("Melt", "Silicate glass/melt", c(60.0, 30.0, 10.0)), ("Olivine", "Olivine", c(40.0, 40.0, 20.0))] {
            p.phases.push(PhaseEntry {
                phase: Phase { name: name.into(), comp, active: true, restore: true, k_override: None },
                choice: choice.into(),
                domain: String::new(),
                spots: vec![],
                spot_ids: vec![],
                sd: None,
            });
        }
        p.melt = Some(0);
        p.source = Mode::Wet;
        self.doc = Doc { project: p, ..Default::default() };
        self.results = None;
        self.tab = Tab::Results;
        self.status = "Synthetic example loaded: press Calculate. Expected yields 0.60 and 0.36, Fe deficit 23.26 %.".into();
    }

    fn ui_spots(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            #[cfg(not(target_arch = "wasm32"))]
            if theme::primary(ui, "Import JEOL session folder").on_hover_text("Reads every *_QNT folder below the chosen folder (elem.qnt, wt.qnt, stg.qnt, summary.qnt).").clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    let (mut spots, mut images) = (vec![], vec![]);
                    read_folder(&dir, &mut spots, &mut images);
                    self.add_spots(spots);
                    self.add_images(images);
                }
            }
            if ui.button("Open table (CSV)").on_hover_text("JEOL *_mass.csv or any CSV/TSV whose header row names the oxides.").clicked() {
                self.pick(Pick::Table, ui.ctx());
            }
            if ui.button("Accept suggestions for unassigned").clicked() {
                let mut left = 0;
                for r in self.doc.spots.iter_mut().filter(|r| r.phase == "Unidentified") {
                    // A hydrous mineral with glass as the alternative is ambiguous: leave it for review.
                    if r.hint.len() > 1 && r.hint[1].0 == "Silicate glass/melt" {
                        left += 1;
                    } else if let Some(h) = r.hint.first().map(|h| h.0.clone()) {
                        assign(r, &h);
                    }
                }
                self.status = format!("Suggestions accepted; {left} ambiguous analyses (mineral or glass) left for review.");
            }
            if theme::primary(ui, "Build phase means").clicked() {
                self.build_means();
            }
            if ui.button("Clear analyses").clicked() {
                self.doc.spots.clear();
                self.doc.images.clear();
                self.doc.decisions.clear();
            }
        });
        let n_in = self.doc.spots.iter().filter(|r| r.include).count();
        let n_flag = self.doc.spots.iter().filter(|r| qc::total_flag(&r.phase, r.spot.total) == TotalFlag::OutsideLabRange).count();
        let c = theme::pal(ui);
        if self.doc.spots.is_empty() {
            theme::card(ui, "Start here", |ui| {
                ui.label("Drop a JEOL session folder on this window, or press Import JEOL session folder.");
                ui.label("Every *_QNT folder below it is read, together with its BSE images and point positions.");
                ui.add_space(6.0);
                for (n, t) in [
                    ("1", "Name the phase of each analysis: accept the suggestion or choose from the list."),
                    ("2", "Check the points on the Images page."),
                    ("3", "Build phase means, then describe the charge and calculate."),
                ] {
                    ui.horizontal(|ui| {
                        theme::pill(ui, n, c.accent);
                        ui.label(t);
                    });
                }
                ui.add_space(6.0);
                ui.label(egui::RichText::new("No session at hand? \"Load synthetic example\" in the sidebar shows a finished balance.").color(c.weak));
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            theme::pill(ui, &format!("{} analyses", self.doc.spots.len()), c.blue);
            theme::pill(ui, &format!("{n_in} included"), c.good);
            if n_flag > 0 {
                theme::pill(ui, &format!("{n_flag} outside 98.5-101.5 wt.%"), c.bad);
            }
            ui.label(egui::RichText::new("The total rule applies to nominally anhydrous minerals only; hydrous, carbonate and melt analyses are never rejected on total.").size(12.5).color(c.weak));
        });
        ui.add_space(4.0);
        let mut oxides: Vec<String> = vec![];
        for r in &self.doc.spots {
            for (k, _) in &r.spot.oxides {
                if !oxides.contains(k) {
                    oxides.push(k.clone());
                }
            }
        }
        let mut jump = None;
        // ponytail: plain grid, every row laid out each frame; move to a virtualised table past ~2000 rows.
        egui::ScrollArea::both().show(ui, |ui| {
            theme::card(ui, "", |ui| { egui::Grid::new("spots").striped(true).show(ui, |ui| {
                for h in ["Use", "Spot", "Total", "Total rule", "Suggested (GEOROC)", "Phase", "Population", "Reason / note", "Mg#"] {
                    ui.strong(h);
                }
                for o in &oxides {
                    ui.strong(o);
                }
                ui.end_row();
                let Doc { spots, images, .. } = &mut self.doc;
                for (i, r) in spots.iter_mut().enumerate() {
                    ui.checkbox(&mut r.include, "");
                    ui.horizontal(|ui| {
                        ui.label(r.spot.id()).on_hover_text(format!("{}\n{}\n{}", r.spot.source, r.spot.time, r.spot.comment));
                        if let Some(k) = bse::best(images, &r.spot) {
                            if ui.small_button("image").on_hover_text(images[k].status(&r.spot).label()).clicked() {
                                jump = Some((k, i));
                            }
                        }
                    });
                    ui.label(format!("{:.2}", r.spot.total));
                    let flag = qc::total_flag(&r.phase, r.spot.total);
                    if flag == TotalFlag::OutsideLabRange {
                        ui.colored_label(ui.visuals().error_fg_color, flag.label());
                    } else {
                        ui.weak(flag.label());
                    }
                    ui.horizontal(|ui| match r.hint.first().cloned() {
                        Some((choice, _)) => {
                            let all: Vec<&str> = r.hint.iter().map(|h| h.1.as_str()).collect();
                            ui.label(&choice).on_hover_text(all.join("\n\n"));
                            if r.phase != choice && ui.small_button("use").clicked() {
                                assign(r, &choice);
                            }
                        }
                        None => {
                            ui.weak("no match");
                        }
                    });
                    egui::ComboBox::from_id_salt(("phase", i)).selected_text(r.phase.clone()).width(170.0).show_ui(ui, |ui| {
                        for (name, _) in qc::CHOICES {
                            if ui.selectable_label(r.phase == name, name).clicked() {
                                assign(r, name);
                            }
                        }
                    });
                    ui.add(text(&mut r.population, 70.0));
                    ui.add(text(&mut r.reason, 140.0));
                    ui.label(formula::mg_number(&r.spot.comp()).map_or(String::new(), |m| format!("{m:.1}")));
                    for o in &oxides {
                        match r.spot.oxides.iter().find(|(k, _)| k == o) {
                            Some((_, v)) => ui.label(format!("{v:.3}")),
                            None => ui.weak("n.a."),
                        };
                    }
                    ui.end_row();
                }
            }); });
        });
        if let Some((k, i)) = jump {
            (self.img, self.sel, self.tab) = (k, Some(i), Tab::Images);
        }
    }

    fn ui_phases(&mut self, ui: &mut egui::Ui) {
        let p = &mut self.doc.project;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Add phase (direct entry)").clicked() {
                p.phases.push(PhaseEntry {
                    phase: Phase { name: format!("Phase {}", p.phases.len() + 1), comp: [0.0; N], active: true, restore: true, k_override: None },
                    choice: "Custom phase".into(),
                    domain: String::new(),
                    spots: vec![],
                    spot_ids: vec![],
                    sd: None,
                });
            }
            ui.label("Compositions in wt.%. Enter FeOT as total iron (FeO + 0.89981 x Fe2O3). Leave H2O and CO2 at zero when they were not measured and use the dry basis; a fluid can be entered as its own phase.");
        });
        ui.separator();
        let mut remove = None;
        egui::ScrollArea::both().show(ui, |ui| {
            theme::card(ui, "", |ui| { egui::Grid::new("phases").striped(true).show(ui, |ui| {
                ui.strong("Name");
                for e in &mut p.phases {
                    ui.add(text(&mut e.phase.name, 130.0));
                }
                ui.end_row();
                ui.strong("Type");
                for (j, e) in p.phases.iter_mut().enumerate() {
                    egui::ComboBox::from_id_salt(("choice", j)).selected_text(e.choice.clone()).width(130.0).show_ui(ui, |ui| {
                        for (name, _) in qc::CHOICES {
                            ui.selectable_value(&mut e.choice, name.to_string(), name);
                        }
                    });
                }
                ui.end_row();
                ui.strong("Domain / status").on_hover_text("Layer, reaction zone, relict or quench. Recorded with the result; the whole-charge balance does not use it.");
                for e in &mut p.phases {
                    ui.add(text(&mut e.domain, 130.0));
                }
                ui.end_row();
                ui.strong("In the balance");
                for e in &mut p.phases {
                    ui.checkbox(&mut e.phase.active, "");
                }
                ui.end_row();
                ui.strong("Melt (Fe/Mg reference)");
                for j in 0..p.phases.len() {
                    ui.radio_value(&mut p.melt, Some(j), "");
                }
                ui.end_row();
                ui.strong("Restore Fe");
                for e in &mut p.phases {
                    ui.checkbox(&mut e.phase.restore, "");
                }
                ui.end_row();
                ui.strong("Target k").on_hover_text("Optional override of k = (FeOT/MgO) phase / (FeOT/MgO) melt. Needs an independent justification.");
                for e in &mut p.phases {
                    ui.horizontal(|ui| {
                        let mut on = e.phase.k_override.is_some();
                        if ui.checkbox(&mut on, "").changed() {
                            e.phase.k_override = on.then_some(0.3);
                        }
                        if let Some(k) = &mut e.phase.k_override {
                            ui.add(dv(k));
                        }
                    });
                }
                ui.end_row();
                ui.strong("Analyses (n)");
                for e in &p.phases {
                    ui.label(if e.spots.is_empty() { "entered".to_string() } else { e.spots.len().to_string() })
                        .on_hover_text(e.spot_ids.join(", "));
                }
                ui.end_row();
                for i in 0..N {
                    ui.strong(NAMES[i]);
                    for e in &mut p.phases {
                        let sd = e.sd.map(|s| s[i]);
                        let r = ui.add(dv(&mut e.phase.comp[i]));
                        if let Some(sd) = sd {
                            r.on_hover_text(format!("sample SD {sd:.3} (n = {})", e.spots.len()));
                        }
                    }
                    ui.end_row();
                }
                ui.strong("Total");
                for e in &p.phases {
                    ui.label(format!("{:.2}", comp::total(&e.phase.comp)));
                }
                ui.end_row();
                ui.strong("Formula");
                for e in &p.phases {
                    let s = formula::summary(&e.choice, &e.phase.comp);
                    ui.label(s.split(';').next().unwrap_or("").to_string()).on_hover_text(s);
                }
                ui.end_row();
                ui.label("");
                for j in 0..p.phases.len() {
                    if ui.small_button("Remove").clicked() {
                        remove = Some(j);
                    }
                }
                ui.end_row();
            }); });
        });
        if let Some(j) = remove {
            p.phases.remove(j);
            p.melt = match p.melt {
                Some(m) if m == j => None,
                Some(m) if m > j => Some(m - 1),
                m => m,
            };
        }
    }

    fn ui_charge(&mut self, ui: &mut egui::Ui) {
        let p = &mut self.doc.project;
        egui::ScrollArea::both().show(ui, |ui| {
            theme::card(ui, "Run", |ui| {
            egui::Grid::new("meta").show(ui, |ui| {
                for (label, v) in [
                    ("Run ID", &mut p.meta.run_id),
                    ("Pressure", &mut p.meta.pressure),
                    ("Temperature", &mut p.meta.temperature),
                    ("Duration", &mut p.meta.duration),
                    ("Capsule alloy", &mut p.meta.capsule),
                    ("Inner liner", &mut p.meta.liner),
                    ("Sample-metal contact", &mut p.meta.sample_metal_contact),
                    ("Notes", &mut p.meta.notes),
                ] {
                    ui.label(label);
                    ui.add(text(v, 420.0));
                    ui.end_row();
                }
            });
            ui.label("Capsule material alone does not establish Fe transfer; a capsule assay is the independent test of where a deficit went.");
            });
            ui.add_space(12.0);
            theme::card(ui, "Charge", |ui| {
            ui.horizontal(|ui| {
                ui.label("Geometry");
                egui::ComboBox::from_id_salt("geometry").selected_text(p.charge.geometry.label()).show_ui(ui, |ui| {
                    for g in Geometry::ALL {
                        ui.selectable_value(&mut p.charge.geometry, g, g.label());
                    }
                });
            });
            let nk = p.charge.geometry.n_materials();
            let layers = p.charge.geometry.layers();
            if nk > 1 {
                ui.checkbox(&mut p.charge.loads_known, "Loaded masses were weighed");
                if !p.charge.loads_known {
                    ui.label("Load fractions will be solved from the chemistry together with the phase yields, with the range the data allow.");
                }
            }
            if nk > 1 && p.charge.loads_known {
                egui::Grid::new("layers").show(ui, |ui| {
                    ui.strong("Position (top to bottom)");
                    ui.strong("Material");
                    ui.strong("Loaded mass");
                    ui.end_row();
                    for (l, &k) in layers.iter().enumerate() {
                        ui.label(format!("Layer {}", l + 1));
                        ui.label(p.charge.materials[k].name.clone());
                        ui.add(dv(&mut p.charge.masses[l]));
                        ui.end_row();
                    }
                });
                ui.label("Use weighed masses in one unit. Equal layer thickness does not mean equal mass.");
            }
            });
            ui.add_space(12.0);
            theme::card(ui, "Starting compositions (as loaded, wt.%)", |ui| {
            let nk = p.charge.geometry.n_materials();
            ui.label("Include H2O and CO2 of volatile-bearing starting materials here: wet loads are converted to dry inventories before mixing.");
            let bulk = if p.charge.loads_known || nk == 1 { p.charge.bulk().ok().map(|b| b.0) } else { None };
            let dry = bulk.and_then(|b| comp::dry(&b));
            egui::Grid::new("materials").striped(true).show(ui, |ui| {
                ui.strong("Component");
                for m in p.charge.materials.iter_mut().take(nk) {
                    ui.add(text(&mut m.name, 150.0));
                }
                ui.strong("Whole-charge bulk");
                ui.strong("Bulk, dry basis");
                ui.end_row();
                for i in 0..N {
                    ui.strong(NAMES[i]);
                    for m in p.charge.materials.iter_mut().take(nk) {
                        ui.add(dv(&mut m.comp[i]));
                    }
                    ui.label(bulk.map_or("-".into(), |b| format!("{:.3}", b[i])));
                    ui.label(dry.map_or("-".into(), |b| format!("{:.3}", b[i])));
                    ui.end_row();
                }
                ui.strong("Total");
                for m in p.charge.materials.iter().take(nk) {
                    ui.label(format!("{:.2}", comp::total(&m.comp)));
                }
                ui.label(bulk.map_or("-".into(), |b| format!("{:.2}", comp::total(&b))));
                ui.label(dry.map_or("-".into(), |b| format!("{:.2}", comp::total(&b))));
                ui.end_row();
            });
            });
        });
    }

    fn ui_results(&mut self, ui: &mut egui::Ui) {
        let key = serde_json::to_string(&self.doc.project).unwrap_or_default();
        egui::ScrollArea::both().show(ui, |ui| {
            let p = &mut self.doc.project;
            ui.collapsing("Fit settings", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Basis of the selected-oxide fits:");
                    ui.radio_value(&mut p.spec.selected_dry, true, "Dry");
                    ui.radio_value(&mut p.spec.selected_dry, false, "Wet");
                    ui.label("   Fit used for restoration and Monte Carlo:");
                    egui::ComboBox::from_id_salt("source").selected_text(p.source.label()).show_ui(ui, |ui| {
                        for m in &Mode::ALL[..4] {
                            ui.selectable_value(&mut p.source, *m, m.label());
                        }
                    });
                });
                egui::Grid::new("spec").striped(true).show(ui, |ui| {
                    ui.strong("Component");
                    ui.strong("Full fit");
                    ui.strong("Subset");
                    ui.strong("Scale (wt.%)");
                    ui.end_row();
                    for i in 0..N {
                        ui.label(NAMES[i]);
                        if i == comp::FE {
                            ui.weak("never fitted");
                            ui.weak("never fitted");
                        } else {
                            ui.checkbox(&mut p.spec.full[i], "");
                            ui.checkbox(&mut p.spec.subset[i], "");
                        }
                        ui.add(dv(&mut p.spec.scale[i]));
                        ui.end_row();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Monte Carlo draws");
                    ui.add(egui::DragValue::new(&mut p.draws).range(100..=100000));
                    ui.label("Seed");
                    ui.add(egui::DragValue::new(&mut p.seed));
                    ui.label("Load-fraction tolerance (wt.% RMSE)");
                    ui.add(dv(&mut p.joint_tol));
                    ui.label("CIPW Fe3+/total Fe");
                    ui.add(egui::DragValue::new(&mut p.cipw_fe3).speed(0.01).range(0.0..=1.0));
                });
            });
            ui.horizontal(|ui| {
                let mut run = None;
                if theme::primary(ui, "Calculate").clicked() {
                    run = Some(false);
                }
                if ui.button("Calculate with Monte Carlo").clicked() {
                    run = Some(true);
                }
                if let Some(mc) = run {
                    self.results = Some(project::run(&self.doc.project, mc));
                    self.ran_on = key.clone();
                }
                if let Some(r) = &self.results {
                    if ui.button("Save report (CSV)").clicked() {
                        save_text("mass_balance_report.csv", project::report_csv(&self.doc.project, r));
                    }
                    if ui.button("Save workbook (Excel)").clicked() {
                        match xlsx::workbook(&self.doc, r) {
                            Ok(b) => save_bytes("mass_balance.xlsx", b),
                            Err(e) => self.status = format!("Excel export failed: {e}"),
                        }
                    }
                }
            });
            let Some(r) = &self.results else {
                ui.add_space(8.0);
                theme::card(ui, "No results yet", |ui| {
                    ui.label("Press Calculate once the phases and the starting composition are entered.");
                });
                return;
            };
            if self.ran_on != key {
                ui.colored_label(ui.visuals().warn_fg_color, "Inputs changed since these results were calculated: press Calculate again.");
            }
            ui.add_space(8.0);
            kpis(ui, &self.doc.project, r);
            theme::card(ui, "", |ui| show_results(ui, &self.doc.project, r));
            ui.add_space(8.0);
            for (name, n) in project::melt_norms(&self.doc.project) {
                egui::CollapsingHeader::new(format!("CIPW norm: {name}")).show(ui, |ui| {
                    egui::Grid::new(format!("cipw {name}")).striped(true).show(ui, |ui| {
                        for (k, m) in mb_core::cipw::MINERALS.iter().enumerate().filter(|(k, _)| n.wt[*k] != 0.0) {
                            ui.label(*m);
                            ui.label(format!("{:.2}", n.wt[k]));
                            ui.end_row();
                        }
                        for (l, v) in [("Total", n.total), ("An in plagioclase", n.an), ("Mg# silicates", n.mg_sil), ("Differentiation index", n.di)] {
                            ui.strong(l);
                            ui.label(format!("{v:.2}"));
                            ui.end_row();
                        }
                    });
                });
            }
        });
    }
}

/// Headline numbers of the fit that feeds restoration, and its retained modes as bars.
fn kpis(ui: &mut egui::Ui, p: &Project, r: &Results) {
    let Some(f) = r.fits.iter().find(|(m, _)| *m == p.source).and_then(|(_, f)| f.as_ref().ok()) else { return };
    let c = theme::pal(ui);
    ui.horizontal_wrapped(|ui| {
        theme::kpi(ui, "Apparent Fe deficit", &f.fe_pct.map_or("n/a".into(), |v| format!("{v:.1} %")), &format!("{:.3} g Fe per 100 g initial", f.fe_elem), c.accent);
        theme::kpi(ui, "Sum of yields", &format!("{:.3}", f.sum_y), "1.000 is full recovery", c.teal);
        theme::kpi(ui, "Fit RMSE", &format!("{:.3}", f.rmse), &format!("wt.% over {} fitted oxides", f.n_fit), c.blue);
        let ok = f.status == "Solved; inspect fit";
        theme::kpi(ui, &format!("Fit ({})", p.source.label()), if ok { "Solved" } else { "Check" }, &f.status, if ok { c.good } else { c.warn });
    });
    ui.add_space(8.0);
    theme::card(ui, "Retained phase modes", |ui| {
        let cols = [c.teal, c.blue, c.slate, c.accent, c.good, c.warn];
        for j in 0..f.names.len() {
            theme::bar(ui, &f.names[j], f.modes[j], &format!("{:.1} wt.%", 100.0 * f.modes[j]), cols[j % cols.len()]);
        }
    });
    ui.add_space(8.0);
}

fn show_results(ui: &mut egui::Ui, p: &Project, r: &Results) {
    let err = ui.visuals().error_fg_color;
    if let Err(e) = &r.bulk {
        ui.colored_label(err, e);
    }
    if let Some(j) = &r.joint {
        ui.add_space(14.0);
        theme::section(ui, "Load fractions solved from chemistry");
        match j {
            Err(e) => {
                ui.colored_label(err, e);
            }
            Ok(j) => {
                egui::Grid::new("joint").striped(true).show(ui, |ui| {
                    for h in ["Material", "Best fit (%)", "Feasible range (%)"] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for k in 0..j.s.len() {
                        ui.label(&p.charge.materials[k].name);
                        ui.label(format!("{:.1}", 100.0 * j.s[k]));
                        ui.label(format!("{:.0} - {:.0}", 100.0 * j.range[k].0, 100.0 * j.range[k].1));
                        ui.end_row();
                    }
                });
                for n in &j.notes {
                    ui.label(format!("- {n}"));
                }
            }
        }
    }
    let Some(first) = r.fits.iter().find_map(|(_, f)| f.as_ref().ok()) else {
        for (m, f) in &r.fits {
            if let Err(e) = f {
                ui.colored_label(err, format!("{}: {e}", m.label()));
            }
        }
        return;
    };
    ui.add_space(14.0);
    theme::section(ui, "Comparison of fits");
    ui.label("Yields are g phase per g initial mass and are not forced to sum to one. Retained modes are yields normalised afterwards. The Fe deficit is signed: a negative value is an apparent gain.");
    let cell = |ui: &mut egui::Ui, f: &Result<mb_core::balance::Fit, String>, get: &dyn Fn(&mb_core::balance::Fit) -> String| {
        match f {
            Ok(f) => ui.label(get(f)),
            Err(e) => ui.weak("-").on_hover_text(e),
        };
    };
    egui::Grid::new("summary").striped(true).show(ui, |ui| {
        ui.strong("Quantity");
        for (m, _) in &r.fits {
            ui.strong(m.label());
        }
        ui.end_row();
        let rows: Vec<(&str, Box<dyn Fn(&mb_core::balance::Fit) -> String>)> = vec![
            ("Status", Box::new(|f| f.status.clone())),
            ("Basis", Box::new(|f| if f.dry_basis { "dry".into() } else { "wet".into() })),
            ("Fe deficit (% of initial Fe)", Box::new(|f| f.fe_pct.map_or("undefined".into(), |v| format!("{v:.3}")))),
            ("Fe deficit (g FeO eq. / 100 g)", Box::new(|f| format!("{:.4}", f.fe_d))),
            ("Fe deficit (g Fe / 100 g)", Box::new(|f| format!("{:.4}", f.fe_elem))),
            ("Sum of yields", Box::new(|f| format!("{:.5}", f.sum_y))),
            ("Weighted SS", Box::new(|f| format!("{:.5}", f.wss))),
            ("RMSE (wt.%)", Box::new(|f| format!("{:.5}", f.rmse))),
            ("Fitted oxides / phases", Box::new(|f| format!("{} / {}", f.n_fit, f.names.len()))),
            ("Gram determinant", Box::new(|f| format!("{:.3e}", f.gram_det))),
        ];
        for (label, get) in &rows {
            ui.label(*label);
            for (_, f) in &r.fits {
                cell(ui, f, get.as_ref());
            }
            ui.end_row();
        }
        for j in 0..first.names.len() {
            ui.label(format!("{} mode (wt.%)", first.names[j]));
            for (_, f) in &r.fits {
                cell(ui, f, &|f| format!("{:.3}", 100.0 * f.modes[j]));
            }
            ui.end_row();
        }
        for j in 0..first.names.len() {
            ui.label(format!("{} yield", first.names[j]));
            for (_, f) in &r.fits {
                cell(ui, f, &|f| format!("{:.5}", f.y[j]));
            }
            ui.end_row();
        }
    });
    ui.label("The closed, Fe-included column is a comparator only: it imposes mass closure and so cannot test for a deficit.");
    for (m, f) in &r.fits {
        match f {
            Err(e) => {
                ui.colored_label(err, format!("{}: {e}", m.label()));
            }
            Ok(f) => {
                for n in f.notes.iter().filter(|n| !n.starts_with("Wet basis") || *m == Mode::Wet) {
                    ui.label(format!("- {}: {n}", m.label()));
                }
            }
        }
    }
    ui.collapsing("Oxide residuals (calculated - target; * = fitted)", |ui| {
        egui::Grid::new("resid").striped(true).show(ui, |ui| {
            ui.strong("Oxide");
            for (m, _) in &r.fits {
                ui.strong(m.label());
            }
            ui.end_row();
            for i in 0..N {
                ui.label(NAMES[i]);
                for (_, f) in &r.fits {
                    cell(ui, f, &|f| format!("{:+.4}{}", f.resid[i], if f.fitted[i] { " *" } else { "" }));
                }
                ui.end_row();
            }
        });
    });
    if let Some(x) = &r.restore {
        ui.add_space(14.0);
        theme::section(ui, &format!("Fe restoration from {} (conditional sensitivity model)", p.source.label()));
        match x {
            Err(e) => {
                ui.label(format!("Not run: {e}"));
            }
            Ok(x) => {
                let Some(f) = r.fits.iter().find(|(m, _)| *m == p.source).and_then(|(_, f)| f.as_ref().ok()) else { return };
                ui.label(format!(
                    "{}. Restored melt FeOT/MgO {:.6} (analytic root {:.6}); Fe closure {:.1e}. Non-Fe inventories are held fixed; this is not a recovered equilibrium assemblage.",
                    x.status, x.z, x.z_direct, x.fe_closure
                ));
                egui::Grid::new("restore").striped(true).show(ui, |ui| {
                    for h in ["Phase", "k", "Measured FeOT", "Restored FeOT", "Fe added per old mass", "Measured mode (wt.%)", "Restored mode (wt.%)"] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for j in 0..f.names.len() {
                        ui.label(&f.names[j]);
                        ui.label(format!("{:.4}", x.k[j]));
                        ui.label(format!("{:.3}", f.comps[j][comp::FE]));
                        ui.label(format!("{:.3}", x.comps[j][comp::FE]));
                        ui.label(format!("{:+.3}", x.delta[j]));
                        ui.label(format!("{:.3}", 100.0 * f.modes[j]));
                        ui.label(format!("{:.3}", 100.0 * x.modes[j]));
                        ui.end_row();
                    }
                });
            }
        }
    }
    if let Some(m) = &r.mc {
        ui.add_space(14.0);
        theme::section(ui, "Monte Carlo uncertainty");
        match m {
            Err(e) => {
                ui.colored_label(err, e);
            }
            Ok(m) => {
                ui.label(format!(
                    "{}: seed {}, {} of {} draws feasible, {:.0} % boundary solutions. {}.",
                    m.mode.label(), m.seed, m.feasible, m.attempted, 100.0 * m.boundary, m.verdict
                ));
                egui::Grid::new("mc").striped(true).show(ui, |ui| {
                    for h in ["Quantity", "Median", "68 % interval", "95 % interval"] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    let mut row = |name: String, q: &mb_core::mc::Quant, k: f64| {
                        ui.label(name);
                        ui.label(format!("{:.3}", k * q.median));
                        ui.label(format!("{:.3} to {:.3}", k * q.lo68, k * q.hi68));
                        ui.label(format!("{:.3} to {:.3}", k * q.lo95, k * q.hi95));
                        ui.end_row();
                    };
                    for j in 0..m.names.len() {
                        row(format!("{} mode (wt.%)", m.names[j]), &m.modes[j], 100.0);
                    }
                    row("Sum of yields".into(), &m.sum_y, 1.0);
                    row("Fe deficit (%)".into(), &m.fe_pct, 1.0);
                });
                ui.label("Intervals describe uncertainty in the phase means, not phase heterogeneity.");
                for n in &m.notes {
                    ui.label(format!("- {n}"));
                }
            }
        }
    }
}

fn ui_about(ui: &mut egui::Ui) {
    theme::section(ui, theme::APP_NAME);
    ui.label(format!("Version {}. Author: Kishan Tiwari (kishantiwari@iitkgp.ac.in).", env!("CARGO_PKG_VERSION")));
    ui.separator();
    for line in [
        "Conserved-oxide fit: B_i = sum_j y_j C_ij on the selected non-Fe components, y_j >= 0, minimising sum_i ((calc_i - B_i) / a_i)^2. The sum of yields is not constrained when a deficit is estimated.",
        "Apparent Fe deficit: D = B_FeOT - sum_j y_j C_FeOT,j; percent = 100 D / B_FeOT; elemental Fe = D x 55.845 / 71.844.",
        "Dry_MB normalises all 12 dry rows to 100 before excluding Fe. Selected_norm closes the chosen subset to 100, solves q >= 0 with sum(q) = 1 and converts y_j = q_j S_B / S_j.",
        "Fe restoration: k_j = (FeOT/MgO)_j / (FeOT/MgO)_melt, R_j = k_j z MgO_j, solve sum_j y_j R_j = B_FeOT by 60 bisections; non-Fe inventories stay fixed.",
        "Layered and sandwich charges: the whole-charge bulk sums weighed component masses before normalising. Unknown load fractions are solved jointly with the yields and reported with their feasible range.",
        "Phase suggestions compare each analysis with percentile bands from the GEOROC mineral compilation prepared for RockMin ID, plus a cation-sum check. Cite GEOROC (DIGIS, Georg-August-Universitaet Goettingen) and the original publications.",
        "Total rule: nominally anhydrous minerals 98.5-101.5 wt.% inclusive on the as-reported total. No total threshold for hydrous or carbonate minerals, melts and fluids.",
        "Sources: Albarede & Provost (1977); Bryan, Finger & Chayes (1969); Prissel, Olive & Krawczynski (2023); Ratajeski & Sisson (1999).",
    ] {
        ui.label(format!("- {line}"));
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok((what, name, body)) = self.rx.try_recv() {
            match what {
                Pick::Table => self.add_spots(jeol::parse_table(&body, &name)),
                Pick::Project => match serde_json::from_str::<Doc>(&body) {
                    Ok(mut doc) => {
                        for r in &mut doc.spots {
                            r.hint = hints(&r.spot);
                        }
                        self.doc = doc;
                        self.results = None;
                        self.status = format!("Opened {name}.");
                    }
                    Err(e) => self.status = format!("{name} is not a project file: {e}"),
                },
            }
        }
        if self.styled != Some(self.dark) {
            theme::apply(ctx, self.dark);
            self.styled = Some(self.dark);
        }
        // A session folder, a project or a table dropped on the window is opened.
        #[cfg(not(target_arch = "wasm32"))]
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            let Some(path) = f.path else { continue };
            if path.is_dir() {
                let (mut spots, mut images) = (vec![], vec![]);
                read_folder(&path, &mut spots, &mut images);
                self.add_spots(spots);
                self.add_images(images);
                self.tab = Tab::Spots;
            } else if let Ok(b) = std::fs::read(&path) {
                let kind = if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")) { Pick::Project } else { Pick::Table };
                let _ = self.tx.send((kind, path.display().to_string(), String::from_utf8_lossy(&b).into_owned()));
            }
        }
        let c = theme::palette(self.dark);
        let small = |t: &str| egui::RichText::new(t).size(11.0).color(c.weak);
        egui::SidePanel::left("nav").exact_width(236.0).resizable(false).frame(egui::Frame::new().fill(c.panel).inner_margin(egui::Margin::same(14))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
                theme::logo(ui.painter(), rect.center(), 15.0, self.dark);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.heading(theme::APP_NAME);
                    ui.label(egui::RichText::new(theme::TAGLINE).size(12.0).color(c.weak));
                });
            });
            ui.add_space(18.0);
            ui.label(small("WORKFLOW"));
            let included = self.doc.spots.iter().filter(|r| r.include).count();
            let fe = self
                .results
                .as_ref()
                .and_then(|r| r.fits.iter().find(|(m, _)| *m == self.doc.project.source))
                .and_then(|(_, f)| f.as_ref().ok())
                .and_then(|f| f.fe_pct)
                .map_or(String::new(), |v| format!("Fe {v:.1} %"));
            let count = |n: usize| if n == 0 { String::new() } else { n.to_string() };
            for (t, badge, label, note) in [
                (Tab::Spots, "1", "Analyses", if self.doc.spots.is_empty() { String::new() } else { format!("{included}/{}", self.doc.spots.len()) }),
                (Tab::Images, "2", "Images", count(self.doc.images.len())),
                (Tab::Phases, "3", "Phases", count(self.doc.project.phases.len())),
                (Tab::Charge, "4", "Charge", String::new()),
                (Tab::Results, "5", "Mass balance", fe),
            ] {
                if theme::nav(ui, self.tab == t, badge, label, &note) {
                    self.tab = t;
                }
            }
            ui.add_space(12.0);
            ui.label(small("REFERENCE"));
            if theme::nav(ui, self.tab == Tab::About, "i", "Methods", "") {
                self.tab = Tab::About;
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                let wide = |ui: &mut egui::Ui, t: &str| ui.add_sized([ui.available_width(), 30.0], egui::Button::new(t)).clicked();
                if wide(ui, if self.dark { "Light theme" } else { "Dark theme" }) {
                    self.dark = !self.dark;
                }
                if wide(ui, "Load synthetic example") {
                    self.example();
                }
                if wide(ui, "Save project") {
                    save_text("project.json", serde_json::to_string_pretty(&self.doc).unwrap_or_default());
                }
                if wide(ui, "Open project") {
                    self.pick(Pick::Project, ctx);
                }
                ui.label(small("PROJECT"));
            });
        });
        egui::TopBottomPanel::bottom("status")
            .frame(egui::Frame::new().fill(c.panel).inner_margin(egui::Margin::symmetric(18, 6)))
            .show(ctx, |ui| ui.label(egui::RichText::new(&self.status).size(12.5).color(c.weak)));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(c.bg).inner_margin(egui::Margin::same(22))).show(ctx, |ui| {
            let (title, sub) = match self.tab {
                Tab::Spots => ("Analyses", "Import the EPMA session, name each spot's phase and choose which analyses feed the phase means."),
                Tab::Images => ("Images", "See where every analysis sits on the BSE images, and what ties it to each image."),
                Tab::Phases => ("Phases", "Review the approved phase compositions, mark the melt and choose what enters the balance."),
                Tab::Charge => ("Charge and starting materials", "Describe the run, the layering and the compositions that were loaded."),
                Tab::Results => ("Mass balance", "Phase proportions, the apparent Fe deficit, Fe restoration and the CIPW norm of the melt."),
                Tab::About => ("Methods", "What is calculated, and from which sources."),
            };
            ui.label(egui::RichText::new(title).font(theme::bold(24.0)));
            ui.label(egui::RichText::new(sub).color(c.weak));
            ui.add_space(12.0);
            match self.tab {
                Tab::Spots => self.ui_spots(ui),
                Tab::Images => self.ui_images(ui),
                Tab::Phases => self.ui_phases(ui),
                Tab::Charge => self.ui_charge(ui),
                Tab::Results => self.ui_results(ui),
                Tab::About => theme::card(ui, "", ui_about),
            }
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "run" {
        let body = std::fs::read_to_string(&args[2]).unwrap_or_else(|e| panic!("cannot read {}: {e}", args[2]));
        let doc: Doc = serde_json::from_str(&body).unwrap_or_else(|e| panic!("{} is not a project file: {e}", args[2]));
        let r = project::run(&doc.project, args.iter().any(|a| a == "--mc"));
        // `--xlsx out.xlsx` writes the Excel workbook as well.
        if let Some(out) = args.iter().position(|a| a == "--xlsx").and_then(|i| args.get(i + 1)) {
            let bytes = xlsx::workbook(&doc, &r).unwrap_or_else(|e| panic!("Excel export failed: {e}"));
            std::fs::write(out, bytes).unwrap_or_else(|e| panic!("cannot write {out}: {e}"));
        }
        print!("{}", project::report_csv(&doc.project, &r));
        return Ok(());
    }
    if args.len() >= 3 && args[1] == "import" {
        // Batch listing of a session folder with the GEOROC suggestion and total rule per analysis.
        let (mut spots, mut images) = (vec![], vec![]);
        read_folder(std::path::Path::new(&args[2]), &mut spots, &mut images);
        eprintln!("{} BSE images with calibration", images.len());
        // `--xlsx out.xlsx`: accept the first suggestion of every analysis, build phase means, write the workbook.
        if let Some(out) = args.iter().position(|a| a == "--xlsx").and_then(|i| args.get(i + 1)) {
            let mut app = App::default();
            app.add_spots(spots.clone());
            app.add_images(images);
            for r in &mut app.doc.spots {
                if let Some(h) = r.hint.first().map(|h| h.0.clone()) {
                    assign(r, &h);
                }
            }
            app.build_means();
            let bytes = xlsx::workbook(&app.doc, &project::run(&app.doc.project, false)).unwrap_or_else(|e| panic!("Excel export failed: {e}"));
            std::fs::write(out, bytes).unwrap_or_else(|e| panic!("cannot write {out}: {e}"));
        }
        println!("sample,no,total,suggested,total_rule,mg_number,evidence");
        for s in &spots {
            let h = hints(s);
            let (choice, why) = h.first().cloned().unwrap_or_default();
            println!(
                "{},{},{:.3},{},{},{},\"{}\"",
                s.sample,
                s.no,
                s.total,
                choice,
                qc::total_flag(&choice, s.total).label(),
                formula::mg_number(&s.comp()).map_or(String::new(), |m| format!("{m:.1}")),
                why
            );
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 760.0])
            .with_min_inner_size([980.0, 600.0])
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default()),
        ..Default::default()
    };
    // `modalyx project.json` opens the project with its results calculated.
    let mut app = App::default();
    if let Some(doc) = args.get(1).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|b| serde_json::from_str::<Doc>(&b).ok()) {
        app.results = Some(project::run(&doc.project, false));
        app.ran_on = serde_json::to_string(&doc.project).unwrap_or_default();
        app.doc = doc;
        app.tab = Tab::Results;
        app.status = format!("Opened {}.", args[1]);
    }
    // `modalyx <session folder>` (or a folder dropped on the exe) imports it.
    if let Some(dir) = args.get(1).map(std::path::Path::new).filter(|p| p.is_dir()) {
        let (mut spots, mut images) = (vec![], vec![]);
        read_folder(dir, &mut spots, &mut images);
        app.add_spots(spots);
        app.add_images(images);
        // `modalyx <session folder> --images` starts on the image viewer.
        if args.iter().any(|a| a == "--images") {
            app.tab = Tab::Images;
        }
    }
    eframe::run_native(theme::APP_NAME, options, Box::new(|cc| {
        theme::fonts(&cc.egui_ctx);
        Ok(Box::new(app))
    }))
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;
    wasm_bindgen_futures::spawn_local(async {
        let canvas = eframe::web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("the_canvas_id"))
            .expect("canvas element")
            .dyn_into::<eframe::web_sys::HtmlCanvasElement>()
            .expect("canvas element");
        eframe::WebRunner::new()
            .start(canvas, eframe::WebOptions::default(), Box::new(|cc| {
                theme::fonts(&cc.egui_ctx);
                Ok(Box::new(App::default()))
            }))
            .await
            .expect("failed to start");
    });
}
