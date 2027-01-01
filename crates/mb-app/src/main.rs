//! Modalyx: EPMA spot analyses to phase compositions, phase modes and Fe deficit.
//! One code base for the Windows desktop application and the browser (WebAssembly).
//! The numerical engine lives in `mb-core`; `modalyx run project.json [--mc]`
//! reproduces a saved analysis without the interface.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

// No console window behind the application when it is started from the Start menu.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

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

mod charts;
#[cfg(not(target_arch = "wasm32"))]
mod cli;
mod copy;
mod diagrams;
mod io;
use io::*;
mod manual;
#[cfg(not(target_arch = "wasm32"))]
mod rescue;
mod series;
mod spots;
mod svg;
mod standards;
mod theme;
#[cfg(not(target_arch = "wasm32"))]
mod update;
mod viewer;
#[cfg(target_arch = "wasm32")]
mod web;
mod xlsx;

#[derive(Clone, Default, Serialize, Deserialize)]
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
    /// RockMin ID suggestions (choice, evidence); recomputed on load.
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
    /// Distances measured on the images, up to three per image.
    #[serde(default)]
    rulers: Vec<Ruler>,
    /// Beam diameter (um) of the analyses whose files do not give one; 0 when unknown.
    #[serde(default)]
    beam_um: f64,
    /// Reference compositions of the secondary standards among the analyses.
    #[serde(default)]
    standards: Vec<standards::Standard>,
}

/// A table read from a file and waiting for the user's go-ahead: what was found in which column.
struct Preview {
    name: String,
    spots: Vec<Spot>,
    /// (column header, what it is read as; empty when the column is ignored)
    cols: Vec<(String, String)>,
}

/// A measured distance: the image (by name) and its two ends in picture pixels.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Ruler {
    image: String,
    a: [f32; 2],
    b: [f32; 2],
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Decision {
    spot: String,
    image: String,
    confirmed: bool,
    reason: String,
}

/// A scale of 0 once took an oxide out of the fit while its box stayed ticked: now the box says it.
fn mend(p: &mut Project) {
    let spec = &mut p.spec;
    for i in 0..N {
        if !(spec.scale[i] > 0.0) {
            (spec.full[i], spec.subset[i], spec.scale[i]) = (false, false, 1.0);
        }
    }
    for x in spec.extra.iter_mut().filter(|x| !(x.scale > 0.0)) {
        (x.fit, x.scale) = (false, 1.0);
    }
}

/// Suggestions are not stored in the project: work them out again after loading one.
fn rehint(doc: &mut Doc) {
    mend(&mut doc.project);
    for r in &mut doc.spots {
        // A total that was no number, from a version that saved it as nothing.
        if r.spot.total == 0.0 {
            r.spot.total = r.spot.oxides.iter().map(|o| o.1).sum();
        }
        r.hint = hints(&r.spot);
        // Projects saved before the beam diameter was read get it from the session folder, where that is still there.
        #[cfg(not(target_arch = "wasm32"))]
        if r.spot.beam_um.is_none() && r.spot.sample.ends_with("_QNT") {
            let f = std::path::Path::new(&r.spot.source).join(format!("Pos_{:04}", r.spot.no)).join("data001.cnd");
            r.spot.beam_um = std::fs::read(f).ok().and_then(|b| jeol::beam_diameter(&String::from_utf8_lossy(&b)));
        }
    }
    // Projects saved before 0.4.2 took the scan rotation from the .ipr, which writes it with the opposite sign.
    #[cfg(not(target_arch = "wasm32"))]
    for im in &mut doc.images {
        if let Some(r) = std::fs::read(std::path::Path::new(&im.path).with_extension("txt")).ok().and_then(|b| bse::sidecar_rotation(&String::from_utf8_lossy(&b))) {
            im.rotation = r;
        }
    }
    settle(doc);
}

/// Frames saved twice share their point lists, and a recorded rotation that was not applied is found (see `bse::settle`).
fn settle(doc: &mut Doc) {
    let spots: Vec<&Spot> = doc.spots.iter().map(|r| &r.spot).collect();
    bse::settle(&mut doc.images, &spots);
}

fn hints(s: &Spot) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = phaseid::suggest(&s.comp())
        .into_iter()
        .map(|h| {
            let d = if h.distance.is_finite() { format!(" (distance {:.2})", h.distance) } else { String::new() };
            (h.choice.to_string(), format!("{}{}: {}", h.choice, d, h.reason))
        })
        .collect();
    // A phase named in the point's comment comes first: the operator saw the texture.
    if let Some(c) = phaseid::from_comment(&s.comment).map(|c| if c == "Mg-Al spinel" { phaseid::spinel_of(&s.comp()).unwrap_or(c) } else { c }) {
        let why = match out.iter().position(|h| h.0 == c) {
            Some(k) => format!("{c}: named in the point's comment \"{}\"; the chemistry agrees. {}", s.comment, out.remove(k).1),
            None => format!("{c}: named in the point's comment \"{}\"; the chemistry does not point to it, so check the point", s.comment),
        };
        out.insert(0, (c.to_string(), why));
    } else if let Some(k) = phaseid::from_comment(&s.sample).and_then(|c| out.iter().position(|h| h.0 == c)).filter(|k| *k > 0) {
        // The name of the point set ("R12 melt", "cpx rim") decides between the phases the chemistry allows.
        let (c, why) = out.remove(k);
        out.insert(0, (c.clone(), format!("{c}: named in the sample name \"{}\", and the chemistry allows it. {why}", s.sample)));
    }
    out
}

/// "Clinopyroxene: diopside": the group, which the phase means are built on, with the mineral of this composition.
pub(crate) fn with_species(choice: &str, c: &comp::Comp) -> String {
    match mb_core::mineral::species(choice, c) {
        Some(s) if !choice.eq_ignore_ascii_case(s) => format!("{choice}: {s}"),
        _ => choice.to_string(),
    }
}

/// Assigning a phase applies the lab total rule to the default inclusion.
fn assign(row: &mut SpotRow, choice: &str) {
    row.phase = choice.to_string();
    // A standard is never part of a phase mean.
    row.include = choice != qc::STANDARD && matches!(qc::total_flag(choice, row.spot.total), TotalFlag::InRange | TotalFlag::NoThreshold);
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Spots,
    Images,
    Phases,
    Charge,
    Results,
    Series,
    Manual,
    About,
}

/// An action that replaces or closes the project, held back while there are unsaved changes.
#[derive(Clone, PartialEq)]
enum Pending {
    Close,
    /// Closing with runs in the series that are in no file.
    CloseSeries,
    Open,
    Example,
    Demo,
    New,
    /// Index into the recent files.
    Recent(usize),
    /// A project file dropped on the window: its name and content.
    Dropped(String, Vec<u8>),
}

#[derive(Clone, Copy)]
enum Pick {
    Project,
    Table,
    Series,
    /// One file of a session folder chosen in the browser; an empty name ends the folder.
    #[cfg(target_arch = "wasm32")]
    Folder,
}

/// A Copy button with the format beside it (Markdown, LaTeX, or tab-separated for Excel and Word);
/// the format chosen stays for every Copy button. True when the button was clicked.
fn copy_button(ui: &mut egui::Ui, fmt: &mut usize, label: &str, hover: &str) -> bool {
    let clicked = ui.button(label).on_hover_text(format!("{hover} Excel, Word: tab-separated; in Word, select the pasted lines and choose Insert, Table, Convert Text to Table.")).clicked();
    theme::fit(ui, 150.0);
    theme::combo(label).selected_text(copy::FORMATS[*fmt]).show_ui(ui, |ui| {
        for (k, f) in copy::FORMATS.iter().enumerate() {
            theme::pick(ui, fmt, k, *f);
        }
    });
    clicked
}

/// Every keyboard shortcut, for the ? list; the manual's table says the same.
const KEYS: [(&str, &str); 15] = [
    ("Ctrl+S", "Save the project"),
    ("Ctrl+Shift+S", "Save as"),
    ("Ctrl+O", "Open a project"),
    ("Ctrl+V", "Analyses: paste a table copied from a spreadsheet"),
    ("Ctrl++, Ctrl+-, Ctrl+0", "Larger, smaller or usual size of the whole interface"),
    ("Ctrl+Z", "Undo"),
    ("Ctrl+Y, Ctrl+Shift+Z", "Redo"),
    ("Ctrl+Enter", "Calculate and open the Mass balance page"),
    ("Ctrl+1 to Ctrl+6", "Analyses, Images, Phases, Charge, Mass balance, Run series"),
    ("F1", "Open the manual"),
    ("?", "This list"),
    ("Up, Down", "Analyses: select the row above or below"),
    ("Space, A, N, I", "Analyses: include or exclude, take the suggestion, next to review, open the image"),
    ("N, P", "Images: next or previous analysis to check"),
    ("Delete", "Images: remove the selected point, or the lasso selection"),
];

struct App {
    doc: Doc,
    tab: Tab,
    /// The keyboard shortcut list, opened with ? or from the status bar.
    keys_help: bool,
    /// Format of the Copy buttons (index into `copy::FORMATS`), kept while the window is open.
    copy_fmt: usize,
    results: Option<Results>,
    /// Serialised project the results were computed from: detects stale results.
    ran_on: String,
    status: String,
    /// Image viewer: shown image, selected analysis, zoom, loaded picture.
    img: usize,
    sel: Option<usize>,
    zoom: f32,
    /// Image viewer: pixels of the picture file per pixel shown, above 1 for one too large for the graphics card.
    shrunk: f32,
    /// Image viewer: fit the picture to the page on the next frame.
    fit: bool,
    linked_only: bool,
    /// Image points coloured by assigned phase instead of by how they were placed.
    by_phase: bool,
    baseline: Option<Baseline>,
    dark: bool,
    /// Theme, zoom and window size as they are now, written at the end for the next start.
    #[cfg(not(target_arch = "wasm32"))]
    look: theme::Look,
    /// Theme the egui style was last built for.
    styled: Option<bool>,
    tex: Option<(String, Result<egui::TextureHandle, String>)>,
    /// Manual: section shown and decoded screenshots.
    manual: usize,
    /// Words typed into the search box of the manual.
    manual_find: String,
    shots: std::collections::HashMap<&'static str, egui::TextureHandle>,
    /// Analyses page: text and quick filter, sort column, selected rows, last row clicked, chart.
    filter: String,
    quick: usize,
    /// Only the analyses with these ids, and what they are: set from a phase mean.
    only: Option<(String, std::collections::BTreeSet<String>)>,
    sort: Option<(spots::Key, bool)>,
    picked: std::collections::BTreeSet<usize>,
    anchor: Option<usize>,
    bulk_pop: String,
    bulk_note: String,
    chart_on: bool,
    /// Clear analyses was pressed and waits for its confirmation.
    ask_clear: bool,
    /// Build phase means was pressed while included outliers have no note.
    ask_build: bool,
    chart_x: String,
    chart_y: String,
    /// Phases of the Monte Carlo scatter.
    pair: (usize, usize),
    /// Image viewer: brightness (grey levels added), contrast (factor) and the picture's own pixels.
    bright: f32,
    contrast: f32,
    pix: Option<([usize; 2], Vec<u8>)>,
    /// The last photo check: image path, its points (as set, and with the other rotation) and the two results.
    photo: Option<(String, [Vec<[f64; 4]>; 2], [Option<(usize, f64)>; 2])>,
    /// The project as last saved or opened, to detect unsaved changes; checked about once a second.
    saved: String,
    /// The project as handed to the browser for a download that is not confirmed yet.
    #[cfg(target_arch = "wasm32")]
    saving: String,
    dirty: bool,
    checked: f64,
    /// Earlier and undone states of the project, and the state they are measured against. Each has the number of the
    /// project it belongs to: Undo also goes back over the opening of another one.
    undo: Vec<(usize, String)>,
    redo: Vec<(usize, String)>,
    last: (usize, String),
    /// The number of the open project, and `path` and `saved` of every project that was open before.
    project: usize,
    files: Vec<(Option<String>, String)>,
    /// Recalculate on the Mass balance page whenever the inputs change.
    auto: bool,
    confirm: Option<Pending>,
    /// Tables read and shown for a check of their columns before they are imported.
    preview: Vec<Preview>,
    quit: bool,
    /// File the project was opened from or last saved to, the files used lately, and the window title shown.
    path: Option<String>,
    recent: Vec<String>,
    title: String,
    /// Image viewer tool (0 pick, 1 ruler, 2 lasso) and the lasso outline, in image pixels.
    tool: u8,
    lasso: Vec<egui::Vec2>,
    /// Chart or picture export asked for this frame.
    export: Option<charts::Export>,
    /// Oxide whose phase contributions are shown under the residual chart.
    drill: Option<String>,
    /// Run series: the projects compared, and the chart axes.
    series: Vec<series::Run>,
    /// The runs last taken away, each with its place in the table, until they are brought back.
    cleared: Vec<(usize, series::Run)>,
    series_x: usize,
    /// The x axis of the Run series charts runs from high to low.
    series_rev: bool,
    series_y: usize,
    tx: Sender<(Pick, String, Vec<u8>)>,
    rx: Receiver<(Pick, String, Vec<u8>)>,
    /// In a narrow window: the sidebar menu is open over the page.
    menu: bool,
    /// Text pasted into "Paste a composition" on the Charge page.
    paste: String,
    /// Files of a session folder still arriving from the browser.
    #[cfg(target_arch = "wasm32")]
    folder: Vec<(String, Vec<u8>)>,
    /// The unsaved project as last copied to the browser's storage (`keep`) or, on the desktop, beside the recent files (`rescue`).
    kept: String,
    #[cfg(not(target_arch = "wasm32"))]
    copy: Option<rescue::Copy>,
}

impl Default for App {
    fn default() -> Self {
        let (tx, rx) = channel();
        App {
            doc: Doc::default(),
            tab: Tab::Spots,
            keys_help: false,
            copy_fmt: 2,
            results: None,
            ran_on: String::new(),
            status: "Import a JEOL session, open a table of analyses (CSV or Excel, any microprobe), or enter compositions directly on the Phases page.".into(),
            img: 0,
            sel: None,
            zoom: 0.75,
            shrunk: 1.0,
            fit: true,
            linked_only: true,
            by_phase: false,
            baseline: None,
            dark: true,
            #[cfg(not(target_arch = "wasm32"))]
            look: Default::default(),
            styled: None,
            tex: None,
            manual: 0,
            manual_find: String::new(),
            shots: Default::default(),
            filter: String::new(),
            quick: 0,
            only: None,
            sort: None,
            picked: Default::default(),
            anchor: None,
            bulk_pop: String::new(),
            bulk_note: String::new(),
            chart_on: false,
            ask_clear: false,
            ask_build: false,
            chart_x: String::new(),
            chart_y: String::new(),
            pair: (0, 1),
            bright: 0.0,
            contrast: 1.0,
            pix: None,
            photo: None,
            saved: serde_json::to_string(&Doc::default()).unwrap_or_default(),
            #[cfg(target_arch = "wasm32")]
            saving: String::new(),
            dirty: false,
            checked: 0.0,
            undo: vec![],
            redo: vec![],
            last: Default::default(),
            project: 0,
            files: vec![Default::default()],
            auto: false,
            confirm: None,
            preview: vec![],
            menu: false,
            paste: String::new(),
            #[cfg(target_arch = "wasm32")]
            folder: vec![],
            kept: String::new(),
            #[cfg(not(target_arch = "wasm32"))]
            copy: None,
            quit: false,
            path: None,
            recent: vec![],
            title: theme::APP_NAME.into(),
            tool: 0,
            lasso: vec![],
            export: None,
            drill: None,
            series: vec![],
            cleared: vec![],
            series_x: 0,
            series_rev: false,
            series_y: 0,
            tx,
            rx,
        }
    }
}

/// What to do when the project has no phase yet: shown where the phases are missed.
const NO_PHASES: &str = "There are no phases yet. Name the phases of the analyses and press Build phase means on the Analyses page, or add a phase by direct entry on the Phases page.";

/// Extension of a project file. The content is JSON, and a .json project opens just the same;
/// the installer makes Windows open .modalyx files with this program.
const PROJECT_EXT: &str = "modalyx";

/// One width for every number box, so columns of values line up.
const NUM: [f32; 2] = [76.0, 26.0]; // wide enough for 10.4875, so every box of a column has one width

fn dv(v: &mut f64) -> egui::DragValue<'_> {
    theme::drag(v, 0.0..=1.0e6).speed(0.01).max_decimals(4)
}

/// The scale of an oxide is a divisor, so never 0: the tick takes an oxide out of the fit.
fn scale(v: &mut f64) -> egui::DragValue<'_> {
    theme::drag(v, 1.0e-4..=1.0e6).speed(0.01).max_decimals(4)
}

fn text(s: &mut String, width: f32) -> egui::TextEdit<'_> {
    // min_size as well: in a Grid column holding only text fields the available width starts at the
    // minimum cell size and a field sized by desired_width alone never grows.
    egui::TextEdit::singleline(s).margin(egui::Margin::symmetric(6, 5)).desired_width(width).min_size(egui::vec2(width, 0.0))
}

impl App {
    fn snapshot(&self) -> String {
        serde_json::to_string(&self.doc).unwrap_or_default()
    }

    /// Note the project state: sets the unsaved flag and records an undo step when it changed.
    /// While a box is being typed in (`typing`) the step waits, so that Undo never stops at a half-typed number.
    fn track(&mut self, typing: bool) {
        let snap = self.snapshot();
        self.dirty = snap != self.saved;
        #[cfg(target_arch = "wasm32")]
        {
            web::UNSAVED.store(self.dirty, std::sync::atomic::Ordering::Relaxed);
            // Browser storage is written when the project changes and cleared once, when it is saved.
            // Compared with the stored copy, not with the last step: Undo changes the project too.
            if self.dirty && snap != self.kept {
                web::keep(Some(&snap));
                self.kept = snap.clone();
            } else if !self.dirty && !self.kept.is_empty() {
                web::keep(None);
                self.kept.clear();
            }
        }
        #[cfg(all(not(target_arch = "wasm32"), not(test)))]
        if self.dirty && snap != self.kept {
            if self.copy.is_none() {
                self.copy = recent_file().and_then(|f| rescue::Copy::new(f.parent()?));
            }
            if let Some(c) = &mut self.copy {
                c.write(self.path.as_deref().unwrap_or(""), &snap);
            }
            self.kept = snap.clone();
        } else if !self.dirty && self.copy.is_some() {
            self.forget_copy();
        }
        if snap != self.last.1 && !typing {
            if !self.last.1.is_empty() {
                self.undo.push(std::mem::take(&mut self.last));
                // ponytail: whole-project snapshots, 50 deep; store diffs if sessions get large enough for this to hurt.
                if self.undo.len() > 50 {
                    self.undo.remove(0);
                }
                self.redo.clear();
            }
            self.last = (self.project, snap);
        }
    }

    /// The project is saved, or its changes were given up: no copy to come back to.
    #[cfg(not(target_arch = "wasm32"))]
    fn forget_copy(&mut self) {
        if let Some(c) = self.copy.take() {
            c.remove();
        }
        self.kept.clear();
    }

    /// Another project came in: a selection or table filter left from the last one would hide its rows and a pinned
    /// baseline would compare two charges. Called while `path` and `saved` are still those of the last project, which
    /// are kept for Undo.
    fn fresh_view(&mut self) {
        self.files[self.project] = (self.path.clone(), self.saved.clone());
        self.files.push(Default::default());
        self.project = self.files.len() - 1;
        (self.baseline, self.drill) = (None, None);
        self.picked.clear();
        self.lasso.clear();
        (self.anchor, self.sel, self.img) = (None, None, 0);
        self.show_rows(0);
    }

    /// The rows of one quick filter on the Analyses page, with every other filter cleared.
    fn show_rows(&mut self, quick: usize) {
        (self.quick, self.only) = (quick, None);
        self.filter.clear();
    }

    /// Step back (or forward again) through the recorded project states.
    fn step(&mut self, back: bool) {
        self.track(false);
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some((project, state)) = from.pop() else {
            self.status = if back { "Nothing to undo.".into() } else { "Nothing to redo.".into() };
            return;
        };
        if let Ok(mut doc) = serde_json::from_str::<Doc>(&state) {
            to.push(std::mem::replace(&mut self.last, (project, state)));
            let other = project != self.project;
            if other {
                // Its own file comes back with it: Save must not write this project over the other one.
                self.files[self.project] = (self.path.take(), std::mem::take(&mut self.saved));
                (self.path, self.saved) = self.files[project].clone();
                self.project = project;
                (self.results, self.baseline, self.drill) = (None, None, None);
            }
            rehint(&mut doc);
            self.doc = doc;
            if other {
                self.recalculate();
            }
            // As it will be compared: what reads back slightly differently is no new step.
            self.last.1 = self.snapshot();
            self.picked.clear();
            self.dirty = self.last.1 != self.saved;
            self.status = if other {
                format!("This is {} again.", self.path.as_deref().map_or("the project without a file that was open", file_name))
            } else if back { theme::keys("Undone. Ctrl+Y brings it back.") } else { "Redone.".into() };
        }
    }

    /// Remember the file the project lives in, and put it first among the recent files.
    fn opened(&mut self, path: &str) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.path = Some(path.to_string());
            self.recent.retain(|p| p != path);
            self.recent.insert(0, path.to_string());
            self.recent.truncate(8);
            if let Some(f) = recent_file() {
                let _ = f.parent().map(std::fs::create_dir_all);
                let _ = std::fs::write(f, self.recent.join("\n"));
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = path;
    }

    /// The run ID as it may stand in a file name.
    fn run_name(&self) -> String {
        self.doc.project.meta.run_id.trim().chars().map(|c| if c.is_alphanumeric() || "-_. ".contains(c) { c } else { '_' }).collect()
    }

    /// File name offered for a project without one: its run ID.
    fn file_stem(&self) -> String {
        let id = self.run_name();
        format!("{}.{PROJECT_EXT}", if id.is_empty() { "project" } else { &id })
    }

    /// An export's file name with the run ID in front, so the files of two runs do not meet.
    fn named(&self, file: &str) -> String {
        let id = self.run_name();
        if id.is_empty() { file.into() } else { format!("{id}_{file}") }
    }

    /// Save to the project's own file; ask for a file when there is none yet or `ask` is set (Save as).
    fn save_project(&mut self, ask: bool) {
        let text = serde_json::to_string_pretty(&self.doc).unwrap_or_default();
        #[cfg(not(target_arch = "wasm32"))]
        let done = match self.path.clone().filter(|_| !ask) {
            Some(p) => write_file(std::path::Path::new(&p), text.as_bytes()).then_some(p),
            None => {
                let mut d = rfd::FileDialog::new().add_filter("Modalyx project", &[PROJECT_EXT, "json"]).set_file_name(self.path.as_deref().map_or(self.file_stem(), |p| file_name(p).to_string()));
                if let Some(dir) = self.path.as_deref().and_then(|p| std::path::Path::new(p).parent()) {
                    d = d.set_directory(dir);
                }
                d.save_file().filter(|p| write_file(p, text.as_bytes())).map(|p| p.display().to_string())
            }
        };
        #[cfg(target_arch = "wasm32")]
        let done = { let _ = ask; self.saving = self.snapshot(); save_text(&self.file_stem(), text).then(String::new) };
        if let Some(p) = done {
            self.saved = self.snapshot();
            self.run_in_file();
            self.dirty = false;
            self.status = if p.is_empty() { "Project saved.".into() } else { format!("Saved {p}.") };
            if !p.is_empty() {
                self.opened(&p);
            }
        }
    }

    /// What needs a look, for the dots in the sidebar: Analyses, Images, Mass balance. Each is a colour and the reason.
    fn qa(&self, c: &theme::Palette) -> [Option<(egui::Color32, String)>; 3] {
        let odd = spots::to_review(&self.doc.spots).len();
        let unsure = self.doc.spots.iter().filter(|r| spots::ambiguous(r)).count();
        let analyses = (odd + unsure > 0).then(|| (c.warn, format!("{odd} included analyses that are outliers or do not fit their formula, without a note, {unsure} analyses that could be mineral or glass. The quick filter of the page lists them.")));
        let conflicts: usize = self.doc.images.iter().map(|im| self.doc.spots.iter().filter(|r| im.status(&r.spot) == bse::Status::LinkedOutside).count()).sum();
        let images = (conflicts > 0).then(|| (c.bad, format!("{conflicts} points are named by a position file but fall outside the calibrated field of that image.")));
        let p = &self.doc.project;
        let balance = self.results.as_ref().and_then(|r| {
            if self.stale() {
                return Some((c.warn, "The inputs changed since the results were calculated.".into()));
            }
            let f = r.fits.iter().find(|(m, _)| *m == p.source)?.1.as_ref().ok()?;
            // Phase vectors close to linearly dependent: the modes are poorly separated.
            if let Some(why) = project::doubt(p, f) {
                return Some((c.warn, format!("Check this fit: {why}.")));
            }
            if f.names.len() > 1 && f.gram_det.abs() < 1e-4 {
                return Some((c.bad, format!("Gram determinant {:.1e}: two or more phases are nearly the same mixture of oxides, so their modes trade off.", f.gram_det)));
            }
            let x = r.restore.as_ref()?.as_ref().ok()?;
            let off: Vec<&str> = (0..f.names.len())
                .filter(|&j| p.phases.iter().find(|e| e.phase.name == f.names[j]).and_then(|e| qc::kd_check(&e.choice, project::kd_fe2(p, x.k[j]))).is_some_and(|k| k.0 != "within"))
                .map(|j| f.names[j].as_str())
                .collect();
            (!off.is_empty()).then(|| (c.warn, format!("Fe-Mg K_D outside the equilibrium range: {}.", off.join(", "))))
        });
        [analyses, images, balance]
    }

    /// The results on screen were calculated from other inputs than the present ones.
    fn stale(&self) -> bool {
        self.results.is_some() && self.ran_on != serde_json::to_string(&self.doc.project).unwrap_or_default()
    }

    fn calculate(&mut self, mc: bool) {
        self.results = Some(project::run(&self.doc.project, mc));
        self.ran_on = serde_json::to_string(&self.doc.project).unwrap_or_default();
        self.pair = (0, 1);
        let source = self.doc.project.source;
        if !self.doc.project.phases.iter().any(|e| e.phase.active) {
            self.status = "Nothing to fit yet: no phase is in the balance.".into();
        } else if let Some((_, f)) = self.results.as_ref().and_then(|r| r.fits.iter().find(|(m, _)| *m == source)) {
            self.status = match f {
                Ok(f) => format!("Calculated ({}): Fe deficit {}, sum of yields {:.3}, RMSE {:.3} wt.%.", source.label(), f.fe_pct.map_or("n/a".into(), |v| format!("{v:.1} %")), f.sum_y, f.rmse) + &project::doubt(&self.doc.project, f).map_or(String::new(), |why| format!(" Check this fit: {why}.")),
                Err(e) => format!("Not calculated: {e}."),
            };
            if mc {
                self.status += &match self.results.as_ref().and_then(|r| r.mc.as_ref()) {
                    Some(Ok(m)) => format!(" Monte Carlo: Fe deficit 95 % interval {:.1} to {:.1} %, from the uncertainty of the {} only.", m.fe_pct.lo95, m.fe_pct.hi95, match copy::varied(&self.doc.project) { (false, false, _) => "starting material", (_, _, true) => "phase compositions and the starting material", _ => "phase compositions" }),
                    Some(Err(e)) => format!(" Monte Carlo did not run: {e}."),
                    None => String::new(),
                };
            }
        } else if let Some(Err(e)) = self.results.as_ref().map(|r| &r.bulk) {
            self.status = format!("Not calculated: {e}.");
        }
    }

    /// Results are not stored: work them out again, so a finished project opens on its numbers.
    fn recalculate(&mut self) {
        if self.doc.project.phases.iter().any(|e| e.phase.active) && self.doc.project.charge.bulk().is_ok() {
            self.calculate(false);
        }
    }

    /// Run an action that replaces or closes the project, asking first when there are unsaved changes.
    fn request(&mut self, what: Pending, ctx: &egui::Context) {
        if self.snapshot() != self.saved {
            self.confirm = Some(what);
        } else {
            self.proceed(what, ctx);
        }
    }

    fn proceed(&mut self, what: Pending, ctx: &egui::Context) {
        self.menu = false; // on a phone the menu covers the page that the action changes
        match what {
            Pending::Close if self.loose_run().is_some() => self.confirm = Some(Pending::CloseSeries),
            Pending::Close | Pending::CloseSeries => {
                self.quit = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Pending::Open => self.pick(Pick::Project, ctx),
            Pending::Example => {
                self.example();
                // The example is there to show a finished balance: calculate it straight away.
                self.calculate(false);
                self.picked.clear();
                self.saved = self.snapshot();
                self.path = None;
            }
            Pending::New => {
                self.fresh_view();
                self.doc = Doc::default();
                (self.results, self.path) = (None, None);
                self.saved = self.snapshot();
                self.tab = Tab::Spots;
                self.status = "New, empty project.".into();
            }
            Pending::Demo => {
                self.demo();
                self.path = None;
            }
            Pending::Dropped(name, bytes) => {
                let _ = self.tx.send((Pick::Project, name, bytes));
            }
            Pending::Recent(k) => {
                let Some(p) = self.recent.get(k).cloned() else { return };
                match std::fs::read(&p) {
                    Ok(b) => {
                        let _ = self.tx.send((Pick::Project, p, b));
                    }
                    Err(e) => {
                        self.status = format!("Cannot open {p}: {e}");
                        self.recent.remove(k);
                    }
                }
            }
        }
    }

    /// Ask for a file (several for tables and the run series) and hand the contents to `update`.
    fn pick(&self, what: Pick, ctx: &egui::Context) {
        let many = !matches!(what, Pick::Project);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (_, tx) = (ctx, self.tx.clone());
            let d = match what {
                Pick::Table => rfd::FileDialog::new()
                    .add_filter("Tables", &["csv", "txt", "tsv", "xlsx", "xlsm", "xlsb", "xls", "ods"])
                    .add_filter("Pictures to place by hand", &["png", "tif", "tiff", "jpg", "jpeg", "bmp"]),
                Pick::Series => rfd::FileDialog::new().add_filter("Modalyx project or series", &[PROJECT_EXT, "json", "modalyx-series"]),
                Pick::Project => rfd::FileDialog::new().add_filter("Modalyx project", &[PROJECT_EXT, "json"]),
            }
            .add_filter("All files", &["*"]);
            let paths = if many { d.pick_files().unwrap_or_default() } else { d.pick_file().into_iter().collect() };
            for p in paths {
                match std::fs::read(&p) {
                    Ok(b) => drop(tx.send((what, p.display().to_string(), b))),
                    Err(e) => WRITTEN.set(Some(format!("Cannot read {}: {e}.", p.display()))),
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        self.browse(what, many, ctx);
    }

    /// The manual as PDF: on the website the browser downloads the copy beside the web version
    /// (site/modalyx-manual.pdf, written by tools/build_site.py); on the desktop it is fetched into a chosen file.
    pub(crate) fn save_manual_pdf(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            use eframe::wasm_bindgen::JsCast as _;
            let a = eframe::web_sys::window().and_then(|w| w.document()).and_then(|d| d.create_element("a").ok());
            if let Some(a) = a {
                let _ = a.set_attribute("href", "../modalyx-manual.pdf");
                let _ = a.set_attribute("download", "modalyx-manual.pdf");
                if let Ok(a) = a.dyn_into::<eframe::web_sys::HtmlElement>() {
                    a.click();
                }
            }
            self.status = "The manual PDF is being downloaded by the browser.".into();
        }
        #[cfg(not(target_arch = "wasm32"))]
        // ponytail: waits for the 4 MB download on the UI thread (seconds); a thread and progress if users find it slow.
        if let Some(Err(e)) = update::save_manual_pdf() {
            self.status = e;
        }
    }

    /// Ask the browser for a session folder; its files arrive one by one through `tx`.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn pick_folder(&self, ctx: &egui::Context) {
        self.browse(Pick::Folder, true, ctx);
    }

    /// The browser's own file dialog. (rfd puts a box of its own with another Ok in front of the page.)
    #[cfg(target_arch = "wasm32")]
    fn browse(&self, what: Pick, many: bool, ctx: &egui::Context) {
        use eframe::wasm_bindgen::{closure::Closure, JsCast as _};
        let folder = matches!(what, Pick::Folder);
        let Some(doc) = eframe::web_sys::window().and_then(|w| w.document()) else { return };
        let Some(input) = doc.create_element("input").ok().and_then(|e| e.dyn_into::<eframe::web_sys::HtmlInputElement>().ok()) else { return };
        input.set_type("file");
        input.set_webkitdirectory(folder);
        input.set_multiple(many);
        let (tx, ctx, chosen) = (self.tx.clone(), ctx.clone(), input.clone());
        let on = Closure::once_into_js(move || {
            let Some(list) = chosen.files() else { return };
            let files: Vec<_> = (0..list.length()).filter_map(|i| list.get(i)).collect();
            wasm_bindgen_futures::spawn_local(async move {
                for f in files {
                    let rel = js_sys::Reflect::get(&f, &"webkitRelativePath".into()).ok().and_then(|v| v.as_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| f.name());
                    if folder && !session_file(&rel) {
                        continue;
                    }
                    if let Ok(buf) = wasm_bindgen_futures::JsFuture::from(f.array_buffer()).await {
                        let _ = tx.send((what, rel, js_sys::Uint8Array::new(&buf).to_vec()));
                    }
                }
                if folder {
                    let _ = tx.send((what, String::new(), vec![]));
                }
                ctx.request_repaint();
            });
        });
        input.set_onchange(Some(on.unchecked_ref()));
        input.click();
    }

    fn add_images(&mut self, new: Vec<bse::Image>) {
        for im in new {
            // The same picture reached twice (the built-in demo, then its folder): same name, time and position.
            // The new path counts: the file may have moved, or the project was restored without its photos.
            let same = |o: &&mut bse::Image| o.path == im.path || (im.mag > 0.0 && o.name == im.name && o.time == im.time && o.stage == im.stage && o.pixel_um == im.pixel_um);
            match self.doc.images.iter_mut().find(same) {
                Some(o) => o.path = im.path,
                None => self.doc.images.push(im),
            }
        }
        self.tex = None;
        self.doc.images.sort_by(|a, b| a.name.cmp(&b.name));
        settle(&mut self.doc);
        let n = self.doc.images.len();
        self.status += &format!(" {n} BSE image{} with calibration.", if n == 1 { "" } else { "s" });
    }

    /// A picture without a JEOL text file, opened or dropped like a table: shown on Images, where its
    /// centre and width are typed. Opened again, it keeps what was typed.
    fn add_picture(&mut self, name: &str, body: &[u8]) {
        #[cfg(target_arch = "wasm32")]
        let path = format!("{}{name}", viewer::KEPT);
        #[cfg(not(target_arch = "wasm32"))]
        let path = name.to_string();
        let Some(im) = viewer::plain(path.clone(), file_name(name), body) else {
            self.status = format!("{} cannot be read as a picture.", file_name(name));
            return;
        };
        let known = self.doc.images.iter().any(|i| i.path == path);
        self.add_images(vec![im]);
        self.img = self.doc.images.iter().position(|i| i.path == path).unwrap_or(0);
        (self.tab, self.fit) = (Tab::Images, true);
        self.status = if known {
            format!("{} shown again.", file_name(name))
        } else {
            format!("{} added without a scale or position: type the stage position of its centre and its width in the row above the picture to place the analyses on it.", file_name(name))
        };
    }

    /// What was read from a chosen or dropped folder.
    fn add_folder(&mut self, spots: Vec<Spot>, images: Vec<bse::Image>) {
        self.tab = Tab::Spots;
        if spots.is_empty() && images.is_empty() {
            self.status = "Nothing was imported: no analyses (a *_QNT folder with elem.qnt and wt.qnt) and no BSE images with a JEOL text file in this folder. Choose the session folder, or the one above it.".into();
            return;
        }
        self.add_spots(spots);
        self.add_images(images);
    }

    fn add_spots(&mut self, new: Vec<Spot>) {
        let (mut added, mut dup, mut mended) = (0, 0, 0);
        for mut s in new {
            // A table opened again after its unreadable cells were corrected: the analysis is replaced, its name and note stay.
            let same = |r: &&mut SpotRow| !r.spot.unread.is_empty() && s.unread.len() < r.spot.unread.len() && (&r.spot.group, &r.spot.sample, r.spot.no) == (&s.group, &s.sample, s.no)
                && r.spot.oxides.iter().all(|(n, v)| s.oxides.iter().any(|(m, w)| m == n && (v - w).abs() < 0.02));
            if let Some(r) = self.doc.spots.iter_mut().find(same) {
                s.copy = r.spot.copy;
                (r.hint, r.spot) = (hints(&s), s);
                mended += 1;
                continue;
            }
            // The same acquisition reached through two paths or exports is one analytical event.
            let seen = self.doc.spots.iter().any(|r| {
                r.spot.group == s.group && r.spot.sample == s.sample && r.spot.no == s.no && (r.spot.total - s.total).abs() < 1e-3 && r.spot.comp().iter().zip(s.comp()).all(|(a, b)| (a - b).abs() < 0.02)
            });
            if seen {
                dup += 1;
                continue;
            }
            // Point numbers that start again for each mineral: the second R10/1 is called R10/1 (2).
            s.copy = self.doc.spots.iter().filter(|r| r.spot.no == s.no && r.spot.sample == s.sample).map(|r| r.spot.copy + 1).max().unwrap_or(0);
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
        self.only = None;
        self.status = format!("Imported {}; skipped {dup} already present.", spots::count(added)) + &if mended > 0 { format!(" Corrected {mended}: build the phase means again.") } else { String::new() };
    }

    /// Arithmetic mean of the included analyses of each phase population.
    fn build_means(&mut self) {
        let mut groups: Vec<(String, String, Vec<Comp>, Vec<String>)> = vec![];
        // Reported analytes of each group's analyses, for the minor ones that have no row of their own.
        let mut raw: Vec<Vec<&[(String, f64)]>> = vec![];
        for r in self.doc.spots.iter().filter(|r| spots::feeds_mean(r)) {
            let name = if r.population.trim().is_empty() { r.phase.clone() } else { format!("{} ({})", r.phase, r.population.trim()) };
            let at = groups.iter().position(|g| g.0 == name).unwrap_or_else(|| {
                groups.push((name, r.phase.clone(), vec![], vec![]));
                raw.push(vec![]);
                groups.len() - 1
            });
            groups[at].2.push(r.spot.comp());
            groups[at].3.push(r.spot.id());
            raw[at].push(&r.spot.oxides);
        }
        let minors: Vec<_> = raw.iter().map(|a| comp::minor_stats(a)).collect();
        let p = &mut self.doc.project;
        let melt_name = p.melt.and_then(|m| p.phases.get(m)).map(|e| e.phase.name.clone());
        let old = std::mem::take(&mut p.phases);
        // Directly entered compositions are kept; spot-derived entries are rebuilt.
        p.phases = old.iter().filter(|e| e.spots.is_empty()).cloned().collect();
        let n = groups.len();
        // A mean the user gave a name of its own ("Melt") keeps it, with its settings: known by its analyses, as long
        // as they are still one group of the same phase.
        let own: Vec<Option<&PhaseEntry>> = groups
            .iter()
            .map(|g| {
                old.iter().find(|e| {
                    let shares = |o: &(String, String, Vec<Comp>, Vec<String>)| o.3.iter().any(|i| e.spot_ids.contains(i));
                    e.choice == g.1 && e.phase.name != g.1 && !e.phase.name.starts_with(&format!("{} (", g.1)) && groups.iter().all(|o| o.0 != e.phase.name && shares(o) == (o.0 == g.0))
                })
            })
            .collect();
        for (((name, choice, spots, ids), minor), own) in groups.into_iter().zip(minors).zip(own) {
            let prev = old.iter().find(|e| e.phase.name == name).or(own);
            let name = prev.map_or(name, |e| e.phase.name.clone());
            p.phases.push(PhaseEntry {
                phase: Phase {
                    name,
                    comp: comp::mean(&spots),
                    active: prev.is_none_or(|e| e.phase.active),
                    restore: prev.is_none_or(|e| e.phase.restore),
                    k_override: prev.and_then(|e| e.phase.k_override),
                },
                choice,
                domain: prev.map_or(String::new(), |e| e.domain.clone()),
                // One analysis has no scatter: the SD entered for it stays when the means are built again.
                sd: comp::sd(&spots).or(prev.filter(|e| e.spots.len() == 1 && spots.len() == 1).and_then(|e| e.sd)),
                spots,
                spot_ids: ids,
                minor,
            });
        }
        p.melt = melt_name
            .and_then(|m| p.phases.iter().position(|e| e.phase.name == m))
            .or_else(|| p.phases.iter().position(|e| qc::is_melt(&e.choice)));
        self.status = format!("Built {n} phase mean{} from the included analyses. Review {} on the Phases page.", if n == 1 { "" } else { "s" }, if n == 1 { "it" } else { "them" });
        self.tab = Tab::Phases;
    }

    /// The synthetic session of `examples/demo_session`, built into the program: 25 analyses and one BSE image.
    fn demo(&mut self) {
        macro_rules! f {
            ($n:literal) => {
                include_str!(concat!("../../../examples/demo_session/", $n))
            };
        }
        self.doc = Doc::default();
        self.results = None;
        self.fresh_view();
        self.status.clear();
        let mut spots = jeol::parse_qnt(
            f!("DEMO_0001_QNT/elem.qnt"),
            f!("DEMO_0001_QNT/wt.qnt"),
            Some(f!("DEMO_0001_QNT/stg.qnt")),
            Some(f!("DEMO_0001_QNT/summary.qnt")),
            "demo_session/DEMO_0001_QNT",
        );
        for s in spots.iter_mut().filter(|s| s.sample.is_empty()) {
            s.sample = "DEMO_0001_QNT".into();
        }
        self.add_spots(spots);
        if let Some(mut im) = bse::parse_sidecar(f!("image001.txt"), None) {
            im.name = "demo_session/image001.png".into();
            im.path = viewer::DEMO.into();
            im.links = bse::parse_posinfo(f!("image001_PosInfo.xml"));
            self.add_images(vec![im]);
        }
        // The charge of the demo run comes with it, so the whole workflow needs no typing.
        if let Ok(d) = serde_json::from_str::<Doc>(include_str!("../../../examples/demo_project.json")) {
            self.doc.project.charge = d.project.charge;
            self.doc.project.meta = d.project.meta;
        }
        self.status += " Demo session: the Quick tour of the Manual walks through it. Two analyses need a second look.";
        self.saved = self.snapshot();
        self.tab = Tab::Spots;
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
                minor: vec![],
            });
        }
        p.melt = Some(0);
        p.source = Mode::Wet;
        self.doc = Doc { project: p, ..Default::default() };
        self.results = None;
        self.fresh_view();
        self.tab = Tab::Results;
        self.status = "Synthetic example calculated. Expected: yields 0.60 and 0.36, Fe deficit 23.26 %.".into();
    }

    fn ui_phases(&mut self, ui: &mut egui::Ui) {
        let p = &mut self.doc.project;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Add phase (direct entry)").clicked() {
                // The first free number: after a removal the next one may be taken.
                let name = (p.phases.len() + 1..).map(|n| format!("Phase {n}")).find(|n| p.phases.iter().all(|e| e.phase.name != *n)).unwrap_or_default();
                p.phases.push(PhaseEntry {
                    phase: Phase { name, comp: [0.0; N], active: true, restore: true, k_override: None },
                    choice: "Custom phase".into(),
                    domain: String::new(),
                    spots: vec![],
                    spot_ids: vec![],
                    sd: None,
                    minor: vec![],
                });
            }
            if !p.phases.is_empty() && ui.button("Save for Thermobar (CSV)").on_hover_text("The melt (_Liq) and mineral (_Ol, _Opx, _Cpx, _Plag ...) compositions in one row, with P in kbar and T in K from the run details, as the Python package Thermobar (Wieser et al. 2022) reads them for thermobarometry.").clicked() {
                let name = if p.meta.run_id.trim().is_empty() { "this run" } else { p.meta.run_id.trim() };
                save_text("thermobar.csv", series::thermobar([(name, &*p)]));
            }
            if !p.phases.is_empty() && copy_button(ui, &mut self.copy_fmt, "Copy table", "Phase compositions as mean \u{b1} 1 SD with the number of analyses, ready to paste into a manuscript.") {
                ui.ctx().copy_text(copy::text(&copy::phases(p), self.copy_fmt));
                self.status = format!("Phase table copied to the clipboard ({}).", copy::FORMATS[self.copy_fmt]);
            }
        });
        if p.phases.is_empty() {
            let mut go = false;
            theme::card(ui, "No phases yet", |ui| {
                ui.label(NO_PHASES);
                ui.add_space(4.0);
                go = theme::primary(ui, "Go to Analyses").clicked();
            });
            if go {
                self.tab = Tab::Spots;
            }
            return;
        }
        // A composition from a paper or a spreadsheet goes into a directly entered phase in one paste.
        // Phases built from analyses are left out: their mean belongs to those analyses.
        if p.phases.iter().any(|e| e.spots.is_empty()) {
            crate::theme::fold("Paste a composition").show(ui, |ui| {
                ui.label(theme::sci(ui, "For a directly entered phase: copy its composition from a spreadsheet or a paper and paste it here, as a column with or without the oxide names beside it, or a row of names over a row of values. A third column is read as 1 SD. Bare numbers are read in the order of the table below, SiO2 to CO2."));
                ui.add(egui::TextEdit::multiline(&mut self.paste).desired_rows(5).desired_width(320.0).hint_text("SiO2\t40.5\nFeO\t13.7\nMgO\t45.1\n..."));
                ui.horizontal_wrapped(|ui| {
                    for e in p.phases.iter_mut().filter(|e| e.spots.is_empty()) {
                        if ui.add_enabled(!self.paste.trim().is_empty(), egui::Button::new(format!("Fill {}", e.phase.name))).clicked() {
                            self.status = match comp::from_text_sd(&self.paste) {
                                Ok((c, sd)) => {
                                    e.phase.comp = c;
                                    e.sd = sd.or(e.sd);
                                    self.paste.clear();
                                    format!("{}: composition{} filled, total {:.2} wt.%. Check it in the table.", e.phase.name, if sd.is_some() { " and standard deviations" } else { "" }, comp::total(&c))
                                }
                                Err(e) => e,
                            };
                        }
                    }
                });
            });
        }
        ui.label(theme::sci_job("Compositions in wt.%. Enter FeOT as total iron (FeO + 0.89981 \u{d7} Fe2O3). Leave H2O and CO2 at zero when they were not measured and use the dry basis; a fluid can be entered as its own phase.", 13.0, theme::pal(ui).weak, false));
        ui.add_space(4.0);
        let mut remove = None;
        let mut list: Option<(String, std::collections::BTreeSet<String>)> = None;
        let mut build = false;
        theme::page(ui, egui::ScrollArea::both(), |ui| {
            // The table may run past the edge; the text and diagrams below it keep to the screen.
            let width = ui.available_width();
            theme::card(ui, "", |ui| { egui::Grid::new("phases").striped(true).show(ui, |ui| {
                theme::row_name(ui, egui::RichText::new("Name").strong());
                for e in &mut p.phases {
                    ui.add(text(&mut e.phase.name, 150.0));
                }
                ui.end_row();
                theme::row_name(ui, egui::RichText::new("Type").strong());
                for (j, e) in p.phases.iter_mut().enumerate() {
                    crate::theme::combo(("choice", j)).selected_text(e.choice.clone()).width(150.0).show_ui(ui, |ui| {
                        for (name, _) in qc::CHOICES {
                            crate::theme::pick(ui, &mut e.choice, name.to_string(), name);
                        }
                    });
                }
                ui.end_row();
                theme::row_name(ui, egui::RichText::new("Domain / status").strong()).on_hover_text("Layer, reaction zone, relict or quench. Recorded with the result; the whole-charge balance does not use it.");
                for e in &mut p.phases {
                    ui.add(text(&mut e.domain, 150.0).hint_text("e.g. quench, optional"));
                }
                ui.end_row();
                theme::row_name(ui, egui::RichText::new("In the balance").strong());
                for e in &mut p.phases {
                    crate::theme::check(ui, &mut e.phase.active, "");
                }
                ui.end_row();
                theme::row_name(ui, egui::RichText::new("Melt (Fe/Mg reference)").strong());
                for j in 0..p.phases.len() {
                    crate::theme::radio(ui, &mut p.melt, Some(j), "");
                }
                ui.end_row();
                theme::row_name(ui, egui::RichText::new("Restore Fe").strong());
                for e in &mut p.phases {
                    crate::theme::check(ui, &mut e.phase.restore, "");
                }
                ui.end_row();
                theme::row_name(ui, egui::RichText::new("Target k").strong()).on_hover_text(theme::sci(ui, "Optional override of k = (FeOT/MgO)_{phase} / (FeOT/MgO)_{melt}. Needs an independent justification."));
                for e in &mut p.phases {
                    ui.horizontal(|ui| {
                        let mut on = e.phase.k_override.is_some();
                        if crate::theme::check(ui, &mut on, "").changed() {
                            e.phase.k_override = on.then_some(0.3);
                        }
                        if let Some(k) = &mut e.phase.k_override {
                            theme::num(ui, Some(NUM.into()), dv(k));
                        }
                    });
                }
                ui.end_row();
                theme::row_name(ui, egui::RichText::new("Analyses (n)").strong());
                let review = spots::to_review(&self.doc.spots);
                for e in &p.phases {
                    if e.spots.is_empty() {
                        ui.label("entered");
                        continue;
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        if theme::link(ui, e.spots.len().to_string()).on_hover_text(format!("Click to list them on the Analyses page.\n{}", e.spot_ids.join(", "))).clicked() {
                            list = Some((format!("the analyses in the mean {}", e.phase.name), e.spot_ids.iter().cloned().collect()));
                        }
                        let (open, changed) = spots::mean_state(&self.doc.spots, e, &review);
                        let warn = ui.visuals().warn_fg_color;
                        if !open.is_empty() {
                            let tip = format!("In this mean, but apart from the other analyses of the phase, off its formula or with a cell that is no number, and without a Reason / note. Click to list them.\n{}", open.iter().cloned().collect::<Vec<_>>().join(", "));
                            if ui.add(egui::Button::new(egui::RichText::new(format!("{} to review", open.len())).color(warn)).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked() {
                                list = Some((format!("to review in the mean {}", e.phase.name), open));
                            }
                        }
                        if e.any_edited() {
                            let own: Vec<&str> = (0..N).filter(|&i| e.edited(i)).map(|i| NAMES[i]).collect();
                            ui.colored_label(warn, "edited by hand").on_hover_text(format!("Typed over the mean of the analyses: {}. These values have no SD and stay fixed in Monte Carlo. Build phase means brings the means back.", own.join(", ")));
                        }
                        if changed {
                            build |= ui.add(egui::Button::new(egui::RichText::new("build again").color(warn)).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("The analyses of this mean were included, excluded or named differently since it was built. Click to build all phase means again, as Build phase means on the Analyses page does; values typed over a mean are replaced.").clicked();
                        }
                    });
                }
                ui.end_row();
                for i in 0..N {
                    {
                        let name = theme::sci_strong(ui, NAMES[i]);
                        theme::row_name(ui, name);
                    }
                    for e in &mut p.phases {
                        let sd = e.sd_of(i);
                        // A mean always shows its four decimals, so a column reads evenly; a typed value stays as typed.
                        let even = if !e.spots.is_empty() && e.phase.comp[i] != 0.0 { 4 } else { 0 };
                        let r = theme::num(ui, Some(NUM.into()), dv(&mut e.phase.comp[i]).min_decimals(even));
                        if let Some(sd) = sd {
                            r.on_hover_text(if e.spots.len() < 2 { format!("entered SD {sd:.3}") } else { format!("sample SD {sd:.3} (n = {})", e.spots.len()) });
                        }
                    }
                    ui.end_row();
                }
                for x in &p.spec.extra {
                    theme::row_name(ui, egui::RichText::new(format!("{} (own row)", x.name)).strong()).on_hover_text("A minor oxide balanced on its own row (Charge page). The value is part of Other: Other must include it. Build phase means fills it from the analyses.");
                    for e in &mut p.phases {
                        let at = e.minor.iter().position(|m| m.0.eq_ignore_ascii_case(&x.name));
                        let mut v = at.map_or(0.0, |k| e.minor[k].1);
                        if theme::num(ui, Some(NUM.into()), dv(&mut v)).changed() {
                            match at {
                                Some(k) => e.minor[k].1 = v,
                                None => e.minor.push((x.name.clone(), v, None, 0)),
                            }
                        }
                    }
                    ui.end_row();
                }
                theme::row_name(ui, egui::RichText::new("Total").strong());
                for e in &p.phases {
                    let t = format!("{:.2}", comp::total(&e.phase.comp));
                    match e.total_doubt() {
                        Some(why) => ui.colored_label(ui.visuals().warn_fg_color, t).on_hover_text(format!("{why}. Check the values of this column.")),
                        None => ui.label(t),
                    };
                }
                ui.end_row();
                theme::row_name(ui, egui::RichText::new("Formula").strong());
                for e in &p.phases {
                    let s = formula::summary(&e.choice, &e.phase.comp);
                    ui.label(s.split(';').next().unwrap_or("").to_string()).on_hover_text(theme::sci(ui, &s));
                }
                ui.end_row();
                theme::row_name(ui, egui::RichText::new("Mineral").strong()).on_hover_text("The species of the mean composition with its end-members. A note appears when the formula does not close: quench crystals, beam overlap or the wrong phase.");
                for e in &p.phases {
                    let cell = |ui: &mut egui::Ui| {
                        let name = mb_core::mineral::name(&e.choice, &e.phase.comp).unwrap_or_else(|| "-".into());
                        // End-members that the row above already gives stay in the hover text.
                        let above = formula::summary(&e.choice, &e.phase.comp);
                        let short = name.split_once(" (").filter(|(_, m)| above.starts_with(m.trim_end_matches(')'))).map_or(name.as_str(), |q| q.0);
                        ui.label(short).on_hover_text(&name);
                    };
                    match mb_core::mineral::warning(&e.choice, &e.phase.comp) {
                        None => cell(ui),
                        Some(w) => drop(ui.vertical(|ui| {
                            cell(ui);
                            ui.colored_label(ui.visuals().warn_fg_color, "check formula").on_hover_text(w);
                        })),
                    }
                }
                ui.end_row();
                if p.phases.iter().any(|e| !e.minor.is_empty()) {
                    theme::row_name(ui, egui::RichText::new("Minor analytes").strong()).on_hover_text("Analytes without a row of their own, as mean \u{b1} sample SD over the analyses that report them. They are part of Other in the balance, unless a minor oxide is given a row of its own on the Charge page.");
                    for e in &p.phases {
                        let lines: Vec<String> = e
                            .minor
                            .iter()
                            .map(|(name, mean, sd, n)| {
                                if mean.abs() < 0.0005 && sd.is_none_or(|s| s < 0.0005) {
                                    format!("{name} not detected (n = {n})")
                                } else {
                                    format!("{name} {mean:.3}{} (n = {n})", sd.map_or(String::new(), |s| format!(" \u{b1} {s:.3}")))
                                }
                            })
                            .collect();
                        ui.label(theme::sci(ui, &lines.join("\n")));
                    }
                    ui.end_row();
                }
                ui.label("");
                for j in 0..p.phases.len() {
                    if crate::theme::link(ui, "Remove").clicked() {
                        remove = Some(j);
                    }
                }
                ui.end_row();
            }); theme::row_names(ui); });
            // A phase built from analyses carries their scatter; a typed one needs its SD entered.
            if p.phases.iter().any(|e| e.spots.len() < 2) {
                ui.add_space(6.0);
                theme::fold("Standard deviations of typed phases (1 SD, for Monte Carlo)").show(ui, |ui| {
                    ui.label("Absolute 1 SD of each composition entered by hand, in wt.%. Monte Carlo varies the phase by it; a phase left at zero is held fixed. Phases built from two or more analyses carry the scatter of their analyses and are not listed.");
                    egui::Grid::new("phase sd").striped(true).show(ui, |ui| {
                        theme::head(ui, "Component");
                        for e in p.phases.iter().filter(|e| e.spots.len() < 2) {
                            theme::head(ui, format!("\u{b1} {}", e.phase.name));
                        }
                        ui.end_row();
                        for i in 0..N {
                            ui.label(theme::sci(ui, NAMES[i]));
                            for e in p.phases.iter_mut().filter(|e| e.spots.len() < 2) {
                                let mut sd = e.sd.unwrap_or([0.0; N]);
                                if theme::num(ui, Some(NUM.into()), dv(&mut sd[i])).changed() {
                                    e.sd = Some(sd).filter(|s| s.iter().any(|v| *v > 0.0));
                                }
                            }
                            ui.end_row();
                        }
                    });
                });
            }
            ui.scope(|ui| {
                ui.set_max_width(width);
                diagrams::show(ui, p, &mut self.export);
            });
        });
        if let Some(j) = remove {
            p.phases.remove(j);
            p.melt = match p.melt {
                Some(m) if m == j => None,
                Some(m) if m > j => Some(m - 1),
                m => m,
            };
        }
        if build {
            self.ask_to_build();
        }
        if let Some((what, ids)) = list {
            self.show_list(what, ids);
        }
    }

    /// Analyses page with exactly these analyses.
    fn show_list(&mut self, what: String, ids: std::collections::BTreeSet<String>) {
        if self.doc.spots.iter().any(|r| ids.contains(&r.spot.id())) {
            self.show_rows(0);
            (self.only, self.tab) = (Some((what, ids)), Tab::Spots);
        } else {
            self.status = "The analyses of this mean are no longer in the project.".into();
        }
    }

    fn ui_charge(&mut self, ui: &mut egui::Ui) {
        let p = &mut self.doc.project;
        let paste = &mut self.paste;
        let mut said = None;
        theme::page(ui, egui::ScrollArea::both(), |ui| {
            theme::card(ui, "Run", |ui| {
            // On a phone the boxes take what the labels leave of the screen.
            let room = (ui.clip_rect().width() - 220.0).clamp(120.0, 420.0);
            egui::Grid::new("meta").show(ui, |ui| {
                for (label, v, hint) in [
                    ("Run ID", &mut p.meta.run_id, ""),
                    ("Pressure", &mut p.meta.pressure, "e.g. 1.5 GPa or 15 kbar"),
                    ("Temperature", &mut p.meta.temperature, "e.g. 1250 \u{b0}C or 1523 K"),
                    ("Duration", &mut p.meta.duration, "e.g. 48 h or 90 min"),
                    ("Capsule alloy", &mut p.meta.capsule, "e.g. Au80Pd20, Pt or graphite"),
                    ("Inner liner", &mut p.meta.liner, "e.g. graphite or none"),
                    ("Sample-metal contact", &mut p.meta.sample_metal_contact, "e.g. melt against Pt, or none"),
                    ("Notes", &mut p.meta.notes, ""),
                ] {
                    // labels right-aligned against their fields, with a colon
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(format!("{label}:")));
                    if label == "Notes" {
                        ui.add(egui::TextEdit::multiline(v).margin(egui::Margin::symmetric(6, 5)).desired_rows(2).desired_width(room));
                    } else {
                        ui.add(text(v, room).hint_text(hint));
                    }
                    ui.end_row();
                }
            });
            ui.set_max_width(ui.min_rect().width());
            ui.label(egui::RichText::new("Capsule material alone does not establish Fe transfer; a capsule assay is the independent test of where a deficit went.").size(13.0).color(theme::pal(ui).weak));
            });
            ui.add_space(12.0);
            theme::card(ui, "Charge", |ui| {
            ui.horizontal(|ui| {
                ui.label("Geometry:");
                crate::theme::combo("geometry").selected_text(p.charge.geometry.label()).show_ui(ui, |ui| {
                    for g in Geometry::ALL {
                        crate::theme::pick(ui, &mut p.charge.geometry, g, g.label());
                    }
                });
            });
            let nk = p.charge.geometry.n_materials();
            let layers = p.charge.geometry.layers();
            if nk > 1 {
                crate::theme::check(ui, &mut p.charge.loads_known, "Loaded masses were weighed");
                if !p.charge.loads_known {
                    ui.label("Load fractions will be solved from the chemistry together with the phase yields, with the range the data allow.");
                }
            }
            if nk > 1 && p.charge.loads_known {
                egui::Grid::new("layers").show(ui, |ui| {
                    crate::theme::head(ui, "Position (top to bottom)");
                    crate::theme::head(ui, "Material");
                    crate::theme::head(ui, "Loaded mass");
                    ui.end_row();
                    for (l, &k) in layers.iter().enumerate() {
                        ui.label(format!("Layer {}", l + 1));
                        ui.label(p.charge.materials[k].name.clone());
                        theme::num(ui, Some(NUM.into()), dv(&mut p.charge.masses[l]).max_decimals(6)); // a few mg, written in g
                        ui.end_row();
                    }
                });
                ui.label("Use weighed masses in one unit. Equal layer thickness does not mean equal mass.");
                if p.charge.masses_untouched() {
                    ui.colored_label(ui.visuals().warn_fg_color, UNWEIGHED);
                }
            }
            });
            ui.add_space(12.0);
            if ui.data_mut(|d| d.remove_temp(egui::Id::new("to the composition"))).unwrap_or(false) {
                ui.scroll_to_cursor(Some(egui::Align::TOP));
            }
            theme::card(ui, "Starting compositions (as loaded, wt.%)", |ui| {
            let nk = p.charge.geometry.n_materials();
            ui.label(theme::sci(ui, "Include H2O and CO2 of volatile-bearing starting materials here: wet loads are converted to dry inventories before mixing."));
            let bulk = if p.charge.loads_known || nk == 1 { p.charge.bulk().ok().map(|b| b.0) } else { None };
            let dry = bulk.and_then(|b| comp::dry(&b));
            egui::Grid::new("materials").striped(true).show(ui, |ui| {
                crate::theme::head(ui, "Component");
                for m in p.charge.materials.iter_mut().take(nk) {
                    ui.add(text(&mut m.name, 150.0));
                }
                crate::theme::head(ui, "Whole-charge bulk");
                crate::theme::head(ui, "Bulk, dry basis");
                ui.end_row();
                for i in 0..N {
                    let name = theme::sci_strong(ui, NAMES[i]);
                    theme::row_name(ui, name);
                    for m in p.charge.materials.iter_mut().take(nk) {
                        theme::num(ui, Some(NUM.into()), dv(&mut m.comp[i]));
                    }
                    ui.label(bulk.map_or("-".into(), |b| format!("{:.3}", b[i])));
                    ui.label(dry.map_or("-".into(), |b| format!("{:.3}", b[i])));
                    ui.end_row();
                }
                let shares = p.charge.bulk().ok().filter(|_| bulk.is_some()).map(|b| b.1);
                let mut gone = None;
                for (k, x) in p.spec.extra.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(theme::sci_job(&x.name, 14.0, theme::pal(ui).text, true)).on_hover_text("Minor oxide with its own balance row. Its amount is part of Other.");
                        if crate::theme::link(ui, "remove").clicked() {
                            gone = Some(k);
                        }
                    });
                    let mut whole = 0.0;
                    for (j, m) in p.charge.materials.iter_mut().take(nk).enumerate() {
                        let at = m.minor.iter().position(|v| v.0.eq_ignore_ascii_case(&x.name));
                        let mut v = at.map_or(0.0, |a| m.minor[a].1);
                        if theme::num(ui, Some(NUM.into()), dv(&mut v)).changed() {
                            match at {
                                Some(a) => m.minor[a].1 = v,
                                None => m.minor.push((x.name.clone(), v)),
                            }
                        }
                        whole += shares.as_ref().map_or(0.0, |s| s[j]) * v;
                    }
                    ui.label(if shares.is_some() { format!("{whole:.3}") } else { "-".into() });
                    ui.label(bulk.filter(|b| comp::dry_total(b) > 0.0).map_or("-".into(), |b| format!("{:.3}", 100.0 * whole / comp::dry_total(&b))));
                    ui.end_row();
                }
                if let Some(k) = gone {
                    let name = p.spec.extra.remove(k).name;
                    for m in &mut p.charge.materials {
                        m.minor.retain(|v| !v.0.eq_ignore_ascii_case(&name));
                    }
                }
                ui.strong("Total");
                for m in p.charge.materials.iter().take(nk) {
                    let t = comp::total(&m.comp);
                    if t > 0.0 && !(90.0..=110.0).contains(&t) {
                        ui.colored_label(ui.visuals().warn_fg_color, format!("{t:.2}")).on_hover_text("Far from 100 wt.%: look for a value that is missing or mistyped.");
                    } else {
                        ui.label(format!("{t:.2}"));
                    }
                }
                ui.label(bulk.map_or("-".into(), |b| format!("{:.2}", comp::total(&b))));
                ui.label(dry.map_or("-".into(), |b| format!("{:.2}", comp::total(&b))));
                ui.end_row();
            });
            theme::row_names(ui);
            // A row of its own does not take the oxide out of Other: say so before the balance has to.
            let other = NAMES.iter().position(|n| *n == "Other").unwrap_or(N - 1);
            for m in p.charge.materials.iter().take(nk) {
                let sum: f64 = p.spec.extra.iter().map(|x| m.minor_of(&x.name)).sum();
                if sum > m.comp[other] + 1e-9 {
                    ui.colored_label(ui.visuals().warn_fg_color, format!("{}: the minor-oxide rows hold {sum:.3} wt.%, more than its Other ({:.3}). Other must include them; raise Other, or the balance takes the rest of Other as zero.", m.name, m.comp[other]));
                }
            }
            ui.add_space(6.0);
            crate::theme::fold("Paste a composition").show(ui, |ui| {
                ui.label(theme::sci(ui, "Copy a starting material from a spreadsheet and paste it here: a column with or without the oxide names beside it, or a row of names over a row of values. A third column is read as 1 SD. Bare numbers are read in the order of the table above, SiO2 to CO2."));
                ui.add(egui::TextEdit::multiline(paste).desired_rows(5).desired_width(320.0).hint_text("SiO2\t49.8\nTiO2\t1.2\nAl2O3\t15.3\n..."));
                ui.horizontal_wrapped(|ui| {
                    for (k, m) in p.charge.materials.iter_mut().take(nk).enumerate() {
                        let name = if m.name.trim().is_empty() { format!("material {}", k + 1) } else { m.name.clone() };
                        if ui.add_enabled(!paste.trim().is_empty(), egui::Button::new(format!("Fill {name}"))).clicked() {
                            match comp::from_text_sd(paste) {
                                Ok((c, sd)) => {
                                    m.comp = c;
                                    m.sd = sd.unwrap_or(m.sd);
                                    paste.clear();
                                    said = Some(format!("{name}: composition{} filled, total {:.2} wt.%. Check it in the table.", if sd.is_some() { " and standard deviations" } else { "" }, comp::total(&c)));
                                }
                                Err(e) => said = Some(e),
                            }
                        }
                    }
                });
            });
            crate::theme::fold("Uncertainties for Monte Carlo (1 SD)").show(ui, |ui| {
                ui.label("Absolute 1 SD of each starting composition, in wt.%. Zero means the value is taken as exact. Monte Carlo then also varies the starting bulk.");
                egui::Grid::new("material sd").striped(true).show(ui, |ui| {
                    crate::theme::head(ui, "Component");
                    for m in p.charge.materials.iter().take(nk) {
                        crate::theme::head(ui, format!("\u{b1} {}", m.name));
                    }
                    ui.end_row();
                    for i in 0..N {
                        ui.label(theme::sci(ui, NAMES[i]));
                        for m in p.charge.materials.iter_mut().take(nk) {
                            theme::num(ui, Some(NUM.into()), dv(&mut m.sd[i]));
                        }
                        ui.end_row();
                    }
                });
                if nk > 1 && p.charge.loads_known {
                    ui.horizontal(|ui| {
                        ui.label("Weighing error of each layer mass (1 SD, in the unit of the masses)");
                        theme::num(ui, Some(NUM.into()), dv(&mut p.charge.weigh_sd).max_decimals(6));
                    });
                } else if nk > 1 {
                    ui.label("Load fractions solved from the chemistry: Monte Carlo keeps the starting bulk fixed.");
                }
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Minor oxide on its own balance row:").on_hover_text("NiO, ZnO, V2O3 and other oxides outside the fourteen components are balanced inside Other. Give one a row here to balance it separately: enter how much of it each starting material holds. That amount stays part of Other, so Other must include it.");
                let id = egui::Id::new("new minor oxide");
                let mut name: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
                ui.add(text(&mut name, 70.0).hint_text("e.g. NiO"));
                let mut add = None;
                if ui.button("Add row").clicked() && !name.trim().is_empty() {
                    add = Some(name.trim().to_string());
                    name.clear();
                }
                ui.data_mut(|d| d.insert_temp(id, name));
                // Minor analytes measured in the phases are offered directly.
                let mut found: Vec<String> = vec![];
                for (n, ..) in p.phases.iter().flat_map(|e| &e.minor) {
                    if !found.iter().chain(p.spec.extra.iter().map(|x| &x.name)).any(|f| f.eq_ignore_ascii_case(n)) {
                        found.push(n.clone());
                    }
                }
                for n in found {
                    if crate::theme::link(ui, format!("+ {n}")).on_hover_text("Measured in the phases").clicked() {
                        add = Some(n);
                    }
                }
                if let Some(n) = add {
                    if !comp::is_minor(&n) {
                        self.status = format!("{n} already has a row among the fourteen components.");
                    } else if !p.spec.extra.iter().any(|x| x.name.eq_ignore_ascii_case(&n)) {
                        p.spec.extra.push(mb_core::balance::Extra { name: n, fit: true, scale: 1.0, bulk: 0.0, phases: vec![], spread: vec![] });
                    }
                }
            });
            });
        });
        if let Some(m) = said {
            self.status = m;
        }
    }

    fn ui_results(&mut self, ui: &mut egui::Ui) {
        let key = serde_json::to_string(&self.doc.project).unwrap_or_default();
        // An attempt that failed for a missing input says nothing about the inputs as they are now.
        if !self.auto && self.ran_on != key && self.results.as_ref().is_some_and(|r| r.fits.iter().all(|f| f.1.is_err())) {
            self.results = None;
        }
        // Above the scrolled part, so old results never show without it.
        if self.results.is_some() && self.ran_on != key && !self.auto {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(ui.visuals().warn_fg_color, "Inputs changed since these results were calculated.");
                if theme::link(ui, "Calculate again").clicked() {
                    self.calculate(self.results.as_ref().is_some_and(|r| r.mc.is_some()));
                }
            });
            ui.add_space(6.0);
        }
        theme::page(ui, egui::ScrollArea::vertical(), |ui| {
            let p = &mut self.doc.project;
            crate::theme::fold("Fit settings").show(ui, |ui| {
                // Two settings as a form (right-aligned labels), the two-way basis as a segmented control.
                egui::Grid::new("fit choices").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label("Basis of the selected-oxide fits:"));
                    crate::theme::segmented(ui, &mut p.spec.selected_dry, &[(true, "Dry", "Compositions recast volatile-free: H2O and CO2 removed, the rest renormalised"), (false, "Wet", "Compositions as entered, H2O and CO2 included")]);
                    ui.end_row();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label("Fit used for restoration and Monte Carlo:"));
                    crate::theme::combo("source").selected_text(p.source.label()).show_ui(ui, |ui| {
                        for m in &Mode::ALL[..4] {
                            crate::theme::pick(ui, &mut p.source, *m, m.label());
                        }
                    });
                    ui.end_row();
                });
                ui.add_space(4.0);
                ui.label("Scale is the error an oxide is allowed: its misfit is divided by it. 1.00 everywhere gives equal weights; a smaller value makes the oxide count more. To leave an oxide out, untick it.");
                egui::Grid::new("spec").striped(true).show(ui, |ui| {
                    crate::theme::head(ui, "Component");
                    crate::theme::head(ui, "Full fit");
                    crate::theme::head(ui, "Subset");
                    crate::theme::head(ui, "Scale (wt.%)");
                    ui.end_row();
                    for i in 0..N {
                        ui.label(theme::sci(ui, NAMES[i]));
                        if i == comp::FE {
                            ui.weak("never fitted");
                            ui.weak("never fitted");
                        } else {
                            crate::theme::check(ui, &mut p.spec.full[i], "");
                            crate::theme::check(ui, &mut p.spec.subset[i], "");
                        }
                        theme::num(ui, Some(NUM.into()), scale(&mut p.spec.scale[i]));
                        ui.end_row();
                    }
                    for x in &mut p.spec.extra {
                        ui.label(&x.name).on_hover_text("Minor oxide with its own row (Charge page). Unticked: its residual is reported but it stays inside Other in the fit.");
                        crate::theme::check(ui, &mut x.fit, "");
                        ui.weak("-");
                        theme::num(ui, Some(NUM.into()), scale(&mut x.scale));
                        ui.end_row();
                    }
                });
                ui.add_space(4.0);
                // A small form: labels right-aligned with a colon against equal boxes, as in the Run form.
                let wide = egui::vec2(90.0, NUM[1]);
                let label = |ui: &mut egui::Ui, t: &str| ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(format!("{t}:"))).inner;
                egui::Grid::new("mc settings").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                    label(ui, "Monte Carlo draws");
                    theme::num(ui, Some(wide), theme::drag(&mut p.draws, 100..=100000));
                    ui.end_row();
                    label(ui, "Seed");
                    theme::num(ui, Some(wide), egui::DragValue::new(&mut p.seed));
                    ui.end_row();
                    label(ui, "Load-fraction tolerance (wt.% RMSE)");
                    theme::num(ui, Some(wide), dv(&mut p.joint_tol));
                    ui.end_row();
                    label(ui, "Melt Fe\u{b3}\u{207a}/total Fe").on_hover_text(theme::sci(ui, "Used for the CIPW norm of the melt and for the Fe2+-corrected K_D of the restoration table. Zero: all Fe as FeO."));
                    theme::num(ui, Some(wide), theme::drag(&mut p.cipw_fe3, 0.0..=0.99).speed(0.01));
                    ui.end_row();
                });
                crate::theme::check(ui, &mut p.mc_single, "Monte Carlo draws single analyses (phase heterogeneity)").on_hover_text(
                    "Off: each draw resamples the analyses of a phase and averages them, which gives the uncertainty of the phase means.\nOn: each draw takes one analysis per phase, which shows what zoning or mixed populations do to the result. The intervals are wider.",
                );
                crate::theme::check(ui, &mut self.auto, "Recalculate when the inputs change").on_hover_text("On this page the results then follow every edit of the phases, the charge or these settings. Monte Carlo is repeated only if the last calculation included it.");
            });
            ui.horizontal_wrapped(|ui| {
                let mut run = None;
                // Nothing to calculate before a phase is in the balance; the card below says how to get one.
                let ready = self.doc.project.phases.iter().any(|e| e.phase.active);
                ui.add_enabled_ui(ready, |ui| {
                    if theme::primary(ui, "Calculate").clicked() {
                        run = Some(false);
                    }
                    if ui.button("Calculate with Monte Carlo").clicked() {
                        run = Some(true);
                    }
                });
                if let Some(mc) = run {
                    self.calculate(mc);
                }
                // A report of old results would name the new phases beside the old fit.
                if self.ran_on != key {
                    ui.disable();
                }
                if let Some(b) = self.results.as_ref().and_then(|r| Baseline::of(&self.doc.project, r)) {
                    if ui.button("Pin as baseline").on_hover_text("Keeps these results for comparison: after a change (an analysis left out, a phase added, another fit) and Calculate, the change in Fe deficit, sum of yields, RMSE and every mode is shown under the tiles. For this session only.").clicked() {
                        self.status = format!("Pinned the {} fit as the baseline.", b.fit);
                        self.baseline = Some(b);
                    }
                }
                // Exports only when a fit came out: a report of errors helps nobody.
                if let Some(r) = self.results.as_ref().filter(|r| r.fits.iter().any(|f| f.1.is_ok())) {
                    ui.end_row();
                    if ui.button("Save report (CSV)").clicked()
                        && save_text(&self.named("mass_balance_report.csv"), project::csv(spots::report_rows(&self.doc, r))) {
                            self.status = "Report saved.".into();
                        }
                    if ui.button("Save workbook (Excel)").clicked() {
                        match xlsx::workbook(&self.doc, r) {
                            Ok(b) => {
                                if save_bytes(&self.named("mass_balance.xlsx"), b) {
                                    self.status = "Workbook saved.".into();
                                }
                            }
                            Err(e) => self.status = format!("Excel export failed: {e}"),
                        }
                    }
                    ui.separator();
                    if copy_button(ui, &mut self.copy_fmt, "Copy summary", "Yields, modes, sum of yields, RMSE and Fe deficit of the fit that feeds restoration, ready to paste into a manuscript.") {
                        ui.ctx().copy_text(copy::text(&copy::summary(&self.doc.project, r), self.copy_fmt));
                        self.status = format!("Summary table copied to the clipboard ({}).", copy::FORMATS[self.copy_fmt]);
                    }
                    if ui.button("Copy methods paragraph").on_hover_text("A paragraph for the Methods section, written from what this project used: the version and DOI of Modalyx, the phases and their analyses, the oxides fitted and their basis, the scales, Monte Carlo and the melt Fe3+/total Fe. Check it and edit it to your journal's style.").clicked() {
                        let left_out = self.doc.spots.iter().filter(|s| !s.include && self.doc.project.phases.iter().any(|e| !e.spots.is_empty() && e.choice == s.phase)).count();
                        ui.ctx().copy_text(copy::methods(&self.doc.project, r, left_out));
                        self.status = "Methods paragraph copied to the clipboard.".into();
                    }
                }
            });
            if self.auto && self.ran_on != key && !ui.input(|i| i.pointer.any_down()) && ui.memory(|m| m.focused().is_none()) {
                if let Some(mc) = self.results.as_ref().map(|r| r.mc.is_some()) {
                    let pair = self.pair;
                    self.calculate(mc);
                    self.pair = pair;
                }
            }
            let Some(r) = &self.results else {
                ui.add_space(8.0);
                let none = self.doc.project.phases.is_empty();
                let mut go = false;
                theme::card(ui, "No results yet", |ui| {
                    if none {
                        ui.label(NO_PHASES);
                        ui.add_space(4.0);
                        go = theme::primary(ui, "Go to Analyses").clicked();
                    } else {
                        ui.label("Press Calculate when the phases and the starting composition are entered.");
                    }
                });
                if go {
                    self.tab = Tab::Spots;
                }
                return;
            };
            ui.add_space(8.0);
            // Every fit failed for the same missing input: say once what is missing and where to enter it.
            if r.fits.iter().all(|f| f.1.is_err()) {
                let p = &self.doc.project;
                let (why, tab, go) = if !p.phases.iter().any(|e| e.phase.active) {
                    ("There are no active phases to fit. Name the phases of the analyses and press Build phase means on the Analyses page, or enter phase compositions on the Phases page.", Tab::Spots, "Go to Analyses")
                } else if let Err(e) = &r.bulk {
                    (e.as_str(), Tab::Charge, "Go to Charge")
                } else {
                    (r.fits[0].1.as_ref().err().map_or("", |e| e.as_str()), Tab::Phases, "Go to Phases")
                };
                let mut to = None;
                theme::card(ui, "Nothing to fit yet", |ui| {
                    ui.label(why);
                    ui.add_space(4.0);
                    if theme::primary(ui, go).clicked() {
                        to = Some(tab);
                    }
                });
                if let Some(t) = to {
                    self.tab = t;
                    ui.data_mut(|d| d.insert_temp(egui::Id::new("to the composition"), t == Tab::Charge));
                }
                return;
            }
            let mut list = None;
            for (name, ids) in spots::unreviewed(&self.doc) {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(ui.visuals().warn_fg_color, format!("The mean {name} holds {} still to review.", if ids.len() == 1 { "1 analysis".into() } else { format!("{} analyses", ids.len()) }));
                    if theme::link(ui, "Show").on_hover_text("Lists them on the Analyses page. Exclude them and build the phase means again, or write a Reason / note to keep them.").clicked() {
                        list = Some((format!("to review in the mean {name}"), ids));
                    }
                });
            }
            kpis(ui, &self.doc.project, r);
            if let Some(change) = self.baseline.as_ref().zip(Baseline::of(&self.doc.project, r)).map(|(b, now)| b.against(&now)) {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(change).color(theme::pal(ui).link));
                    if crate::theme::link(ui, "unpin").clicked() {
                        self.baseline = None;
                    }
                });
            }
            let mut jump = None;
            theme::card(ui, "", |ui| jump = show_results(ui, &self.doc.project, r, &mut self.pair, &mut self.drill, &mut self.export));
            ui.add_space(8.0);
            for (name, n) in project::melt_norms(&self.doc.project) {
                crate::theme::fold(format!("CIPW norm: {name}")).show(ui, |ui| {
                    egui::Grid::new(format!("cipw {name}")).striped(true).show(ui, |ui| {
                        theme::head(ui, "Normative mineral");
                        theme::head_num(ui, "wt.%");
                        ui.end_row();
                        for (k, m) in mb_core::cipw::MINERALS.iter().enumerate().filter(|(k, _)| n.wt[*k] != 0.0) {
                            ui.label(*m);
                            theme::num_cell(ui, format!("{:.2}", n.wt[k]));
                            ui.end_row();
                        }
                        for (l, v) in [("Total", n.total), ("An in plagioclase (mol%)", n.an), ("Mg# of the silicates", n.mg_sil), ("Differentiation index", n.di)] {
                            ui.strong(l);
                            theme::num_cell(ui, format!("{v:.2}"));
                            ui.end_row();
                        }
                    });
                });
            }
            if let Some((what, ids)) = list {
                self.show_list(what, ids);
            }
            if let Some(oxide) = jump {
                // The scatter of the Analyses page, with this oxide on the y axis (as the analyses report it).
                self.chart_on = true;
                self.chart_y = oxide;
                self.tab = Tab::Spots;
            }
        });
    }
}

/// A fit kept for comparison while trying changes ("Pin as baseline" on the Mass balance page).
/// Only for this session: it is not saved with the project.
#[derive(Clone)]
struct Baseline {
    fit: String,
    fe: Option<f64>,
    sum_y: f64,
    rmse: f64,
    /// Phase name and mode (fraction).
    modes: Vec<(String, f64)>,
}

impl Baseline {
    fn of(p: &Project, r: &Results) -> Option<Baseline> {
        let f = r.fits.iter().find(|(m, _)| *m == p.source)?.1.as_ref().ok()?;
        Some(Baseline { fit: p.source.label().to_string(), fe: f.fe_pct, sum_y: f.sum_y, rmse: f.rmse, modes: f.names.iter().cloned().zip(f.modes.iter().copied()).collect() })
    }

    /// The change from this baseline to `now`, in one sentence.
    fn against(&self, now: &Baseline) -> String {
        // Rounded first, so a change too small to show reads 0.0, not -0.0.
        let d = |v: f64, places: i32| {
            let k = 10f64.powi(places);
            format!("{:+.*}", places as usize, (v * k).round() / k + 0.0)
        };
        let fe = match (now.fe, self.fe) {
            (Some(a), Some(b)) => format!("Fe deficit {} % points", d(a - b, 2)),
            _ => "Fe deficit not comparable".into(),
        };
        let mut modes: Vec<String> = now
            .modes
            .iter()
            .map(|(n, m)| self.modes.iter().find(|o| o.0 == *n).map_or(format!("{n} new"), |o| format!("{n} {}", d(100.0 * (m - o.1), 1))))
            .collect();
        modes.extend(self.modes.iter().filter(|o| !now.modes.iter().any(|m| m.0 == o.0)).map(|o| format!("{} gone", o.0)));
        let fit = if now.fit == self.fit { String::new() } else { format!(", fit {} then", self.fit) };
        format!("Change from the pinned baseline{fit}: {fe}, sum of yields {}, RMSE {} wt.%; modes (wt.%) {}.", d(now.sum_y - self.sum_y, 3), d(now.rmse - self.rmse, 3), modes.join(", "))
    }
}

const UNWEIGHED: &str = "Every layer mass is still 1.00. Enter the weighed masses on the Charge page, or untick \"Loaded masses were weighed\" to solve the loads from the chemistry; the result depends on them.";

/// Headline numbers of the fit that feeds restoration, and its retained modes as bars.
fn kpis(ui: &mut egui::Ui, p: &Project, r: &Results) {
    let Some(f) = r.fits.iter().find(|(m, _)| *m == p.source).and_then(|(_, f)| f.as_ref().ok()) else { return };
    let c = theme::pal(ui);
    // With Monte Carlo of this fit, its 95 % interval sits under the number it qualifies.
    let under = match r.mc.as_ref().and_then(|m| m.as_ref().ok()).filter(|m| m.mode == p.source) {
        Some(m) => format!("95 %: {:.1} to {:.1} % ({})", m.fe_pct.lo95, m.fe_pct.hi95, match copy::varied(p) { (false, false, _) => "charge only", (_, _, true) => "phases, charge", _ => "phases only" }),
        None => format!("{:.3} g Fe per 100 g initial", f.fe_elem),
    };
    if p.charge.masses_untouched() {
        ui.colored_label(c.warn, UNWEIGHED);
        ui.add_space(4.0);
    }
    let doubt = project::doubt(p, f);
    let ok = doubt.is_none();
    let tiles = [
        (if f.fe_pct.is_some_and(|v| v < 0.0) { "Apparent Fe deficit (a gain)" } else { "Apparent Fe deficit" }.to_string(), f.fe_pct.map_or("n/a".into(), |v| format!("{v:.1} %")), under, c.iron, "Iron of the starting material that the phases of the run product do not account for, in % of the iron loaded. Negative means an apparent gain. Fe is never fitted, so this is a result, not a fitting parameter. After Monte Carlo, the 95 % interval under it carries the scatter of the analyses and the entered uncertainties only, not systematic errors."),
        ("Sum of yields".into(), format!("{:.3}", f.sum_y), if f.fe_pct.is_some_and(|v| v < 0.0) { "a little above 1 when Fe was gained" } else { "a little below 1 when Fe is missing" }.into(), c.teal, "g of all phases per g of starting material. Below 1: mass is missing (lost iron, volatiles, an unanalysed phase). Above 1: a composition or a phase is off."),
        ("Fit RMSE (wt.%)".into(), format!("{:.3}", f.rmse), format!("{} oxides; good: a few tenths or less", f.n_fit), c.blue, "Root mean square of calculated minus loaded, over the fitted oxides (those that are zero in the starting material and in every phase are not counted). It says how well the phases add up to the starting material; up to a few tenths of a wt.% is usual. Compare it with the analytical scatter of the phases: a much larger value means the phases do not add up to the starting material."),
        (format!("Fit ({})", p.source.label()), (if ok { "Solved" } else { "Check" }).into(), if ok { "check the residuals below".into() } else { doubt.unwrap_or_default().replace("the phases do not add up to the starting material", "the phases do not sum to the bulk") }, if ok { c.good } else { c.warn }, "The fit chosen under Fit settings: its numbers are in these tiles and are the ones to report. Solved means the calculation went through, not that the result is right. Check appears when the phases are not resolved, RMSE is above 1 wt.%, the sum of yields is outside 0.7 to 1.1, the phases hold more than twice the iron loaded, or two phases have the same name. Either way, look at the residuals and the comparison below."),
    ];
    // Framed tiles do not wrap in a wrapping row, and one that overflows widens the whole page: as many columns as fit instead.
    let n = match (ui.available_width() / 190.0) as usize { 0 | 1 => 1, 2 | 3 => 2, _ => 4 };
    let width = (ui.available_width() - ui.spacing().item_spacing.x * (n - 1) as f32) / n as f32;
    for row in tiles.chunks(n) {
        let tall = theme::note_height(ui, row.iter().map(|t| &t.2), width);
        ui.columns(n, |cols| {
            for (ui, (label, value, note, color, hover)) in cols.iter_mut().zip(row) {
                theme::kpi(ui, label, value, note, *color, tall).on_hover_text(*hover);
            }
        });
        ui.add_space(4.0);
    }
    ui.add_space(8.0);
    theme::card(ui, "Retained phase modes", |ui| {
        let cols = crate::spots::colours_of(&f.names, ui.visuals().dark_mode);
        for j in 0..f.names.len() {
            theme::bar(ui, &f.names[j], f.modes[j], &format!("{:.1} wt.%", 100.0 * f.modes[j]), cols[j]);
        }
    });
    ui.add_space(8.0);
}

/// Returns an oxide when its scatter on the Analyses page was asked for.
fn show_results(ui: &mut egui::Ui, p: &Project, r: &Results, pair: &mut (usize, usize), drill: &mut Option<String>, export: &mut Option<charts::Export>) -> Option<String> {
    let mut jump = None;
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
                        crate::theme::head(ui, h);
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
                    theme::bullet(ui, theme::sci(ui, &n.to_string()));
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
        return None;
    };
    ui.add_space(14.0);
    theme::section(ui, "Comparison of fits");
    ui.label(format!(
        "Report the {} fit: the one chosen under Fit settings, whose numbers are in the tiles above and in Copy summary. The other columns are checks: when they agree, the result does not hang on the choice of fit; when one disagrees, see Reading the result in the Manual.",
        p.source.label()
    ));
    ui.label("Yields are g phase per g initial mass and are not forced to sum to one. Retained modes are yields normalised afterwards. The Fe deficit is signed: a negative value is an apparent gain.");
    let cell = |ui: &mut egui::Ui, f: &Result<mb_core::balance::Fit, String>, get: &dyn Fn(&mb_core::balance::Fit) -> String| {
        match f {
            Ok(f) => theme::num_cell(ui, get(f)),
            Err(e) => theme::num_cell(ui, egui::RichText::new("-").weak()).on_hover_text(e),
        };
    };
    theme::wide(ui, "summary scroll", |ui| { egui::Grid::new("summary").striped(true).min_col_width(110.0).show(ui, |ui| {
        theme::head_name(ui, "Quantity");
        for (m, _) in &r.fits {
            if *m == p.source {
                let accent = theme::pal(ui).link;
                theme::num_cell(ui, egui::RichText::new(m.label()).font(theme::bold(12.0)).color(accent)).on_hover_text("The fit chosen under Fit settings: the one to report.");
            } else {
                crate::theme::head_num(ui, m.label());
            }
        }
        ui.end_row();
        let rows: Vec<(&str, Box<dyn Fn(&mb_core::balance::Fit) -> String>)> = vec![
            ("Status", Box::new(|f| if f.status == mb_core::balance::SOLVED && project::doubt(p, f).is_some() { "Check".into() } else { f.status.strip_suffix("; inspect fit").unwrap_or(&f.status).to_string() })),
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
            theme::row_name(ui, *label);
            for (_, f) in &r.fits {
                cell(ui, f, get.as_ref());
            }
            ui.end_row();
        }
        for j in 0..first.names.len() {
            theme::row_name(ui, format!("{} mode (wt.%)", first.names[j]));
            for (_, f) in &r.fits {
                cell(ui, f, &|f| format!("{:.3}", 100.0 * f.modes[j]));
            }
            ui.end_row();
        }
        for j in 0..first.names.len() {
            theme::row_name(ui, format!("{} yield", first.names[j]));
            for (_, f) in &r.fits {
                cell(ui, f, &|f| format!("{:.5}", f.y[j]));
            }
            ui.end_row();
        }
    }); theme::row_names(ui); });
    ui.label("The closed, Fe-included column is a comparator only: it imposes mass closure and so cannot test for a deficit.");
    for (m, f) in &r.fits {
        match f {
            Err(e) => {
                ui.colored_label(err, format!("{}: {e}", m.label()));
            }
            Ok(f) => {
                for n in f.notes.iter().filter(|n| !n.starts_with("Wet basis") || *m == Mode::Wet) {
                    theme::bullet(ui, theme::sci(ui, &format!("{}: {n}", m.label())));
                }
            }
        }
    }
    if let Some(f) = r.fits.iter().find(|(m, _)| *m == p.source).and_then(|(_, f)| f.as_ref().ok()) {
        ui.add_space(10.0);
        theme::section(ui, &format!("Oxide residuals of {}", p.source.label()));
        charts::residuals(ui, f, drill, export);
        if let Some(oxide) = drill.clone() {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("{oxide}: contribution of each phase"));
                if crate::theme::link(ui, "Show on the Analyses chart").on_hover_text("Opens the scatter of the Analyses page with this oxide on the y axis.").clicked() {
                    jump = Some(oxide.clone());
                }
                if crate::theme::link(ui, "close").clicked() {
                    *drill = None;
                }
            });
            charts::contributions(ui, f, &oxide);
        }
    }
    crate::theme::fold("Oxide residuals as a table").show(ui, |ui| {
        theme::wide(ui, "resid scroll", |ui| { egui::Grid::new("resid").striped(true).show(ui, |ui| {
            theme::head_name(ui, "Oxide");
            for (m, _) in &r.fits {
                crate::theme::head_num(ui, m.label());
            }
            ui.end_row();
            for i in 0..N {
                let name = theme::sci(ui, NAMES[i]);
                theme::row_name(ui, name);
                for (_, f) in &r.fits {
                    cell(ui, f, &|f| format!("{:+.4}{}", f.resid[i], if f.fitted[i] { " *" } else { "" }));
                }
                ui.end_row();
            }
            let minor: Vec<String> = r.fits.iter().find_map(|(_, f)| f.as_ref().ok()).map_or(vec![], |f| f.extra.iter().map(|e| e.name.clone()).collect());
            for (k, name) in minor.iter().enumerate() {
                theme::row_name(ui, name);
                for (_, f) in &r.fits {
                    cell(ui, f, &|f| f.extra.get(k).map_or(String::new(), |e| format!("{:+.4}{}", e.resid, if e.fitted { " *" } else { "" })));
                }
                ui.end_row();
            }
        }); theme::row_names(ui); });
        ui.weak("Calculated \u{2212} target; * = fitted.");
    });
    if let Some(x) = &r.restore {
        ui.add_space(14.0);
        theme::section(ui, &format!("Fe restoration from {} (conditional sensitivity model)", p.source.label()));
        match x {
            Err(e) => {
                ui.label(format!("Not run: {e}"));
            }
            Ok(x) => {
                let Some(f) = r.fits.iter().find(|(m, _)| *m == p.source).and_then(|(_, f)| f.as_ref().ok()) else { return jump };
                ui.label(theme::sci(ui, &format!(
                    "{}. Restored melt FeOT/MgO {:.6} (analytic root {:.6}); Fe closure {} (restored iron minus loaded iron: near zero means the restoration accounts for all of it). Non-Fe inventories are held fixed; this is not a recovered equilibrium assemblage.",
                    x.status, x.z, x.z_direct, if x.fe_closure.abs() < 1e-12 { "0".to_string() } else { format!("{:.1e}", x.fe_closure) }
                )));
                theme::wide(ui, "restore scroll", |ui| { egui::Grid::new("restore").striped(true).show(ui, |ui| {
                    for h in ["Phase", "k (total Fe)", "K_D (Fe2+-Mg)", "Equilibrium K_D", "Measured FeOT", "Restored FeOT", "Fe added per old mass", "Measured mode (wt.%)", "Restored mode (wt.%)"] {
                        if h == "Phase" {
                            theme::head_name(ui, h);
                        } else if h == "Equilibrium K_D" {
                            crate::theme::head(ui, h);
                        } else {
                            let r = crate::theme::head_num(ui, h);
                            if h == "Measured FeOT" {
                                r.on_hover_text(theme::sci(ui, "As the fit uses it. The Dry_MB fit leaves out H2O and CO2 and brings each phase to 100 wt.%, so the value can differ a little from the mean on the Phases page."));
                            }
                        }
                    }
                    ui.end_row();
                    for j in 0..f.names.len() {
                        theme::row_name(ui, &f.names[j]);
                        // The melt is the reference of k and K_D: its own values are 1 by definition.
                        if p.melt == Some(f.idx[j]) {
                            theme::num_cell(ui, "melt").on_hover_text(theme::sci(ui, "k and K_D compare each mineral with the melt, so the melt itself has none."));
                            theme::num_cell(ui, "-");
                            ui.label("");
                        } else {
                        theme::num_cell(ui, format!("{:.4}", x.k[j]));
                        // k uses total Fe; with the melt's Fe3+/total Fe it becomes the Fe2+-Mg exchange coefficient, which is what the published ranges are for.
                        let kd = project::kd_fe2(p, x.k[j]);
                        theme::num_cell(ui, format!("{kd:.4}")).on_hover_text(theme::sci(ui, &format!("k / (1 \u{2212} melt Fe3+/total Fe), with melt Fe3+/total Fe = {} (Fit settings). Fe3+ in the mineral is neglected.", p.cipw_fe3)));
                        match p.phases.iter().find(|e| e.phase.name == f.names[j]).and_then(|e| qc::kd_check(&e.choice, kd)) {
                            Some((word, mid, half, source)) => {
                                let col = if word == "within" { theme::pal(ui).good } else { ui.visuals().warn_fg_color };
                                ui.colored_label(col, format!("{word} {mid:.2} \u{b1} {half:.2}")).on_hover_text(theme::sci(ui, &format!(
                                    "Fe-Mg exchange between this mineral and the melt at equilibrium: K_D = {mid:.2} \u{b1} {half:.2} ({source}).\nCompared with the Fe2+-corrected K_D of this row. If the melt's Fe3+/total Fe is not known, leave it at zero: a value below the range can then still be equilibrium, while one above it is not explained by Fe3+.\nA mismatch points to disequilibrium, quench growth, or Fe lost from the melt after the crystals formed."
                                )));
                            }
                            None => {
                                ui.label("");
                            }
                        }
                        }
                        theme::num_cell(ui, format!("{:.3}", f.comps[j][comp::FE]));
                        theme::num_cell(ui, format!("{:.3}", x.comps[j][comp::FE]));
                        theme::num_cell(ui, format!("{:+.3}", x.delta[j]));
                        theme::num_cell(ui, format!("{:.3}", 100.0 * f.modes[j]));
                        theme::num_cell(ui, format!("{:.3}", 100.0 * x.modes[j]));
                        ui.end_row();
                    }
                }); theme::row_names(ui); });
                for n in project::exchange_notes(p) {
                    theme::bullet(ui, theme::sci(ui, &n.to_string()));
                }
            }
        }
    }
    charts::rhodes(ui, p, export);
    if let Some((implied, by_diff)) = project::melt_volatiles(p, r) {
        ui.add_space(14.0);
        theme::section(ui, "Melt volatile budget");
        ui.label(theme::sci(ui, &format!(
            "If the melt holds all H2O and CO2 of the charge, it contains {implied:.2} wt.% volatiles. The melt analysis leaves {by_diff:.2} wt.% by difference (100 \u{2212} total)."
        )));
        ui.label(theme::sci(ui, "The first value is an upper bound when hydrous minerals, carbonate or a fluid are present. A by-difference value well below it points to volatile loss or a fluid phase; well above it, to unanalysed elements, Fe3+ or beam damage."));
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
                ui.label(egui::RichText::new("The intervals carry the scatter of the analyses and the entered uncertainties of the starting composition and the weighing. They do not carry systematic errors: calibration, a misnamed or mixed analysis, an unanalysed phase. The true value can lie outside them; a test on synthetic data with a known answer shows how far.").color(theme::pal(ui).weak));
                theme::wide(ui, "mc scroll", |ui| { egui::Grid::new("mc").striped(true).spacing(ui.spacing().item_spacing + egui::vec2(12.0, 0.0)).show(ui, |ui| {
                    theme::head_name(ui, "Quantity");
                    for h in ["Median", "68 % interval", "95 % interval"] {
                        crate::theme::head_num(ui, h);
                    }
                    ui.end_row();
                    let mut row = |name: String, q: &mb_core::mc::Quant, k: f64| {
                        theme::row_name(ui, name);
                        theme::num_cell(ui, format!("{:.3}", k * q.median));
                        theme::num_cell(ui, format!("{:.3} to {:.3}", k * q.lo68, k * q.hi68));
                        theme::num_cell(ui, format!("{:.3} to {:.3}", k * q.lo95, k * q.hi95));
                        ui.end_row();
                    };
                    for j in 0..m.names.len() {
                        row(format!("{} mode (wt.%)", m.names[j]), &m.modes[j], 100.0);
                    }
                    row("Sum of yields".into(), &m.sum_y, 1.0);
                    row("Fe deficit (%)".into(), &m.fe_pct, 1.0);
                }); theme::row_names(ui); });
                for n in &m.notes {
                    theme::bullet(ui, theme::sci(ui, &n.to_string()));
                }
                ui.add_space(6.0);
                charts::monte_carlo(ui, m, pair, export);
            }
        }
    }
    jump
}

fn ui_about(ui: &mut egui::Ui) {
    theme::section(ui, theme::APP_NAME);
    ui.label(format!("Version {}. Author: Kishan Tiwari (kishantiwari@iitkgp.ac.in).", env!("CARGO_PKG_VERSION")));
    ui.label("Free software under the MIT License. To cite it: Tiwari, K. (2027), Modalyx, doi:10.5281/zenodo.24786204 (all versions); the DOI of each version is on the website. When the phase suggestions are used, cite Tiwari & Ghosh (2026) too, named below.");
    #[cfg(not(target_arch = "wasm32"))]
    update::ui(ui);
    // The browser version: say when its files are kept (web/sw.js is in charge of the page).
    #[cfg(target_arch = "wasm32")]
    {
        let get = |o: &eframe::wasm_bindgen::JsValue, k: &str| js_sys::Reflect::get(o, &k.into()).ok();
        if web_sys::window().and_then(|w| get(&w, "navigator")).and_then(|n| get(&n, "serviceWorker")).and_then(|s| get(&s, "controller")).is_some_and(|c| c.is_object()) {
            ui.label("Ready for offline use: this browser keeps a copy of Modalyx, so the page opens without a connection.");
        }
    }
    ui.separator();
    // Each method: a heading, its equations on lines of their own, then what the symbols mean.
    let head = |ui: &mut egui::Ui, t: &str| {
        ui.add_space(10.0);
        ui.label(theme::sci_strong(ui, t));
    };
    let eq = |ui: &mut egui::Ui, t: &str| {
        ui.horizontal(|ui| {
            ui.add_space(28.0);
            ui.add(egui::Label::new(theme::sci_job(t, 15.0, ui.visuals().strong_text_color(), false)).wrap());
        });
    };
    let text = |ui: &mut egui::Ui, t: &str| drop(ui.add(egui::Label::new(theme::sci(ui, t)).wrap()));
    head(ui, "Conserved-oxide fit");
    eq(ui, "B_{i} = \u{3a3}_{j} y_{j} C_{ij}");
    eq(ui, "minimise  \u{3a3}_{i} [ (\u{3a3}_{j} y_{j} C_{ij} \u{2212} B_{i}) / a_{i} ]^{2},   y_{j} \u{2265} 0");
    text(ui, "B_{i}: oxide i of the starting bulk; C_{ij}: oxide i of phase j; y_{j}: yield of phase j, in g per g of starting material; a_{i}: scale of oxide i (Fit settings). Only the selected non-Fe oxides are fitted. The sum of yields is not constrained when a deficit is estimated.");
    head(ui, "Apparent Fe deficit");
    eq(ui, "D = B_{FeOT} \u{2212} \u{3a3}_{j} y_{j} C_{FeOT,j}");
    eq(ui, "D (%) = 100 D / B_{FeOT}        Fe (g per 100 g) = D \u{d7} 55.845 / 71.844");
    text(ui, "FeOT is total iron as FeO. Fe is never fitted, so D is a result of the fit, not a parameter of it; a negative D is an apparent gain.");
    head(ui, "Normalised fits");
    eq(ui, "q_{j} \u{2265} 0,   \u{3a3}_{j} q_{j} = 1,   y_{j} = q_{j} S_{B} / S_{j}");
    text(ui, "Dry_MB normalises all 12 dry rows to 100 before excluding Fe. Selected_norm closes the chosen oxides to 100 and solves for q_{j}; S_{B} and S_{j} are the sums of the chosen oxides in the bulk and in phase j.");
    head(ui, "Fe restoration");
    eq(ui, "k_{j} = (FeOT/MgO)_{j} / (FeOT/MgO)_{melt}");
    eq(ui, "R_{j} = k_{j} z MgO_{j},    \u{3a3}_{j} y_{j} R_{j} = B_{FeOT}");
    text(ui, "z: restored FeOT/MgO of the melt, found by 60 bisections and checked against the analytic root; R_{j}: restored FeOT of phase j per gram of its old mass. Non-Fe inventories stay fixed: this is a conditional sensitivity model, not a recovered equilibrium assemblage.");
    head(ui, "Equilibrium checks");
    eq(ui, "K_D(Fe2+\u{2013}Mg) = k / (1 \u{2212} Fe3+/\u{3a3}Fe of the melt)");
    text(ui, "Compared with Roeder & Emslie (1970) and Putirka (2008), and for garnet with Walter (1998) and Grove et al. (2013); plagioclase\u{2013}melt K_D(Ca\u{2013}Na) with the guide values of Sisson & Grove (1993). Fe3+ in the mineral is neglected.");
    head(ui, "Fe3+ from stoichiometry (Droop 1987)");
    eq(ui, "Fe3+ = 2X (1 \u{2212} T/S)");
    text(ui, "Cations per formula unit, with X oxygens, T ideal cations and S cations calculated from the analysis: pyroxenes X = 6, T = 4; garnets 12, 8; spinels 4, 3. An estimate shown with the formula; the balance always uses total iron.");
    head(ui, "Layered and sandwich charges");
    text(ui, "The whole-charge bulk sums the weighed component masses before normalising. Unknown load fractions are solved jointly with the yields and reported with their feasible range.");
    head(ui, "Phase suggestions and the total rule");
    text(ui, "The cations of each analysis are compared with the sites of each mineral formula first; what is left is ranked by the percentile bands of the RockMin ID mineral reference (rockminid.github.io). When the suggestions are used, cite Tiwari & Ghosh (2026). Nominally anhydrous minerals need a total of 98.5\u{2013}101.5 wt.% inclusive, as reported; hydrous and carbonate minerals, melts and fluids have no total threshold.");
    head(ui, "Monte Carlo");
    text(ui, "Phase means are resampled from their analyses and typed phases varied by their entered standard deviations; the starting bulk is varied with the entered standard deviations of the starting compositions and of the weighed masses. The intervals carry these scatters only, not systematic errors.");
    head(ui, "Sources");
    for r in [
        "Albar\u{e8}de & Provost (1977): petrological mass balance and its error treatment.",
        "Bryan, Finger & Chayes (1969): least-squares mixing.",
        "Droop (1987): ferric iron from stoichiometry.",
        "Iglewicz & Hoaglin (1993): the modified z-score for outliers.",
        "Prissel, Olive & Krawczynski (2023): mass balance and its uncertainty; iron loss from a fit without iron (Appendix E5).",
        "Ratajeski & Sisson (1999): iron loss to capsules.",
        "Roeder & Emslie (1970), Putirka (2008), Walter (1998) and Grove et al. (2013): Fe\u{2013}Mg exchange between minerals and melt.",
        "Sisson & Grove (1993): Ca\u{2013}Na exchange between plagioclase and hydrous melt.",
        "Whitney & Evans (2010): mineral abbreviations of the P\u{2013}T diagram.",
        "Le Bas et al. (1986, 1992): the total alkali\u{2013}silica (TAS) diagram. Morimoto (1988): pyroxene names. Deer, Howie & Zussman (1992): feldspar names.",
        "Tiwari & Ghosh (2026), SoftwareX 36, 103264, doi:10.1016/j.softx.2026.103264: the RockMin ID mineral reference behind the phase suggestions.",
    ] {
        theme::bullet(ui, theme::sci(ui, r));
    }
}

impl App {
    /// The first table waiting: its columns and what each is read as, before anything is imported.
    fn ui_preview(&mut self, ctx: &egui::Context) {
        let Some(p) = self.preview.first() else { return };
        let mut choice = None;
        egui::Modal::new(egui::Id::new("check the columns")).frame(theme::dialog(ctx)).show(ctx, |ui| {
            ui.set_max_width(460.0_f32.min(ctx.screen_rect().width() - 48.0));
            let c = theme::pal(ui);
            ui.label(egui::RichText::new("Check the columns before import").font(theme::bold(16.0)));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(format!("{}: {}", file_name(&p.name), spots::count(p.spots.len()))).strong());
            if let Some(s) = p.spots.first() {
                ui.label(egui::RichText::new(format!("First analysis: {}, total {:.2} wt.%", s.id(), s.total)).color(c.weak));
            }
            ui.add_space(6.0);
            // Both lists scroll, so that a wide worksheet does not push the buttons off the screen.
            let room = ctx.screen_rect().height() - 420.0;
            egui::ScrollArea::vertical().id_salt("read").max_height(room.clamp(120.0, 320.0)).show(ui, |ui| {
                egui::Grid::new("preview columns").striped(true).spacing([24.0, 3.0]).show(ui, |ui| {
                    crate::theme::head(ui, "Column in the file");
                    crate::theme::head(ui, "Read as");
                    ui.end_row();
                    for (h, role) in p.cols.iter().filter(|x| !x.1.is_empty()) {
                        ui.label(h);
                        ui.label(theme::sci(ui, role));
                        ui.end_row();
                    }
                });
            });
            let has = |n: &str| p.cols.iter().any(|x| x.1.to_ascii_lowercase().starts_with(n));
            let total = has("feot") || has("feo*") || has("feo(") || has("fe2o3t") || has("fe2o3(");
            if total && (has("feo ") || has("fe2o3 ")) {
                ui.label(theme::sci_job("Total iron stands beside FeO or Fe2O3: where an analysis has the total, only the total is taken.", 14.0, c.warn, false));
            } else if has("fe2o3") && has("feo ") {
                ui.label(theme::sci_job("FeO and Fe2O3 are both present: iron is summed as FeOT = FeO + 0.89981 \u{d7} Fe2O3.", 14.0, c.warn, false));
            } else if has("fe2o3") {
                ui.label(theme::sci_job("Iron is reported as Fe2O3: it is converted to FeOT (\u{d7} 0.89981).", 14.0, c.warn, false));
            }
            if !p.cols.iter().any(|x| x.1 == "reported total") {
                ui.label(egui::RichText::new("No Total column: the total is the sum of the oxide columns.").color(c.weak));
            }
            let odd: Vec<String> = p.spots.iter().filter(|s| !s.unread.is_empty()).map(|s| format!("{}: {}", s.id(), s.unread.join(", "))).collect();
            if !odd.is_empty() {
                let more = if odd.len() > 5 { format!("; and {} more", odd.len() - 5) } else { String::new() };
                ui.add(egui::Label::new(egui::RichText::new(format!("Cells without a number count as 0, and their analyses are marked to review. {}{more}.", odd[..odd.len().min(5)].join("; "))).color(c.warn)).wrap());
            }
            let ignored: Vec<&str> = p.cols.iter().filter(|x| x.1.is_empty()).map(|x| x.0.as_str()).collect();
            if !ignored.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new("Not read (no oxide wt.% column, or the second one of an oxide):").color(c.weak));
                egui::ScrollArea::vertical().id_salt("not read").max_height(76.0).show(ui, |ui| ui.add(egui::Label::new(ignored.join(", ")).wrap()));
            }
            ui.add_space(8.0);
            theme::actions(ui, |ui| {
                if theme::primary(ui, "Import").clicked() {
                    choice = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    choice = Some(false);
                }
            });
        });
        let key = |k| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        if key(egui::Key::Escape) {
            choice = Some(false);
        } else if key(egui::Key::Enter) && choice.is_none() {
            choice = Some(true);
        }
        if let Some(go) = choice {
            let p = self.preview.remove(0);
            if go {
                self.add_spots(p.spots);
                self.tab = Tab::Spots;
            } else {
                self.status = format!("{} was not imported.", file_name(&p.name));
            }
        }
    }
}

impl eframe::App for App {
    /// A normal end: what is unsaved now was given up in the question before closing.
    #[cfg(not(target_arch = "wasm32"))]
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.forget_copy();
        if let Some(f) = look_file() {
            let _ = f.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(f, self.look.text());
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok((what, name, body)) = self.rx.try_recv() {
            match what {
                // Shown first, imported on the user's go-ahead (`ui_preview`).
                Pick::Table if is_picture(&name) => self.add_picture(&name, &body),
                Pick::Table => match table_preview(&name, &body) {
                    Ok(p) => self.preview.push(p),
                    Err(e) => self.status = e,
                },
                Pick::Project => match serde_json::from_slice::<Doc>(&body) {
                    Ok(mut doc) => {
                        rehint(&mut doc);
                        self.doc = doc;
                        self.results = None;
                        self.fresh_view();
                        self.saved = self.snapshot();
                        self.recalculate();
                        self.status = format!("Opened {}.{}", file_name(&name), if self.results.is_some() { " Calculated; Monte Carlo runs on request." } else { "" });
                        // A run opened from the series may have no file of its own (a saved series): Save then asks for one.
                        if std::path::Path::new(&name).is_absolute() {
                            self.opened(&name);
                        } else {
                            self.path = None;
                        }
                        if self.tab == Tab::Series {
                            self.tab = Tab::Phases;
                        }
                    }
                    Err(e) => self.status = not_a_project(&name, &e),
                },
                Pick::Series => self.add_run(&name, &body),
                #[cfg(target_arch = "wasm32")]
                Pick::Folder if name.is_empty() => {
                    let (mut spots, mut images) = (vec![], vec![]);
                    read_files(std::mem::take(&mut self.folder), &mut spots, &mut images);
                    self.add_folder(spots, images);
                }
                #[cfg(target_arch = "wasm32")]
                Pick::Folder => self.folder.push((name, body)),
            }
        }
        // Chart and picture export: drawn from the numbers, so nothing here depends on what the window shows.
        match self.export.take() {
            Some(charts::Export::Data(name, text)) => {
                if save_text(&name, text) {
                    self.status = format!("{name} saved.");
                }
            }
            Some(charts::Export::Png(name, drawing, scale, mm)) => match svg::png(&drawing, scale, mm) {
                Ok(bytes) => {
                    if save_bytes(&name, bytes) {
                        self.status = format!("{name} saved.");
                    }
                }
                Err(e) => self.status = format!("Cannot draw {name}: {e}"),
            },
            None => {}
        }
        let title = match &self.path {
            Some(p) => format!("{}{} - {}", file_name(p), if self.dirty { " *" } else { "" }, theme::APP_NAME),
            None => theme::APP_NAME.to_string(),
        };
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(s) = WRITTEN.take() {
            self.status = s;
        }
        #[cfg(target_arch = "wasm32")]
        for (name, ok) in DOWNLOADED.with(|d| std::mem::take(&mut *d.borrow_mut())) {
            self.status = if ok { format!("Saved {name} to the browser's downloads.") } else { format!("{name} was not saved: the browser did not take the download.") };
            if ok && name.ends_with(PROJECT_EXT) {
                self.saved = std::mem::take(&mut self.saving);
                self.dirty = self.snapshot() != self.saved;
                // Save first was pressed: go on with what was asked for.
                if let Some(what) = self.confirm.take_if(|_| !self.dirty) {
                    self.proceed(what, ctx);
                }
            }
        }
        // Unsaved changes: compared about once a second, and again whenever an action would discard them.
        let now = ctx.input(|i| i.time);
        if now - self.checked > 0.5 && !ctx.input(|i| i.pointer.any_down()) {
            self.checked = now;
            self.track(ctx.wants_keyboard_input());
        } else {
            // The last change is noted too when nothing else moves the window on.
            ctx.request_repaint_after(std::time::Duration::from_millis(600));
        }
        // Ctrl+Z inside a text field belongs to that field.
        if ctx.memory(|m| m.focused().is_none()) {
            // Cells copied from a spreadsheet, pasted on the Analyses page: a table without a file.
            if self.tab == Tab::Spots && self.preview.is_empty() && self.confirm.is_none() {
                if let Some(t) = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Paste(t) = e { Some(t.clone()) } else { None })) {
                    match table_preview("pasted table", t.as_bytes()) {
                        Ok(p) => self.preview.push(p),
                        Err(e) => self.status = e,
                    }
                }
            }
            let key = |m: egui::Modifiers, k: egui::Key| ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(m, k)));
            if key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z) || key(egui::Modifiers::COMMAND, egui::Key::Y) {
                self.step(false);
            } else if key(egui::Modifiers::COMMAND, egui::Key::Z) {
                self.step(true);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Questionmark)) {
                self.keys_help = !self.keys_help;
            }
        }
        let mut open = self.keys_help;
        egui::Window::new("Keyboard shortcuts").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            egui::Grid::new("keys").num_columns(2).spacing([18.0, 5.0]).show(ui, |ui| {
                for (k, what) in KEYS {
                    ui.label(egui::RichText::new(theme::keys(k)).strong());
                    ui.label(what);
                    ui.end_row();
                }
            });
            ui.weak("Single keys work when no box is being typed in.");
        });
        self.keys_help = open;
        if ctx.input(|i| i.viewport().close_requested()) && !self.quit {
            let unsaved = self.snapshot() != self.saved;
            if unsaved || self.loose_run().is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.confirm = Some(if unsaved { Pending::Close } else { Pending::CloseSeries });
            }
        }
        if ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::S))) {
            self.save_project(true);
        }
        let pressed = |k: egui::Key| ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, k)));
        if pressed(egui::Key::S) {
            self.save_project(false);
        }
        if pressed(egui::Key::O) {
            self.request(Pending::Open, ctx);
        }
        if pressed(egui::Key::Enter) {
            self.calculate(false);
            self.tab = Tab::Results;
        }
        for (k, tab) in [(egui::Key::Num1, Tab::Spots), (egui::Key::Num2, Tab::Images), (egui::Key::Num3, Tab::Phases), (egui::Key::Num4, Tab::Charge), (egui::Key::Num5, Tab::Results), (egui::Key::Num6, Tab::Series)] {
            if pressed(k) {
                self.tab = tab;
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.tab = Tab::Manual;
        }
        self.ui_preview(ctx);
        self.ui_spot_questions(ctx);
        if let Some(what) = self.confirm.clone() {
            let mut choice = None;
            egui::Modal::new(egui::Id::new("unsaved changes")).frame(theme::dialog(ctx)).show(ctx, |ui| {
                ui.set_max_width(380.0_f32.min(ctx.screen_rect().width() - 48.0));
                ui.label(egui::RichText::new("Unsaved changes").font(theme::bold(16.0)));
                ui.add_space(4.0);
                ui.label(match what {
                    Pending::CloseSeries => format!("{} was added to the run series from the open project and is in no file. Closing now loses it.", self.loose_run().unwrap_or("A run")),
                    Pending::Close => "The project has changes that are not saved. Closing now discards them.".into(),
                    Pending::New => "The project has changes that are not saved. Starting a new one discards them.".into(),
                    _ => "The project has changes that are not saved. Opening another project discards them.".into(),
                });
                ui.add_space(8.0);
                theme::actions(ui, |ui| {
                    if theme::primary(ui, if what == Pending::CloseSeries { "Save series first" } else { "Save first" }).clicked() {
                        choice = Some(1);
                    }
                    if ui.button("Cancel").clicked() {
                        choice = Some(0);
                    }
                    if ui.add(theme::danger(ui, if what == Pending::CloseSeries { "Close anyway" } else { "Discard changes" })).clicked() {
                        choice = Some(2);
                    }
                });
            });
            if choice.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                choice = Some(0);
            }
            match choice {
                Some(1) if what == Pending::CloseSeries => {
                    self.save_series();
                    if self.loose_run().is_none() {
                        self.confirm = None;
                        self.proceed(what, ctx);
                    }
                }
                Some(1) => {
                    self.save_project(false);
                    if self.snapshot() == self.saved {
                        self.confirm = None;
                        self.proceed(what, ctx);
                    }
                }
                Some(2) => {
                    self.confirm = None;
                    self.proceed(what, ctx);
                }
                Some(_) => self.confirm = None,
                None => {}
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (rect, max, min) = ctx.input(|i| (i.viewport().inner_rect, i.viewport().maximized == Some(true), i.viewport().minimized == Some(true)));
            (self.look.dark, self.look.zoom) = (self.dark, ctx.zoom_factor());
            if !min {
                self.look.max = max;
            }
            // The size to come back to is the one before the window filled the screen.
            if let Some(r) = rect.filter(|_| !min && !max) {
                self.look.size = (r.size() * ctx.zoom_factor()).into();
            }
        }
        if self.styled != Some(self.dark) {
            theme::apply(ctx, self.dark);
            self.styled = Some(self.dark);
        }
        // A session folder, a project or a table dropped on the window is opened;
        // on the Run series page a dropped project joins the series instead.
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            #[cfg(not(target_arch = "wasm32"))]
            let (name, bytes) = {
                let Some(path) = f.path else { continue };
                if path.is_dir() {
                    let (mut spots, mut images) = (vec![], vec![]);
                    read_folder(&path, &mut spots, &mut images);
                    self.add_folder(spots, images);
                    continue;
                }
                let b = match std::fs::read(&path) {
                    Ok(b) => b,
                    Err(e) => {
                        self.status = format!("Cannot read {}: {e}.", path.display());
                        continue;
                    }
                };
                (path.display().to_string(), b)
            };
            #[cfg(target_arch = "wasm32")]
            let (name, bytes) = {
                let Some(b) = f.bytes else { continue };
                (f.name.clone(), b.to_vec())
            };
            let lower = name.to_ascii_lowercase();
            match [".json", ".modalyx", ".modalyx-series"].iter().any(|e| lower.ends_with(e)) {
                true if self.tab == Tab::Series || lower.ends_with(".modalyx-series") => drop(self.tx.send((Pick::Series, name, bytes))),
                // A dropped project replaces the open one: ask first when there are unsaved changes.
                true => self.request(Pending::Dropped(name, bytes), ctx),
                false => drop(self.tx.send((Pick::Table, name, bytes))),
            }
        }
        let c = theme::palette(self.dark);
        let small = |t: &str| egui::RichText::new(t).size(11.0).color(c.weak);
        // A narrow window (a phone): the sidebar becomes a menu that covers the page, opened from a top bar.
        let narrow = ctx.screen_rect().width() < 720.0;
        let shown = self.tab;
        if narrow {
            egui::TopBottomPanel::top("menu bar").frame(egui::Frame::new().fill(c.panel).inner_margin(egui::Margin::symmetric(12, 8))).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(if self.menu { "Close menu" } else { "Menu" }).clicked() {
                        self.menu = !self.menu;
                    }
                    ui.label(egui::RichText::new(theme::APP_NAME).font(theme::bold(17.0)));
                });
            });
        }
        let width = if narrow { ctx.screen_rect().width() } else { 236.0 };
        egui::SidePanel::left("nav").exact_width(width).resizable(false).frame(egui::Frame::new().fill(c.panel).inner_margin(egui::Margin::same(14))).show_animated(ctx, !narrow || self.menu, |ui| {
          // Scrolls when the window is too short for the workflow list and the project actions together.
          // Closer rows first, so that a small window shows them all.
          let tight = ui.available_height() < 724.0;
          let h = ui.available_height().max(if tight { 640.0 } else { 724.0 });
          egui::ScrollArea::vertical().show(ui, |ui| ui.allocate_ui(egui::vec2(ui.available_width(), h), |ui| {
            if tight {
                ui.spacing_mut().item_spacing.y = 3.0;
            }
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
                .map_or(String::new(), |v| if self.stale() { "recalculate".into() } else { if v.abs() < 1000.0 { format!("Fe {v:.1} %") } else { "check".into() } });
            let count = |n: usize| if n == 0 { String::new() } else { n.to_string() };
            let [qa_spots, qa_images, qa_balance] = self.qa(&c);
            for (t, badge, label, note, flag) in [
                (Tab::Spots, "1", "Analyses", if self.doc.spots.is_empty() { String::new() } else { format!("{included}/{}", self.doc.spots.len()) }, qa_spots),
                (Tab::Images, "2", "Images", count(self.doc.images.len()), qa_images),
                (Tab::Phases, "3", "Phases", count(self.doc.project.phases.len()), None),
                (Tab::Charge, "4", "Charge", String::new(), None),
                (Tab::Results, "5", "Mass balance", fe, qa_balance),
                (Tab::Series, "6", "Run series", count(self.series.len()), None),
            ] {
                if theme::nav(ui, self.tab == t, badge, label, &note, flag) {
                    self.tab = t;
                }
            }
            ui.add_space(12.0);
            ui.label(small("REFERENCE"));
            if theme::nav(ui, self.tab == Tab::Manual, "?", "Manual", "", None) {
                self.tab = Tab::Manual;
            }
            if theme::nav(ui, self.tab == Tab::About, "i", "Methods", "", None) {
                self.tab = Tab::About;
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                let wide = |ui: &mut egui::Ui, t: &str| ui.add(theme::side_action(t));
                // Two to a row, so the whole sidebar fits a 768-pixel screen.
                let half = |ui: &mut egui::Ui, t: &str| ui.add_sized([(ui.available_width() - ui.spacing().item_spacing.x) / 2.0, 28.0], theme::side_action(t));
                ui.horizontal(|ui| {
                    if half(ui, if self.dark { "Light theme" } else { "Dark theme" }).clicked() {
                        self.dark = !self.dark;
                        #[cfg(target_arch = "wasm32")]
                        web::keep_theme(self.dark);
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if half(ui, "Updates").on_hover_text("Check for updates: asks modalyx-geo.vercel.app for the newest version number and shows the answer on the Methods page. Nothing is sent.").clicked() {
                        update::check(ctx);
                        self.tab = Tab::About;
                    }
                    #[cfg(target_arch = "wasm32")]
                    if half(ui, "Website").on_hover_text("Downloads for Windows, macOS and Linux, the manual and how to cite Modalyx.").clicked() {
                        ctx.open_url(egui::OpenUrl::same_tab("../"));
                    }
                });
                ui.horizontal(|ui| {
                    if half(ui, "Demo session").on_hover_text("Load demo session: a synthetic microprobe session, 25 analyses and one BSE image, to try the whole workflow.").clicked() {
                        self.request(Pending::Demo, ctx);
                    }
                    if half(ui, "Example").on_hover_text("Load synthetic example: a two-phase mass balance with a known answer.").clicked() {
                        self.request(Pending::Example, ctx);
                    }
                });
                #[cfg(target_arch = "wasm32")]
                if wide(ui, "Save project").on_hover_text(theme::keys("Ctrl+S")).clicked() {
                    self.save_project(false);
                }
                #[cfg(not(target_arch = "wasm32"))]
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                    let to = self.path.as_deref().map_or("Asks for a file the first time.".to_string(), |p| format!("Writes {p}."));
                    if ui.add_sized([w, 28.0], theme::side_action("Save")).on_hover_text(format!("{}. {to}", theme::keys("Ctrl+S"))).clicked() {
                        self.save_project(false);
                    }
                    if ui.add_sized([w, 28.0], theme::side_action("Save as")).on_hover_text(theme::keys("Ctrl+Shift+S. Saves under another name.")).clicked() {
                        self.save_project(true);
                    }
                });
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                    let undo = !self.undo.is_empty();
                    if ui.add_enabled_ui(undo, |ui| ui.add_sized([w, 28.0], theme::side_action("Undo"))).inner.on_hover_text(theme::keys("Ctrl+Z")).clicked() {
                        self.step(true);
                    }
                    let redo = !self.redo.is_empty();
                    if ui.add_enabled_ui(redo, |ui| ui.add_sized([w, 28.0], theme::side_action("Redo"))).inner.on_hover_text(theme::keys("Ctrl+Y or Ctrl+Shift+Z")).clicked() {
                        self.step(false);
                    }
                });
                if !self.recent.is_empty() {
                    let mut open = None;
                    // drawn like the other sidebar actions, its list in a popup below it
                    let r = ui.add(theme::side_action("Open recent"));
                    let id = ui.make_persistent_id("open recent");
                    if r.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(id));
                    }
                    egui::popup_below_widget(ui, id, &r, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                        for (k, p) in self.recent.iter().enumerate() {
                            if theme::item(ui, false, file_name(p)).on_hover_text(p).clicked() {
                                open = Some(k);
                            }
                        }
                    });
                    if let Some(k) = open {
                        self.request(Pending::Recent(k), ctx);
                    }
                }
                if wide(ui, "Open project").on_hover_text(theme::keys("Ctrl+O")).clicked() {
                    self.request(Pending::Open, ctx);
                }
                if wide(ui, "New project").on_hover_text("Starts the next charge with everything empty and no file name. Keep one project per charge.").clicked() {
                    self.request(Pending::New, ctx);
                }
                ui.label(small("PROJECT"));
            });
          }));
        });
        if self.tab != shown {
            self.menu = false;
        }
        egui::TopBottomPanel::bottom("status")
            .frame(egui::Frame::new().fill(c.panel).inner_margin(egui::Margin::symmetric(18, 6)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // The shortcuts give way to the message in a narrow window.
                        if ui.available_width() > 1100.0
                            && ui.add(egui::Label::new(egui::RichText::new(theme::keys("Ctrl+S save   Ctrl+Z undo   Ctrl+Y redo   Ctrl+Enter calculate   F1 manual   ? all keys")).size(12.0).color(c.weak)).sense(egui::Sense::click())).on_hover_text("Show every keyboard shortcut.").clicked()
                        {
                            self.keys_help = true;
                        }
                        if self.dirty {
                            theme::pill(ui, "Unsaved changes", c.warn);
                        }
                        // The message takes what is left and wraps onto a second line rather than being cut.
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add(egui::Label::new(theme::sci_job(&self.status, 13.0, c.weak, false)).wrap());
                        });
                    });
                });
            });
        if narrow && self.menu {
            theme::focus_ring(ctx);
            return;
        }
        let pad = if narrow { 12 } else { 22 };
        egui::CentralPanel::default().frame(egui::Frame::new().fill(c.bg).inner_margin(egui::Margin::same(pad))).show(ctx, |ui| {
            let (title, sub) = match self.tab {
                Tab::Spots => ("Analyses", "Import the EPMA session, name each spot's phase and choose which analyses feed the phase means."),
                Tab::Images => ("Images", "See where every analysis sits on the BSE images, and what ties it to each image."),
                Tab::Phases => ("Phases", "Review the approved phase compositions, mark the melt and choose what enters the balance."),
                Tab::Charge => ("Charge and starting materials", "Describe the run, the layering and the compositions that were loaded."),
                Tab::Results => ("Mass balance", "Phase proportions, the apparent Fe deficit, Fe restoration and the CIPW norm of the melt."),
                Tab::Series => ("Run series", "Compare the results of several saved projects, one row per run."),
                Tab::Manual => ("User manual", "How to use every page, step by step, with a demo session to practise on."),
                Tab::About => ("Methods", "What is calculated, and from which sources."),
            };
            ui.label(egui::RichText::new(title).font(theme::bold(24.0)));
            ui.label(egui::RichText::new(sub).color(c.weak));
            ui.add_space(12.0);
            // Each page keeps its own scroll position.
            ui.push_id(title, |ui| match self.tab {
                // On a phone the buttons alone fill the screen: the whole page scrolls, the table in it too.
                Tab::Spots if narrow => {
                    theme::page(ui, egui::ScrollArea::vertical(), |ui| self.ui_spots(ui));
                }
                Tab::Spots => self.ui_spots(ui),
                Tab::Images if narrow => theme::page(ui, egui::ScrollArea::vertical(), |ui| self.ui_images(ui)),
                Tab::Images => self.ui_images(ui),
                Tab::Phases => self.ui_phases(ui),
                Tab::Charge => self.ui_charge(ui),
                Tab::Results => self.ui_results(ui),
                Tab::Series => self.ui_series(ui),
                Tab::Manual => self.ui_manual(ui),
                Tab::About => {
                    theme::page(ui, egui::ScrollArea::vertical(), |ui| theme::card(ui, "", ui_about));
                }
            });
        });
        theme::focus_ring(ctx);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    // A windowed program has no console of its own: borrow the calling shell's for `run` and `import`.
    // Redirected or piped output does not need this and is unaffected.
    #[cfg(windows)]
    {
        extern "system" {
            fn GetStdHandle(which: u32) -> isize;
            fn AttachConsole(process: u32) -> i32;
        }
        // SAFETY: plain Win32 calls with no pointers; failure (no parent console) is harmless.
        // Only when output goes nowhere yet: attaching would steal output redirected to a file.
        unsafe {
            if matches!(GetStdHandle(-11_i32 as u32), 0 | -1) {
                AttachConsole(u32::MAX);
            }
        }
    }
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = cli::run(&args) {
        std::process::exit(code);
    }
    let look = look_file().and_then(|f| std::fs::read_to_string(f).ok()).map_or(theme::Look::default(), |t| theme::Look::read(&t));
    let (zoom, max) = (look.zoom, look.max);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(look.size)
            .with_min_inner_size([980.0, 680.0])
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default()),
        ..Default::default()
    };
    // `modalyx project.json` opens the project with its results calculated.
    let mut app = App { dark: look.dark, look, ..Default::default() };
    app.recent = recent_file().and_then(|f| std::fs::read_to_string(f).ok()).map_or(vec![], |t| t.lines().filter(|l| !l.is_empty()).map(String::from).collect());
    if let Some(mut doc) = args.get(1).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|b| serde_json::from_str::<Doc>(&b).ok()) {
        rehint(&mut doc);
        app.results = Some(project::run(&doc.project, false));
        app.ran_on = serde_json::to_string(&doc.project).unwrap_or_default();
        app.doc = doc;
        app.saved = app.snapshot();
        app.tab = Tab::Results;
        app.status = format!("Opened {}.", args[1]);
        let full = std::fs::canonicalize(&args[1]).map_or(args[1].clone(), |p| p.display().to_string().trim_start_matches(r"\\?\").to_string());
        app.opened(&full);
    }
    // Unsaved work of a window that did not end normally (a crash, a power cut) comes back, when nothing else is to be opened.
    if let Some((file, doc)) = (args.len() < 2).then(|| rescue::left_behind(recent_file()?.parent()?)).flatten() {
        if let Ok(mut doc) = serde_json::from_str::<Doc>(&doc) {
            rehint(&mut doc);
            app.doc = doc;
            app.recalculate();
            app.status = format!("Restored unsaved work: Modalyx did not end normally the last time.{} Save keeps it.", if file.is_empty() { String::new() } else { format!(" It belongs to {file}.") });
            app.path = Some(file).filter(|f| !f.is_empty());
        }
    }
    // `modalyx table.xlsx` (a file dropped on the program) opens the table in the column check, or adds the picture.
    // A project file that does not open says why, in the empty window.
    if let Some(p) = args.get(1).filter(|p| app.path.is_none() && !p.to_lowercase().ends_with(".modalyx-series") && !std::path::Path::new(p).is_dir()) {
        let kind = if [PROJECT_EXT, "json"].iter().any(|x| p.to_lowercase().ends_with(&format!(".{x}"))) { Pick::Project } else { Pick::Table };
        match std::fs::read(p) {
            Ok(b) => drop(app.tx.send((kind, p.clone(), b))),
            Err(e) => app.status = format!("Cannot open {p}: {e}"),
        }
    }
    // `modalyx runs.modalyx-series` (double-click on a saved series) opens it on the Run series page.
    if let Some(p) = args.get(1).filter(|p| p.to_lowercase().ends_with(".modalyx-series")) {
        match std::fs::read(p) {
            Ok(bytes) => app.add_run(p, &bytes),
            Err(e) => app.status = format!("Cannot read {p}: {e}"),
        }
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
        cc.egui_ctx.set_zoom_factor(zoom);
        // Once the window is there: asked for beforehand, Windows calls it maximized and leaves it at its size.
        if max {
            cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
        Ok(Box::new(app))
    }))
}

#[cfg(target_arch = "wasm32")]
fn main() {
    web::start();
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn baseline_change_in_one_sentence() {
        let mut app = App::default();
        app.example();
        let r = project::run(&app.doc.project, false);
        let b = Baseline::of(&app.doc.project, &r).expect("solved");
        let mut now = b.clone();
        now.fe = now.fe.map(|v| v + 1.5);
        now.modes[0].1 += 0.02;
        now.modes.pop();
        now.modes.push(("Spinel".into(), 0.01));
        now.sum_y -= 0.0001;
        let t = b.against(&now);
        assert!(t.contains("Fe deficit +1.50 % points") && t.contains("Melt +2.0") && t.contains("Spinel new") && t.contains("Olivine gone") && t.contains("sum of yields +0.000"), "{t}");
    }

    /// A session saved by 0.2.0 (the synthetic demo, 25 analyses) opens, saves unchanged and gives its result.
    #[test]
    fn session_of_0_2_0_opens() {
        let text = include_str!("../tests/examples/session_0_2_0.modalyx");
        let mut app = App::default();
        app.doc = serde_json::from_str(text).expect("0.2.0 session parses");
        assert_eq!((app.doc.project.software.as_str(), app.doc.spots.len()), ("mb-core 0.2.0", 25));
        assert_eq!(app.doc.spots.iter().filter(|r| r.include).count(), 23);
        // Saved again and read back, nothing is lost.
        let again = serde_json::to_string(&app.doc).unwrap();
        assert_eq!(again, serde_json::to_string(&serde_json::from_str::<Doc>(&again).unwrap()).unwrap());
        // Rebuilt from its analyses, the means give the result stored in the file.
        let stored = project::run(&app.doc.project, false);
        app.build_means();
        let rebuilt = project::run(&app.doc.project, false);
        let fe = |r: &project::Results| r.fits.iter().find(|(m, _)| *m == app.doc.project.source).and_then(|(_, f)| f.as_ref().ok()).and_then(|f| f.fe_pct).unwrap();
        assert!((fe(&stored) - 19.538178).abs() < 1e-5, "{}", fe(&stored));
        assert!((fe(&stored) - fe(&rebuilt)).abs() < 1e-9);
    }

    #[test]
    fn plain_picture_is_placed_by_its_centre_and_width() {
        let mut app = App::default();
        app.demo();
        let mut png = std::io::Cursor::new(vec![]);
        image::RgbaImage::new(200, 100).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let s = app.doc.spots.iter().find_map(|r| r.spot.stage).unwrap();
        app.add_picture("other.png", png.get_ref());
        let k = app.doc.images.iter().position(|i| i.name == "other.png").unwrap();
        assert_eq!((app.img, app.doc.images[k].full), (k, [200.0, 100.0]));
        let inside = |app: &App| app.doc.spots.iter().filter(|r| app.doc.images[k].status(&r.spot) == bse::Status::InField).count();
        // Without a width nothing is placed; centred on an analysis with a 1 mm field, at least that one is.
        assert_eq!(inside(&app), 0);
        let im = &mut app.doc.images[k];
        (im.stage, im.pixel_um) = ([s[0], s[1]], 1000.0 / 200.0);
        assert_eq!(im.locate(s), [0.5, 0.5]);
        assert!(inside(&app) >= 1);
        // Opened again it keeps what was typed; a table is still read as a table.
        let n = app.doc.images.len();
        app.add_picture("other.png", png.get_ref());
        assert_eq!((app.doc.images.len(), app.doc.images[k].pixel_um), (n, 5.0));
        assert!(!is_picture("t.csv") && is_picture("A.TIF"));
    }

    #[test]
    fn excel_table_round_trip() {
        // The demo session written as a workbook, then read back as an Excel table.
        let mut app = App::default();
        app.demo();
        for r in &mut app.doc.spots {
            if let Some(h) = r.hint.first().map(|h| h.0.clone()) {
                assign(r, &h);
            }
        }
        app.build_means();
        let bytes = xlsx::workbook(&app.doc, &project::run(&app.doc.project, false)).unwrap();
        let p = table_preview("session.xlsx", &bytes).unwrap();
        // The preview names what each column is read as; a column that is no oxide is listed as not read.
        let role = |h: &str| p.cols.iter().find(|c| c.0 == h).map(|c| c.1.as_str());
        assert_eq!((role("SiO2 (wt.%)"), role("Total (wt.%)"), role("Included")), (Some("SiO2 (wt.%)"), Some("reported total"), Some("")));
        let spots = p.spots;
        let raw: Vec<&Spot> = spots.iter().collect();
        assert_eq!(raw.len(), 25);
        let first = &app.doc.spots[0].spot;
        assert_eq!((raw[0].sample.as_str(), raw[0].no, raw[0].total), (first.sample.as_str(), first.no, first.total));
        assert!(first.oxides.iter().all(|(k, v)| raw[0].oxides.iter().any(|(k2, v2)| k2.eq_ignore_ascii_case(k) && (v - v2).abs() < 1e-9)));
        // The Audit sheet recalculates the fit with live formulas; their stored values are the fit's own numbers.
        {
            use calamine::Reader;
            let r = project::run(&app.doc.project, false);
            let f = r.fits.iter().find(|(m, _)| *m == app.doc.project.source).unwrap().1.clone().unwrap();
            let mut wb = calamine::open_workbook_auto_from_rs(std::io::Cursor::new(&bytes[..])).unwrap();
            let values = wb.worksheet_range("Audit").unwrap();
            let formulas = wb.worksheet_formula("Audit").unwrap();
            let (np, fe) = (f.names.len(), 3 + comp::FE);
            let num = |r: usize, c: usize| values.get_value((r as u32, c as u32)).and_then(|v| v.to_string().parse::<f64>().ok()).unwrap();
            let formula = formulas.get_value((fe as u32, np as u32 + 2)).unwrap();
            assert!(formula.starts_with("SUMPRODUCT($B$3:"), "{formula}");
            assert!((num(fe, np + 2) - f.calc[comp::FE]).abs() < 1e-9 && (num(fe, np + 3) - f.resid[comp::FE]).abs() < 1e-9);
            assert!((num(2, np + 1) - f.sum_y).abs() < 1e-9 && (num(3 + N + 3, 1) - f.fe_pct.unwrap()).abs() < 1e-9);
        }
        // Statistics rows (mean, SD, min, max, minor analytes) are not analyses.
        assert!(!spots.iter().any(|s| s.source.ends_with("[Final]")));
        // The same analyses again are recognised as already present.
        app.add_spots(raw.into_iter().cloned().collect());
        assert_eq!(app.doc.spots.len(), 25);
        assert!(table_preview("notes.csv", b"nothing here").is_err());
    }

    /// A renamed mean is the same phase when the means are built again; one whose analyses now belong elsewhere is not.
    #[test]
    fn a_renamed_mean_keeps_its_name_and_settings() {
        let mut app = App::default();
        app.add_spots(table_preview("t.csv", b"Sample,No,Phase,SiO2,Al2O3,FeO,MgO,CaO\nA,1,gl,50,15,9,8,11\nA,2,gl,51,15,9,8,11\nA,3,ol,40,0,10,49,0.2\nA,4,ol,40.2,0,10,49,0.2\n").unwrap_or_else(|e| panic!("{e}")).spots);
        for r in &mut app.doc.spots {
            let h = r.hint[0].0.clone();
            assign(r, &h);
        }
        app.build_means();
        let names = |app: &App| app.doc.project.phases.iter().map(|e| e.phase.name.clone()).collect::<Vec<_>>();
        assert_eq!((names(&app), app.doc.project.melt), (vec!["Silicate glass/melt".to_string(), "Olivine".into()], Some(0)));
        app.doc.project.phases[0].phase.name = "Melt".into();
        app.doc.project.phases[1].phase.name = "Ol".into();
        app.doc.project.phases[1].phase.k_override = Some(0.31);
        app.doc.spots[1].include = false;
        app.build_means();
        let p = &app.doc.project;
        assert_eq!((names(&app), p.melt, p.phases[0].spots.len(), p.phases[1].phase.k_override), (vec!["Melt".into(), "Ol".into()], Some(0), 1, Some(0.31)));
        // Split into two populations, the name fits neither.
        app.doc.spots[3].population = "rim".into();
        app.build_means();
        assert_eq!(names(&app), ["Melt", "Olivine", "Olivine (rim)"]);
        // Named as another phase, nothing of the old one stays.
        app.doc.spots[0].phase = "Garnet".into();
        app.build_means();
        assert_eq!(names(&app)[0], "Garnet");
    }

    #[test]
    fn unreadable_cells_are_reviewed_and_replaced_when_corrected() {
        let table = |fe: &str| format!("Sample,No,SiO2,Al2O3,FeO,MgO,CaO,Total\nG,1,50,15,9.2,8,11,93.2\nG,2,50,15,{fe},8,11,93.3\n");
        let mut app = App::default();
        app.add_spots(table_preview("t.csv", table("n.a.").as_bytes()).unwrap().spots);
        for r in &mut app.doc.spots {
            assign(r, "Silicate glass/melt");
            r.include = true;
        }
        assert_eq!(spots::to_review(&app.doc.spots), [1]);
        app.add_spots(table_preview("t.csv", table("9.3").as_bytes()).unwrap().spots);
        assert!(app.doc.spots.len() == 2 && spots::to_review(&app.doc.spots).is_empty() && app.doc.spots[1].spot.comp()[comp::FE] == 9.3, "{}", app.status);
        // A phase without a composition is named, and no fit passes over it.
        app.build_means();
        let empty = PhaseEntry { phase: Phase { name: "Phase 2".into(), comp: [0.0; N], active: true, restore: true, k_override: None }, ..app.doc.project.phases[0].clone() };
        app.doc.project.phases.push(empty);
        app.doc.project.charge.materials[0].comp[0] = 100.0;
        app.calculate(false);
        assert!(app.status.starts_with("Not calculated") && app.results.as_ref().unwrap().fits.iter().all(|f| f.1.is_err()), "{}", app.status);
        // The same project joins a run series once.
        let body = serde_json::to_vec(&app.doc).unwrap();
        for _ in 0..2 {
            app.add_run("run.modalyx", &body);
        }
        assert!(app.status.starts_with("Not added"), "{}", app.status);
    }

    #[test]
    fn comments_name_the_demo_phases_and_the_two_bad_points_are_caught() {
        let mut app = App::default();
        app.demo();
        // The session folder imported again, from another place: no second image, and the photo is read from there.
        let moved = bse::Image { path: "elsewhere/image001.png".into(), ..app.doc.images[0].clone() };
        app.add_images(vec![moved]);
        assert_eq!((app.doc.images.len(), app.doc.images[0].path.as_str()), (1, "elsewhere/image001.png"));
        for r in &mut app.doc.spots {
            if let Some(h) = r.hint.first().map(|h| h.0.clone()) {
                assign(r, &h);
            }
        }
        let name = |no: u32| app.doc.spots.iter().find(|r| r.spot.no == no).unwrap();
        // The glass is named glass (its chemistry alone also fits amphibole).
        assert!((15..=24).all(|n| name(n).phase == "Silicate glass/melt"));
        // Point 8, "ol crack": olivine, left out by its low total. Point 25, "ol rim?": an olivine outlier.
        assert_eq!((name(8).phase.as_str(), name(8).include), ("Olivine", false));
        let flags = spots::outlier_flags(&app.doc.spots);
        let at = |no: u32| app.doc.spots.iter().position(|r| r.spot.no == no).unwrap();
        assert!(flags[at(25)].is_some(), "point 25 flagged");
        assert!(!spots::ambiguous(name(15)));
    }

    #[test]
    fn minor_oxide_row_of_the_demo() {
        // NiO of the demo session sits in olivine only; the starting composition holds 0.0625 wt.% of it.
        let mut app = App::default();
        app.demo();
        for r in &mut app.doc.spots {
            if let Some(h) = r.hint.first().map(|h| h.0.clone()) {
                assign(r, &h);
            }
        }
        app.build_means();
        // Every mean knows its analyses to review, and that it is out of date once one of them is excluded.
        let state = |app: &App| {
            let review = spots::to_review(&app.doc.spots);
            app.doc.project.phases.iter().filter(|e| !e.spots.is_empty()).map(|e| spots::mean_state(&app.doc.spots, e, &review)).map(|(o, c)| (o.len(), c)).collect::<Vec<_>>()
        };
        let built = state(&app);
        assert!(built.iter().all(|s| !s.1) && built.iter().map(|s| s.0).sum::<usize>() == spots::to_review(&app.doc.spots).len(), "{built:?}");
        let odd = spots::to_review(&app.doc.spots)[0];
        // The report names them too.
        let told = |app: &App| spots::report_rows(&app.doc, &project::run(&app.doc.project, false)).iter().filter(|r| r.first().is_some_and(|c| c == "To review")).count();
        assert_eq!(told(&app), built.iter().filter(|s| s.0 > 0).count());
        app.doc.spots[odd].include = false;
        assert_eq!(state(&app).iter().filter(|s| s.1).count(), 1);
        app.doc.spots[odd].include = true;
        // All analyses of a mean named as another phase, or as a standard: the same analyses, but no longer its phase.
        let glass: Vec<usize> = (0..app.doc.spots.len()).filter(|&i| app.doc.spots[i].phase.starts_with("Silicate glass")).collect();
        for other in ["Orthopyroxene", qc::STANDARD, "Silicate glass/melt"] {
            glass.iter().for_each(|&i| app.doc.spots[i].phase = other.into());
            assert_eq!(state(&app).iter().filter(|s| s.1).count(), usize::from(!other.starts_with("Silicate")), "{other}");
        }
        // A mean given a name of its own is still up to date.
        app.doc.project.phases[0].phase.name = "Cores".into();
        assert!(state(&app).iter().all(|s| !s.1));
        app.build_means();
        let p = &mut app.doc.project;
        let before = project::run(p, false);
        p.spec.extra.push(mb_core::balance::Extra { name: "NiO".into(), fit: true, scale: 1.0, bulk: 0.0, phases: vec![], spread: vec![] });
        p.charge.materials[0].minor.push(("NiO".into(), 0.0625));
        let after = project::run(p, false);
        let fit = |r: &project::Results| r.fits.iter().find(|(m, _)| *m == Mode::Dry).unwrap().1.clone().unwrap();
        let (f0, f) = (fit(&before), fit(&after));
        assert_eq!((f0.extra.len(), f.extra.len(), f.n_fit), (0, 1, f0.n_fit + 1));
        println!("NiO bulk {:.4} calc {:.4} resid {:+.4}; Fe {:.3} -> {:.3}", f.extra[0].bulk, f.extra[0].calc, f.extra[0].resid, f0.fe_pct.unwrap(), f.fe_pct.unwrap());
        assert!(f.extra[0].fitted && f.extra[0].bulk > 0.06 && f.extra[0].resid.abs() < 0.02);
        assert!((f.fe_pct.unwrap() - f0.fe_pct.unwrap()).abs() < 0.5);
        // The row is written to the report and survives a save.
        assert!(project::report_csv(p, &after).contains("Minor-oxide rows"));
        let back: Project = serde_json::from_str(&serde_json::to_string(p).unwrap()).unwrap();
        assert_eq!((back.spec.extra[0].name.as_str(), back.charge.materials[0].minor_of("nio")), ("NiO", 0.0625));
    }

    #[test]
    fn a_typed_value_undoes_in_one_step_and_moves_monte_carlo() {
        let mut app = App::default();
        app.demo();
        for r in &mut app.doc.spots {
            if let Some(h) = r.hint.first().map(|h| h.0.clone()) {
                assign(r, &h);
            }
        }
        app.track(false);
        app.build_means();
        app.track(false);
        let glass = app.doc.project.phases.iter().position(|e| e.choice.starts_with("Silicate")).unwrap();
        let fe = app.doc.project.phases[glass].phase.comp[comp::FE];
        let p = &app.doc.project;
        assert!(p.phases[glass].total_doubt().is_none() && !p.phases[glass].any_edited());
        // "6", then "6.5": one undo step, as the box is being typed in.
        app.doc.project.phases[glass].phase.comp[comp::FE] = 6.0;
        app.track(true);
        app.doc.project.phases[glass].phase.comp[comp::FE] = 6.5;
        app.track(true);
        app.track(false);
        // The draws belong to the typed value: the result lies inside its interval.
        app.calculate(true);
        let r = app.results.as_ref().unwrap();
        let (f, m) = (r.fits.iter().find(|f| f.0 == app.doc.project.source).unwrap().1.as_ref().unwrap(), r.mc.as_ref().unwrap().as_ref().unwrap());
        let fe_pct = f.fe_pct.unwrap();
        assert!(m.fe_pct.lo95 < fe_pct && fe_pct < m.fe_pct.hi95, "{fe_pct} {:?}", m.fe_pct);
        let si = std::mem::replace(&mut app.doc.project.phases[glass].phase.comp[0], 500.0);
        assert!(project::doubt(&app.doc.project, f).unwrap().contains("totals"));
        app.doc.project.phases[glass].phase.comp[0] = si;
        app.step(true);
        assert_eq!(app.doc.project.phases[glass].phase.comp[comp::FE], fe);
        // Each further step goes back one more: here to no means at all; Redo brings both back.
        app.step(true);
        assert!(app.doc.project.phases.is_empty());
        app.step(false);
        app.step(false);
        assert_eq!(app.doc.project.phases[glass].phase.comp[comp::FE], 6.5);
    }

    /// Undo goes back over the opening of another project, and the file name goes with it: Save then writes each
    /// project to its own file.
    #[test]
    fn undo_over_an_opened_project_brings_its_file_back() {
        let mut app = App::default();
        app.example();
        (app.path, app.saved) = (Some("C:/runs/a.modalyx".into()), app.snapshot());
        app.track(false);
        app.doc.project.meta.notes = "changed".into();
        app.track(false);
        app.proceed(Pending::New, &egui::Context::default());
        app.track(false);
        assert!(app.path.is_none() && !app.dirty);
        app.step(true);
        assert!(app.results.is_some(), "the numbers are those of the project shown");
        assert_eq!((app.path.as_deref(), app.doc.project.meta.notes.as_str(), app.dirty), (Some("C:/runs/a.modalyx"), "changed", true));
        app.step(true);
        assert!(!app.dirty && app.path.is_some());
        app.step(false);
        app.step(false);
        assert!(app.results.is_none() && app.path.is_none() && !app.dirty && app.doc.project.phases.is_empty());
    }

    /// The SD entered for a phase of one analysis stays when the means are built again.
    #[test]
    fn an_entered_sd_survives_building_the_means() {
        let mut app = App::default();
        app.demo();
        let k = app.doc.spots.iter().position(|r| r.hint.first().is_some_and(|h| h.0 == "Olivine")).unwrap();
        assign(&mut app.doc.spots[k], "Olivine");
        app.doc.spots[k].include = true;
        app.build_means();
        assert!(app.doc.project.phases.len() == 1 && app.doc.project.phases[0].sd.is_none());
        app.doc.project.phases[0].sd = Some([0.1; N]);
        app.build_means();
        assert_eq!(app.doc.project.phases[0].sd, Some([0.1; N]));
    }
}
