//! Run series: the results of several saved projects side by side, as a table and a chart.
//! The series belongs to the session; it is not stored in the project file, but it can be
//! saved to a file of its own (.modalyx-series) that holds a copy of every project.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::{charts, file_name, save_text, theme, App, Doc, Pick, Tab};
use eframe::egui::{self, RichText};
use mb_core::balance::Fit;
use mb_core::mc::{McOut, Quant};
use mb_core::project::{self, Project, Results};

pub(crate) struct Run {
    label: String,
    file: String,
    /// The file as it was named when added (a full path on the desktop), to open the run in the workspace again.
    path: String,
    /// The whole project file (analyses and images too) when there was one; empty for a run of a saved series.
    doc: Vec<u8>,
    project: Project,
    results: Results,
    /// Added from the open project in a state that no file holds: lost when the window closes.
    loose: bool,
}

impl Run {
    /// Calculates the project as saved, with Monte Carlo for the error bars (where it has something to propagate).
    pub(crate) fn new(file: &str, mut project: Project) -> Run {
        crate::mend(&mut project);
        let path = file.to_string();
        let file = file_name(file).to_string();
        let id = project.meta.run_id.trim();
        let label = if id.is_empty() { file.rsplit_once('.').map_or(file.as_str(), |x| x.0).to_string() } else { id.to_string() };
        Run { label, file, path, doc: vec![], results: project::run(&project, true), project, loose: false }
    }

    /// The fit this project uses for restoration: each run is read on its own chosen basis.
    fn fit(&self) -> Option<&Fit> {
        self.results.fits.iter().find(|(m, _)| *m == self.project.source).and_then(|(_, f)| f.as_ref().ok())
    }

    fn status(&self) -> String {
        match (&self.results.bulk, self.results.fits.iter().find(|(m, _)| *m == self.project.source)) {
            (Err(e), _) => e.clone(),
            (_, Some((_, Ok(f)))) => project::doubt(&self.project, f).map_or_else(|| f.status.clone(), |why| format!("Check: {why}")),
            (_, Some((_, Err(e)))) => e.clone(),
            _ => "not calculated".into(),
        }
    }
}

/// Run details, then two of the melt itself: against melt MgO or the melt fraction the chart is a Harker-type plot
/// of the liquid line of descent.
const X_AXES: [&str; 6] = ["Order in the table", "Temperature (\u{b0}C)", "Pressure (GPa)", "Duration (h)", "Melt MgO (wt.%)", "Melt fraction (wt.%)"];

/// A saved series: a copy of every project, so the file stands on its own.
#[derive(serde::Serialize, serde::Deserialize)]
struct SeriesFile {
    modalyx_series: u32,
    runs: Vec<(String, Project)>,
}

/// A run detail in one unit: 0 temperature in \u{b0}C (K is converted), 1 pressure in GPa (kbar, MPa, bar),
/// 2 duration in hours (min, s, d). A number without a unit is taken as already in that unit.
fn in_unit(s: &str, kind: usize) -> Option<f64> {
    let v = leading(s)?;
    let start = s.find(|c: char| c.is_ascii_digit())?;
    // The first word after the number, also behind an uncertainty or a range: "15 \u{b1} 0.5 kbar", "15-20 kbar".
    let unit = s[start..].chars().skip_while(|c| !c.is_alphabetic()).take_while(|c| c.is_alphabetic()).collect::<String>().to_lowercase();
    if kind == 2 {
        // "2 h 30 min": the next number counts too, when it has a time unit of its own.
        if let Some(rest) = s.find(char::is_alphabetic).filter(|a| *a > start).map(|a| s[a..].trim_start_matches(char::is_alphabetic).trim_start()) {
            let next = rest.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.').trim_start();
            let next = &next[..next.find(|c: char| !c.is_alphabetic()).unwrap_or(next.len())];
            if rest.starts_with(|c: char| c.is_ascii_digit()) && matches!(next, "h" | "min" | "mins" | "minutes" | "m" | "s" | "sec" | "hours" | "hr" | "hrs") {
                return Some(in_unit(&s[..s.len() - rest.len()], 2)? + in_unit(rest, 2)?);
            }
        }
    }
    Some(match (kind, unit.as_str()) {
        (0, "k") => v - 273.15,
        (1, "atm") => v * 1.01325e-4,
        (1, "kbar" | "kbars" | "kb" | "kilobar" | "kilobars") => v / 10.0,
        (1, "mpa") => v / 1000.0,
        (1, "kpa") => v * 1e-6,
        (1, "hpa" | "mbar") => v * 1e-7,
        (1, "pa") => v * 1e-9,
        (1, "bar" | "bars") => v / 10000.0,
        (2, "min" | "mins" | "minute" | "minutes" | "m") => v / 60.0,
        (2, "s" | "sec" | "seconds") => v / 3600.0,
        (2, "d" | "day" | "days") => v * 24.0,
        (2, "week" | "weeks") => v * 168.0,
        _ => v,
    })
}

/// First number in a text such as "1250 C" or "P = 1.5 GPa".
fn leading(s: &str) -> Option<f64> {
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let end = s[start..].find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).map_or(s.len(), |e| start + e);
    let n = s[start..end].trim_end_matches(['.', ',']);
    let tail = &s[start + n.len()..];
    // "1e-4 GPa"; a power written out (10^-4, 1 x 10^-4) is not read rather than read wrongly.
    if let Some(e) = tail.strip_prefix(['e', 'E']) {
        let digits = e.trim_start_matches(['+', '-']);
        let k = e.len() - digits.len() + digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
        if let Ok(v) = format!("{}e{}", n.replace(',', "."), &e[..k]).parse() {
            return Some(v);
        }
    }
    if tail.starts_with('^') || tail.trim_start().strip_prefix(['x', '\u{d7}', '*']).is_some_and(|t| t.trim_start().starts_with("10")) {
        return None;
    }
    // "1 250": a space between the thousands.
    if (1..=3).contains(&n.len()) && !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit()) {
        let t: Vec<char> = tail.chars().take(5).collect();
        if t.len() >= 4 && matches!(t[0], ' ' | '\u{a0}' | '\u{2009}' | '\u{202f}') && t[1..4].iter().all(char::is_ascii_digit) && !t.get(4).is_some_and(char::is_ascii_digit) {
            return format!("{n}{}", t[1..4].iter().collect::<String>()).parse().ok();
        }
    }
    // "1,250" is 1250; "1,5" and "0,125" have a decimal comma.
    let thousands = n.split_once(',').is_some_and(|(a, b)| a != "0" && b.split('.').next().is_some_and(|b| b.len() == 3));
    n.replace(',', if thousands { "" } else { "." }).parse().ok()
}

/// Sort key that puts R2 before R10: text in small letters and numbers in turn.
pub(crate) fn natural(s: &str) -> Vec<(String, u64)> {
    let mut key = vec![];
    let mut rest = s;
    while !rest.is_empty() {
        let (word, tail) = rest.split_at(rest.find(|c: char| c.is_ascii_digit()).unwrap_or(rest.len()));
        let (n, tail) = tail.split_at(tail.find(|c: char| !c.is_ascii_digit()).unwrap_or(tail.len()));
        key.push((word.to_lowercase(), n.parse().unwrap_or(0)));
        rest = tail;
    }
    key
}

fn x_value(runs: &[Run], axis: usize, k: usize) -> Option<f64> {
    let (p, m) = (&runs[k].project, &runs[k].project.meta);
    let melt = p.melt.and_then(|i| p.phases.get(i));
    match axis {
        4 => melt.map(|e| e.phase.comp[6]).filter(|v| *v > 0.0),
        5 => runs[k].fit().zip(melt).and_then(|(f, e)| f.names.iter().position(|n| *n == e.phase.name).map(|j| 100.0 * f.modes[j])),
        1 => in_unit(&m.temperature, 0),
        2 => in_unit(&m.pressure, 1),
        3 => in_unit(&m.duration, 2),
        _ => Some(k as f64),
    }
}

/// Monte Carlo interval of a plotted value: 2.5, 16, 84 and 97.5 %.
type Band = Option<[f64; 4]>;

/// The compared quantities: a name, one value per run and, where Monte Carlo ran, its intervals.
/// Then the phase modes, one column for every phase name that any run has, and last the melt of each run:
/// its oxides (those any run's melt holds) and Mg#, for its evolution with temperature or pressure.
fn columns(runs: &[Run]) -> Vec<(String, Vec<Option<f64>>, Vec<Band>)> {
    let fit = |get: &dyn Fn(&Fit) -> Option<f64>| -> Vec<Option<f64>> { runs.iter().map(|r| r.fit().and_then(get)).collect() };
    let band = |get: &dyn Fn(&McOut) -> Option<(&Quant, f64)>| -> Vec<Band> {
        runs.iter().map(|r| r.results.mc.as_ref().and_then(|m| m.as_ref().ok()).and_then(get).map(|(q, k)| [k * q.lo95, k * q.lo68, k * q.hi68, k * q.hi95])).collect()
    };
    let none = vec![None; runs.len()];
    let mut cols = vec![
        ("Fe deficit (%)".to_string(), fit(&|f| f.fe_pct), band(&|m| Some((&m.fe_pct, 1.0)))),
        ("Fe deficit (g Fe / 100 g)".to_string(), fit(&|f| Some(f.fe_elem)), none.clone()),
        ("Sum of yields".to_string(), fit(&|f| Some(f.sum_y)), band(&|m| Some((&m.sum_y, 1.0)))),
        ("RMSE (wt.%)".to_string(), fit(&|f| Some(f.rmse)), none.clone()),
        (
            "Restored melt FeOT/MgO".to_string(),
            runs.iter().map(|r| r.results.restore.as_ref().and_then(|x| x.as_ref().ok()).map(|x| x.z)).collect(),
            none,
        ),
    ];
    let mut names: Vec<String> = vec![];
    for f in runs.iter().filter_map(Run::fit) {
        for n in &f.names {
            if !names.contains(n) {
                names.push(n.clone());
            }
        }
    }
    for n in names {
        let modes = fit(&|f| f.names.iter().position(|x| *x == n).map(|j| 100.0 * f.modes[j]));
        let bands = band(&|m| m.names.iter().position(|x| *x == n).map(|j| (&m.modes[j], 100.0)));
        cols.push((format!("{n} (wt.%)"), modes, bands));
    }
    let melt: Vec<Option<mb_core::comp::Comp>> = runs.iter().map(|r| r.project.melt.and_then(|m| r.project.phases.get(m)).map(|e| e.phase.comp)).collect();
    for i in (0..mb_core::comp::N).filter(|&i| i != mb_core::comp::OTHER && melt.iter().flatten().any(|c| c[i] > 0.0)) {
        cols.push((format!("Melt {} (wt.%)", mb_core::comp::NAMES[i]), melt.iter().map(|c| c.map(|c| c[i])).collect(), vec![None; runs.len()]));
    }
    if melt.iter().any(Option::is_some) {
        cols.push(("Melt Mg#".into(), melt.iter().map(|c| c.and_then(|c| mb_core::formula::mg_number(&c))).collect(), vec![None; runs.len()]));
    }
    cols
}

/// The runs of a file: every project of a saved series, or the one project of a project file.
pub(crate) fn runs_of(name: &str, body: &[u8]) -> Result<Vec<Run>, String> {
    if let Ok(file) = serde_json::from_slice::<SeriesFile>(body) {
        return Ok(file.runs.into_iter().map(|(f, p)| Run::new(&f, p)).collect());
    }
    serde_json::from_slice::<Doc>(body)
        .map(|doc| vec![Run { doc: body.to_vec(), ..Run::new(name, doc.project) }]).map_err(|e| crate::io::not_a_project(name, &e))
}

/// One row per project for Thermobar (Wieser et al. 2022): run, P in kbar and T in K from the run details,
/// then the melt (_Liq, with Fe3Fet_Liq) and the first phase of each mineral Thermobar knows, oxides in wt.%.
/// ponytail: one phase per suffix (the first); a second clinopyroxene, say, needs its own row by hand.
pub(crate) fn thermobar<'a>(runs: impl IntoIterator<Item = (&'a str, &'a Project)>) -> String {
    project::csv(thermobar_rows(runs))
}

fn thermobar_rows<'a>(runs: impl IntoIterator<Item = (&'a str, &'a Project)>) -> Vec<Vec<String>> {
    const SUFFIX: [(&str, &str); 8] = [
        ("Olivine", "Ol"),
        ("Orthopyroxene", "Opx"),
        ("Clinopyroxene", "Cpx"),
        ("Garnet", "Gt"),
        ("Plagioclase", "Plag"),
        ("Alkali feldspar", "Kspar"),
        ("Amphibole", "Amp"),
        ("Spinel", "Sp"),
    ];
    // Thermobar's names of the oxide rows (FeOt for total Fe); P2O5 and H2O only for the melt.
    const OX: [(usize, &str); 12] = [(0, "SiO2"), (1, "TiO2"), (2, "Al2O3"), (4, "FeOt"), (5, "MnO"), (6, "MgO"), (7, "CaO"), (8, "Na2O"), (9, "K2O"), (3, "Cr2O3"), (10, "P2O5"), (12, "H2O")];
    let runs: Vec<(&str, &Project)> = runs.into_iter().collect();
    let pick = |p: &Project, choice: &str| p.phases.iter().find(|e| e.choice == choice || (choice == "Spinel" && matches!(e.choice.as_str(), "Mg-Al spinel" | "Chromite/Cr-spinel"))).map(|e| e.phase.comp);
    let liq = |p: &Project| p.melt.and_then(|m| p.phases.get(m)).map(|e| e.phase.comp);
    let mut head = vec!["Sample_ID".to_string(), "P_kbar".into(), "T_K".into()];
    let mut parts: Vec<(&str, usize)> = vec![];
    if runs.iter().any(|r| liq(r.1).is_some()) {
        head.extend(OX.iter().map(|o| format!("{}_Liq", o.1)).chain(["Fe3Fet_Liq".to_string()]));
        parts.push(("Liq", OX.len()));
    }
    for (choice, suf) in SUFFIX.iter().filter(|s| runs.iter().any(|r| pick(r.1, s.0).is_some())) {
        head.extend(OX[..10].iter().map(|o| format!("{}_{suf}", o.1)));
        parts.push((choice, 10));
    }
    let num = |v: Option<f64>| v.map_or(String::new(), |v| format!("{v:.4}"));
    let rows = runs.iter().map(|(label, p)| {
        let mut row = vec![label.to_string(), num(in_unit(&p.meta.pressure, 1).map(|g| g * 10.0)), num(in_unit(&p.meta.temperature, 0).map(|c| c + 273.15))];
        for &(part, n) in &parts {
            let c = if part == "Liq" { liq(p) } else { pick(p, part) };
            row.extend(OX[..n].iter().map(|o| num(c.map(|c| c[o.0]))));
            if part == "Liq" {
                row.push(if c.is_some() { format!("{}", p.cipw_fe3) } else { String::new() });
            }
        }
        row
    });
    std::iter::once(head).chain(rows).collect()
}

/// The table of the page as rows: run details, then every compared quantity with its Monte Carlo intervals.
fn table(runs: &[Run]) -> Vec<Vec<String>> {
    let cols = columns(runs);
    let mut head: Vec<String> = ["Run", "File", "Pressure", "Temperature", "Duration", "Pressure (GPa)", "Temperature (C)", "Duration (h)", "Fit", "Status"].map(String::from).to_vec();
    for (name, _, band) in &cols {
        head.push(name.clone());
        if band.iter().any(Option::is_some) {
            head.extend(["2.5 %", "16 %", "84 %", "97.5 %"].map(|p| format!("{name} {p}")));
        }
    }
    let num = |v: Option<f64>| v.map_or(String::new(), |v| format!("{v:.6}"));
    let mut rows = vec![head];
    for (k, r) in runs.iter().enumerate() {
        let m = &r.project.meta;
        let mut row = vec![r.label.clone(), r.file.clone(), m.pressure.clone(), m.temperature.clone(), m.duration.clone()];
        row.extend([in_unit(&m.pressure, 1), in_unit(&m.temperature, 0), in_unit(&m.duration, 2)].map(|v| v.map_or(String::new(), |v| v.to_string())));
        row.extend([r.project.source.label().to_string(), r.status()]);
        for (_, v, band) in &cols {
            row.push(num(v[k]));
            if band.iter().any(Option::is_some) {
                row.extend((0..4).map(|i| num(band[k].map(|b| b[i]))));
            }
        }
        rows.push(row);
    }
    rows
}

pub(crate) fn csv(runs: &[Run]) -> String {
    project::csv(table(runs))
}

/// The series as an Excel workbook: the table, every phase of every run with its mode and composition, and the Thermobar sheet.
pub(crate) fn workbook(runs: &[Run]) -> Result<Vec<u8>, rust_xlsxwriter::XlsxError> {
    use mb_core::comp::{NAMES, OTHER};
    let ox: Vec<usize> = (0..NAMES.len()).filter(|&i| i != OTHER && runs.iter().any(|r| r.project.phases.iter().any(|e| e.phase.comp[i] > 0.0))).collect();
    let mut phases = vec![["Run", "Phase", "Mineral", "Analyses", "Mode (wt.%)"].iter().map(|s| s.to_string()).chain(ox.iter().map(|&i| format!("{} (wt.%)", NAMES[i]))).collect::<Vec<_>>()];
    for r in runs {
        for e in &r.project.phases {
            let mode = r.fit().and_then(|f| f.names.iter().position(|n| *n == e.phase.name).map(|j| format!("{:.4}", 100.0 * f.modes[j])));
            let mut row = vec![r.label.clone(), e.phase.name.clone(), e.choice.clone(), e.spots.len().to_string(), mode.unwrap_or_default()];
            row.extend(ox.iter().map(|&i| format!("{:.4}", e.phase.comp[i])));
            phases.push(row);
        }
    }
    let tb = thermobar_rows(runs.iter().map(|r| (r.label.as_str(), &r.project)));
    crate::xlsx::tables(&[("Run series", table(runs)), ("Phases", phases), ("Thermobar", tb)])
}

impl App {
    pub(crate) fn add_run(&mut self, name: &str, body: &[u8]) {
        // A saved series replaces the one shown.
        let series = serde_json::from_slice::<SeriesFile>(body).is_ok();
        match runs_of(name, body) {
            Ok(runs) if series => {
                let before = !self.series.is_empty();
                self.take_all_runs();
                self.series = runs;
                self.tab = Tab::Series;
                self.status = format!("Opened the run series {} ({} runs).{}", file_name(name), self.series.len(), if before { " The runs shown before can be brought back." } else { "" });
            }
            Ok(runs) => {
                self.tab = Tab::Series;
                for r in runs {
                    self.push_run(r, file_name(name));
                }
            }
            Err(e) => self.status = e,
        }
    }

    /// A run of the table that is in no file, by name.
    pub(crate) fn loose_run(&self) -> Option<&str> {
        self.series.iter().find(|r| r.loose).map(|r| r.label.as_str())
    }

    /// The open project was saved: the run added from it in this state is in a file now.
    pub(crate) fn run_in_file(&mut self) {
        let now = serde_json::to_vec(&self.doc).unwrap_or_default();
        self.series.iter_mut().filter(|r| r.doc == now).for_each(|r| r.loose = false);
    }

    pub(crate) fn save_series(&mut self) {
        let file = SeriesFile { modalyx_series: 1, runs: self.series.iter().map(|r| (r.file.clone(), r.project.clone())).collect() };
        if save_text("runs.modalyx-series", serde_json::to_string_pretty(&file).unwrap_or_default()) {
            self.series.iter_mut().for_each(|r| r.loose = false);
        }
    }

    /// Empties the table; what was in it can be brought back.
    fn take_all_runs(&mut self) {
        if !self.series.is_empty() {
            self.cleared = std::mem::take(&mut self.series).into_iter().enumerate().rev().collect();
        }
    }

    /// The runs last taken away, back in their places.
    fn bring_back(&mut self) {
        while let Some((k, run)) = self.cleared.pop() {
            self.series.insert(k.min(self.series.len()), run);
        }
    }

    /// The same project twice would only draw one point over the other.
    fn push_run(&mut self, run: Run, what: &str) {
        let text = |p: &Project| serde_json::to_string(p).unwrap_or_default();
        self.status = if let Some(k) = self.series.iter().position(|r| text(&r.project) == text(&run.project)) {
            // A run of a saved series comes without its analyses: the project file brings them.
            let fuller = self.series[k].doc.is_empty() && !run.doc.is_empty();
            let loose = self.series[k].loose && run.loose;
            if fuller {
                self.series[k] = run;
            }
            self.series[k].loose = loose;
            format!("{}: {what} is already in the run series, as run {}.", if fuller { "Run updated" } else { "Not added" }, k + 1)
        } else {
            self.series.push(run);
            format!("Added {what} to the run series as run {}.", self.series.len())
        };
    }

    pub(crate) fn ui_series(&mut self, ui: &mut egui::Ui) {
        let c = theme::pal(ui);
        ui.horizontal_wrapped(|ui| {
            if theme::primary(ui, "Add project files").on_hover_text("Choose one or more saved projects or a saved series (.modalyx-series), or drop them on this page. Each project is calculated as it was saved.").clicked() {
                self.pick(Pick::Series, ui.ctx());
            }
            if ui.button("Add the open project").on_hover_text("Adds the project you are working on, as it is now.").clicked() {
                let name = self.path.clone().unwrap_or_else(|| "this project (no Run ID)".into());
                let doc = serde_json::to_vec(&self.doc).unwrap_or_default();
                let loose = self.path.is_none() || self.snapshot() != self.saved;
                self.push_run(Run { doc, loose, ..Run::new(&name, self.doc.project.clone()) }, "the open project");
            }
            if !self.series.is_empty() {
                if ui.button("Sort by run name").clicked() {
                    self.series.sort_by_cached_key(|r| natural(&r.label));
                }
                if ui.button("Save table (CSV)").clicked() {
                    save_text("run_series.csv", csv(&self.series));
                }
                if ui.button("Save workbook (Excel)").on_hover_text("Three sheets: this table, every phase of every run with its mode and composition, and the Thermobar columns.").clicked() {
                    match workbook(&self.series) {
                        Ok(b) => drop(crate::save_bytes("run_series.xlsx", b)),
                        Err(e) => self.status = format!("Excel export failed: {e}"),
                    }
                }
                if ui.button("Save for Thermobar (CSV)").on_hover_text("One row per run with the melt (_Liq) and mineral (_Ol, _Opx, _Cpx, _Plag ...) compositions, P in kbar and T in K, as the Python package Thermobar (Wieser et al. 2022) reads them for thermobarometry.").clicked() {
                    save_text("run_series_thermobar.csv", thermobar(self.series.iter().map(|r| (r.label.as_str(), &r.project))));
                }
                if ui.button("Save series").on_hover_text("One file with a copy of every project in the table. Open it again with \"Add project files\" or drop it on the window.").clicked() {
                    self.save_series();
                }
                if ui.add(crate::theme::danger(ui, "Clear")).clicked() {
                    self.take_all_runs();
                }
            }
            let back = match &self.cleared[..] {
                [] => return,
                [(_, run)] => format!("Bring back {}", run.label),
                more => format!("Bring back the {} removed runs", more.len()),
            };
            if ui.button(back).clicked() {
                self.bring_back();
            }
        });
        if self.series.is_empty() {
            theme::card(ui, "Compare runs", |ui| {
                ui.label("Add the saved projects of a set of experiments to see their results in one table: Fe deficit, sum of yields, fit quality and the mode of every phase.");
                ui.label("A chart then shows any of these against temperature, pressure or duration, read from the run details on the Charge page and brought to one unit (\u{b0}C, GPa, h). Against the melt's MgO or the melt fraction it is a Harker diagram of the liquid line of descent. Runs whose phases are means of several analyses, or have entered standard deviations, get Monte Carlo error bars.");
                ui.add_space(4.0);
                ui.label(RichText::new("Each project is calculated as it was saved, with the fit it uses for restoration. The series is not stored in the project file.").color(c.weak));
            });
            return;
        }
        let cols = columns(&self.series);
        let (mut remove, mut open) = (None, None);
        crate::theme::page(ui, egui::ScrollArea::vertical(), |ui| {
            // The table scrolls sideways on its own: the chart below keeps the width of the page.
            crate::theme::wide(ui, "series table", |ui| theme::card(ui, "", |ui| {
                egui::Grid::new("series").striped(true).show(ui, |ui| {
                    for h in ["", "Run", "Pressure", "Temperature", "Duration", "Fit", "Status"] {
                        crate::theme::head(ui, h);
                    }
                    for (name, ..) in &cols {
                        crate::theme::head(ui, name.as_str());
                    }
                    ui.end_row();
                    for (k, r) in self.series.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if crate::theme::link(ui, "open").on_hover_text("Open this run's project in the workspace, in place of the one open now. A run from a saved series comes without its analyses and images.").clicked() {
                                open = Some(k);
                            }
                            if crate::theme::link(ui, "remove").clicked() {
                                remove = Some(k);
                            }
                        });
                        ui.label(&r.label).on_hover_text(&r.file);
                        let m = &r.project.meta;
                        for t in [&m.pressure, &m.temperature, &m.duration] {
                            ui.label(t);
                        }
                        ui.label(r.project.source.label());
                        let status = r.status();
                        if status.starts_with("Check: ") {
                            ui.colored_label(theme::pal(ui).warn, "Check").on_hover_text(status);
                        } else if r.fit().is_some() {
                            // As on the Mass balance page.
                            ui.label(status.strip_suffix("; inspect fit").unwrap_or(&status)).on_hover_text("The calculation went through; look at the residuals on the Mass balance page of the run.");
                        } else {
                            ui.colored_label(ui.visuals().error_fg_color, "not solved").on_hover_text(status);
                        }
                        for (_, v, band) in &cols {
                            match (v[k], band[k]) {
                                (Some(v), Some(b)) => ui.label(format!("{v:.3}")).on_hover_text(format!("Monte Carlo: 68 % {:.3} to {:.3}; 95 % {:.3} to {:.3}", b[1], b[2], b[0], b[3])),
                                (Some(v), None) => ui.label(format!("{v:.3}")),
                                _ => ui.weak("-"),
                            };
                        }
                        ui.end_row();
                    }
                });
            }));
            ui.add_space(10.0);
            self.series_x = self.series_x.min(X_AXES.len() - 1);
            self.series_y = self.series_y.min(cols.len() - 1);
            ui.horizontal_wrapped(|ui| {
                ui.label("Chart:");
                crate::theme::combo("series y").selected_text(crate::theme::sci(ui, &cols[self.series_y].0)).show_ui(ui, |ui| {
                    for (k, (name, ..)) in cols.iter().enumerate() {
                        crate::theme::pick(ui, &mut self.series_y, k, crate::theme::sci(ui, name));
                    }
                });
                if crate::theme::narrow(ui) {
                    ui.end_row();
                }
                ui.label("against");
                crate::theme::combo("series x").selected_text(X_AXES[self.series_x]).show_ui(ui, |ui| {
                    for (k, name) in X_AXES.iter().enumerate() {
                        crate::theme::pick(ui, &mut self.series_x, k, *name);
                    }
                });
                if self.series_x != 0 {
                    crate::theme::check(ui, &mut self.series_rev, "reverse X").on_hover_text("Draws the x axis from high on the left to low on the right, in the charts and in the saved figures: against melt MgO or temperature, cooling and differentiation then run from left to right.");
                }
            });
            let (ax, runs) = (self.series_x, &self.series);
            // Reversed: the charts are drawn against -x and the axis numbers and hover values are turned back.
            let rev = self.series_rev && ax != 0;
            let sg = if rev { -1.0 } else { 1.0 };
            let back = |mut m: egui_plot::GridMark, r: &std::ops::RangeInclusive<f64>| {
                m.value = 0.0 - m.value;
                charts::nice_tick(m, r)
            };
            let pts: Vec<(f64, f64, &str)> =
                (0..runs.len()).filter_map(|k| Some((x_value(runs, ax, k)?, cols[self.series_y].1[k]?, runs[k].label.as_str()))).collect();
            if pts.len() < runs.len() {
                let why = match ax {
                    0 => "no value",
                    1..=3 => "no number in that run detail, or no value",
                    _ => "no melt, no solved fit or no value",
                };
                ui.label(RichText::new(format!("Runs not plotted: {} of {} ({why}).", runs.len() - pts.len(), runs.len())).size(13.0).color(c.weak));
            }
            // Error bars of the plotted runs: x, then the 95 % and 68 % intervals.
            let bands: Vec<(f64, [f64; 4])> = (0..runs.len()).filter_map(|k| Some((x_value(runs, ax, k)?, cols[self.series_y].2[k]?))).collect();
            if !bands.is_empty() {
                ui.label(RichText::new("Error bars: Monte Carlo intervals of each run, thick 68 %, thin 95 %.").size(13.0).color(c.weak));
            }
            let labels: Vec<String> = runs.iter().map(|r| r.label.clone()).collect();
            let cats = labels.clone();
            {
                {
                    use egui_plot::{Line, Plot, PlotPoint, Points, Text};
                    let mut plot = Plot::new("series chart").custom_x_axes(crate::charts::x_axes()).height(260.0).width(ui.available_width().min(820.0)).allow_scroll(false).allow_drag(!crate::theme::touch(ui)).allow_zoom(!crate::theme::touch(ui)).set_margin_fraction(egui::vec2(0.12, 0.12)).x_axis_label(X_AXES[ax]).y_axis_label(crate::theme::sci(ui, &cols[self.series_y].0)).y_grid_spacer(egui_plot::uniform_grid_spacer(charts::nice_steps)).y_axis_formatter(charts::nice_tick).grid_spacing(charts::GRID);
                    if ax == 0 {
                        // The order of the rows is not a quantity: no grid lines between the runs.
                        plot = plot.show_grid([false, true]).x_axis_formatter(move |mark, _| {
                            let k = mark.value.round();
                            if (mark.value - k).abs() < 1e-6 && k >= 0.0 { labels.get(k as usize).cloned().unwrap_or_default() } else { String::new() }
                        });
                    } else if rev {
                        plot = plot.x_grid_spacer(egui_plot::uniform_grid_spacer(charts::nice_steps)).x_axis_formatter(back).label_formatter(|_, v| format!("x = {:.2}\ny = {:.2}", 0.0 - v.x, v.y));
                    } else {
                        plot = plot.x_grid_spacer(egui_plot::uniform_grid_spacer(charts::nice_steps)).x_axis_formatter(charts::nice_tick);
                    }
                    crate::theme::ink(ui, |ui| plot.show(ui, |pu| {
                        for (x, b) in &bands {
                            pu.line(Line::new(vec![[sg * x, b[0]], [sg * x, b[3]]]).color(c.text).width(1.0_f32));
                            pu.line(Line::new(vec![[sg * x, b[1]], [sg * x, b[2]]]).color(c.text).width(3.0_f32));
                        }
                        pu.points(Points::new(pts.iter().map(|p| [sg * p.0, p.1]).collect::<Vec<_>>()).radius(5.0_f32).color(c.iron));
                        if ax != 0 {
                            let mut taken = vec![];
                            for (x, y, label) in &pts {
                                let at = pu.transform().position_from_point(&PlotPoint::new(sg * x, *y));
                                if charts::fits(&mut taken, at, &format!("  {label}")) {
                                    pu.text(Text::new(PlotPoint::new(sg * x, *y), format!("  {label}")).anchor(egui::Align2::LEFT_BOTTOM).color(c.text));
                                }
                            }
                        }
                    }));
                }
            }
            let drawing = || {
                crate::svg::chart(&[crate::svg::Chart {
                    x: if ax == 0 { String::new() } else { X_AXES[ax].to_string() },
                    y: cols[self.series_y].0.clone(),
                    cats: if ax == 0 { cats.clone() } else { vec![] },
                    series: vec![crate::svg::Series { name: String::new(), color: crate::svg::PALETTE[1], kind: crate::svg::Kind::Points(4.6), pts: pts.iter().map(|p| [p.0, p.1]).collect() }],
                    bars: bands.iter().flat_map(|(x, b)| [(*x, b[0], b[3], 1.0), (*x, b[1], b[2], 3.0)]).collect(),
                    labels: if ax == 0 { vec![] } else { pts.iter().map(|p| (p.0, p.1, p.2.to_string())).collect() },
                    flip_x: rev,
                    ..Default::default()
                }])
            };
            let data = || {
                let y = &cols[self.series_y].0;
                let head = ["Run", X_AXES[ax], y, &format!("{y} 2.5 %"), &format!("{y} 16 %"), &format!("{y} 84 %"), &format!("{y} 97.5 %")].map(String::from).to_vec();
                project::csv(std::iter::once(head).chain((0..runs.len()).filter_map(|k| {
                    let band = cols[self.series_y].2[k];
                    let mut row = vec![runs[k].label.clone(), x_value(runs, ax, k)?.to_string(), format!("{:.4}", cols[self.series_y].1[k]?)];
                    row.extend((0..4).map(|i| band.map_or(String::new(), |b| format!("{:.4}", b[i]))));
                    Some(row)
                })))
            };
            charts::export_buttons(ui, "run_series", &drawing, Some(&data), &mut self.export);
            let (names, stack) = stacked(runs, ax);
            if stack.len() >= 2 {
                use egui_plot::{Line, Plot};
                ui.add_space(14.0);
                theme::section(ui, "Phase modes, stacked");
                if stack.windows(2).any(|w| w[0].0 == w[1].0) {
                    ui.label(RichText::new(format!("Some runs share the same {}: the bands step at that value. Choose another quantity to separate them.", X_AXES[ax][..1].to_lowercase() + &X_AXES[ax][1..])).size(13.0).color(c.warn));
                }
                ui.label(RichText::new(format!("The modes of each run as bands that add up to 100 wt.%, the melt at the bottom, against {}: where a phase comes in or goes out and what melting consumes. Runs without that value or without a solved fit are left out.", X_AXES[ax][..1].to_lowercase() + &X_AXES[ax][1..])).size(13.0).color(c.weak));
                let cols = crate::spots::colours_of(&names, self.dark);
                let labels: Vec<String> = runs.iter().map(|r| r.label.clone()).collect();
                let mut plot = Plot::new("stacked modes").custom_x_axes(crate::charts::x_axes()).height(260.0).width(ui.available_width().min(820.0)).allow_scroll(false).allow_drag(!crate::theme::touch(ui)).allow_zoom(!crate::theme::touch(ui)).include_y(0.0).include_y(100.0).x_axis_label(X_AXES[ax]).y_axis_label("Mode (wt.%)").legend(egui_plot::Legend::default()).y_grid_spacer(egui_plot::uniform_grid_spacer(charts::nice_steps)).y_axis_formatter(charts::nice_tick).grid_spacing(charts::GRID);
                // Hover anywhere in a band gives that phase's own mode at the nearest run, not the top of its band.
                let (hn, hs, hl) = (names.clone(), stack.clone(), labels.clone());
                plot = plot.label_formatter(move |_, v| {
                    let Some((x, top)) = hs.iter().min_by(|a, b| (a.0 - sg * v.x).abs().total_cmp(&(b.0 - sg * v.x).abs())) else { return String::new() };
                    let Some(j) = top.iter().position(|t| v.y <= *t).filter(|_| v.y >= 0.0) else { return String::new() };
                    let name = &hn[j];
                    let at = if ax == 0 { hl.get(*x as usize).cloned().unwrap_or_default() } else { format!("{}: {x}", X_AXES[ax]) };
                    format!("{name}: {:.1} wt.%\n{at}", top[j] - if j > 0 { top[j - 1] } else { 0.0 })
                });
                if rev {
                    plot = plot.x_grid_spacer(egui_plot::uniform_grid_spacer(charts::nice_steps)).x_axis_formatter(back);
                } else if ax != 0 {
                    plot = plot.x_grid_spacer(egui_plot::uniform_grid_spacer(charts::nice_steps)).x_axis_formatter(charts::nice_tick);
                }
                if ax == 0 {
                    plot = plot.show_grid([false, true]).x_axis_formatter(move |mark, _| {
                        let k = mark.value.round();
                        if (mark.value - k).abs() < 1e-6 && k >= 0.0 { labels.get(k as usize).cloned().unwrap_or_default() } else { String::new() }
                    });
                }
                crate::theme::ink(ui, |ui| plot.show(ui, |pu| {
                    // Top band first: each filled area covers the one above it down to zero.
                    for j in (0..names.len()).rev() {
                        pu.line(Line::new(stack.iter().map(|(x, top)| [sg * x, top[j]]).collect::<Vec<_>>()).fill(0.0_f32).fill_alpha(1.0_f32).color(cols[j]).name(&names[j]));
                    }
                }));
                let drawing = || {
                    let series = (0..names.len()).rev().map(|j| {
                        crate::svg::Series { name: names[j].clone(), color: crate::svg::PALETTE[(j + 1) % 8], kind: crate::svg::Kind::Area, pts: stack.iter().map(|(x, top)| [*x, top[j]]).collect() }
                    }).collect();
                    crate::svg::chart(&[crate::svg::Chart { x: if ax == 0 { String::new() } else { X_AXES[ax].to_string() }, y: "Mode (wt.%)".into(), cats: if ax == 0 { cats.clone() } else { vec![] }, series, flip_x: rev, ..Default::default() }])
                };
                let data = || {
                    let head: Vec<String> = std::iter::once(if ax == 0 { "Run" } else { X_AXES[ax] }.to_string()).chain(names.iter().map(|n| format!("{n} (wt.%)"))).collect();
                    project::csv(std::iter::once(head).chain(stack.iter().map(|(x, top)| {
                        let at = if ax == 0 { cats.get(*x as usize).cloned().unwrap_or_default() } else { x.to_string() };
                        std::iter::once(at).chain((0..top.len()).map(|j| format!("{:.3}", top[j] - if j > 0 { top[j - 1] } else { 0.0 }))).collect()
                    })))
                };
                charts::export_buttons(ui, "stacked_modes", &drawing, Some(&data), &mut self.export);
            }
            let pt = assemblages(runs);
            if !pt.is_empty() {
                use egui_plot::{Plot, PlotPoint, Points, Text};
                ui.add_space(14.0);
                theme::section(ui, "Phase assemblages in P\u{2013}T");
                ui.label(RichText::new("Each run with a temperature and a pressure among its run details, labelled with the phases of its fit (modes above 0.5 wt.%; Ol olivine, Cpx clinopyroxene and the other abbreviations of Whitney & Evans 2010). The larger the marker, the more melt. Among many runs only their names are shown: point at a marker for its phases.").size(13.0).color(c.weak));
                let plot = Plot::new("pt chart").custom_x_axes(crate::charts::x_axes()).label_formatter(|name, v| if name.is_empty() { format!("{:.0} \u{b0}C, {:.2} GPa", v.x, v.y) } else { format!("{name}\n{:.0} \u{b0}C, {:.2} GPa", v.x, v.y) }).height(300.0).width(ui.available_width().min(820.0)).allow_scroll(false).allow_drag(!crate::theme::touch(ui)).allow_zoom(!crate::theme::touch(ui)).set_margin_fraction(egui::vec2(0.3, 0.15)).x_axis_label(X_AXES[1]).y_axis_label(X_AXES[2]).x_grid_spacer(egui_plot::uniform_grid_spacer(charts::nice_steps)).x_axis_formatter(charts::nice_tick).y_grid_spacer(egui_plot::uniform_grid_spacer(charts::nice_steps)).y_axis_formatter(charts::nice_tick).grid_spacing(charts::GRID);
                // Runs all at one pressure (or temperature) would leave a range of zero, which the plot stretches to hundreds.
                let (lo, hi) = pt.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), q| ([lo[0].min(q.0), lo[1].min(q.1)], [hi[0].max(q.0), hi[1].max(q.1)]));
                let plot = plot.include_x(lo[0] - 25.0).include_x(hi[0] + 25.0).include_y(lo[1] - 0.25).include_y(hi[1] + 0.25);
                crate::theme::ink(ui, |ui| plot.show(ui, |pu| {
                    // Labels stand above their marker, clear of the grid line of a round pressure and of the markers beside it.
                    // Among many runs, where the whole labels do not all fit: the runs' names, as many as have room.
                    let px = -pu.transform().dvalue_dpos()[1];
                    let radius = |melt: f64| 4.0 + 10.0 * melt;
                    let place = |taken: &mut Vec<egui::Rect>, at: PlotPoint, text: &str| {
                        let half = 3.3 * text.chars().count() as f32 + 3.0;
                        charts::fits(taken, pu.transform().position_from_point(&at) - egui::vec2(half, 0.0), text)
                    };
                    let above = |q: &(f64, f64, String, f64)| PlotPoint::new(q.0, q.1 + px * (radius(q.3) + 2.0));
                    let whole = { let mut taken = vec![]; pt.iter().all(|q| place(&mut taken, above(q), &q.2)) };
                    let mut taken = vec![];
                    let texts: Vec<Option<String>> = pt.iter().map(|q| Some(if whole { q.2.clone() } else { run_names(&q.2) }).filter(|t| place(&mut taken, above(q), t))).collect();
                    for (q, text) in pt.iter().zip(texts) {
                        let (t, p, label, melt) = q;
                        pu.points(Points::new(vec![[*t, *p]]).radius(radius(*melt) as f32).color(c.iron).name(format!("{label}; melt {:.1} wt.%", 100.0 * melt)));
                        if let Some(text) = text {
                            pu.text(Text::new(above(q), text).anchor(egui::Align2::CENTER_BOTTOM).color(c.text));
                        }
                    }
                }));
                let drawing = || {
                    // One journal column has room for about six whole labels; more runs get their names and smaller markers.
                    let many = pt.len() > 6;
                    let size = if many { 0.5 } else { 1.0 };
                    let label = |t: &str| if many { run_names(t) } else { t.to_string() };
                    let series = pt.iter().map(|q| crate::svg::Series { name: String::new(), color: crate::svg::PALETTE[1], kind: crate::svg::Kind::Points(size * (4.0 + 8.0 * q.3)), pts: vec![[q.0, q.1]] }).collect();
                    crate::svg::chart(&[crate::svg::Chart { x: X_AXES[1].into(), y: X_AXES[2].into(), series, labels: pt.iter().map(|q| (q.0, q.1, label(&q.2))).collect(), tilt: many, ..Default::default() }])
                };
                let data = || project::csv(std::iter::once([X_AXES[1], X_AXES[2], "Assemblage", "Melt (wt.%)"].map(String::from).to_vec()).chain(pt.iter().map(|q| vec![q.0.to_string(), q.1.to_string(), q.2.clone(), format!("{:.2}", 100.0 * q.3)])));
                charts::export_buttons(ui, "phase_diagram", &drawing, Some(&data), &mut self.export);
            }
        });
        if let Some(k) = remove {
            self.cleared = vec![(k, self.series.remove(k))];
        }
        if let Some(r) = open.and_then(|k| self.series.get(k)) {
            let body = if r.doc.is_empty() { serde_json::to_vec(&Doc { project: r.project.clone(), ..Default::default() }).unwrap_or_default() } else { r.doc.clone() };
            self.request(crate::Pending::Dropped(r.path.clone(), body), ui.ctx());
        }
    }
}

/// Mineral abbreviations of Whitney & Evans (2010) for the P-T labels; None keeps the phase's own name.
fn abbreviation(choice: &str) -> Option<&'static str> {
    Some(match choice {
        "Olivine" => "Ol",
        "Orthopyroxene" => "Opx",
        "Clinopyroxene" => "Cpx",
        "Garnet" => "Grt",
        "Plagioclase" => "Pl",
        "Alkali feldspar" => "Afs",
        "Mg-Al spinel" => "Spl",
        "Chromite/Cr-spinel" => "Chr",
        "Magnetite series" => "Mag",
        "Hematite" => "Hem",
        "Ilmenite" => "Ilm",
        "Rutile" => "Rt",
        "Quartz" => "Qz",
        "Nepheline" => "Nph",
        "Leucite" => "Lct",
        "Melilite" => "Mll",
        "Corundum" => "Crn",
        "Titanite" => "Ttn",
        "Cordierite" => "Crd",
        "Epidote group" => "Ep",
        "Dolomite group" => "Dol",
        "Amphibole" => "Amp",
        "Biotite group" => "Bt",
        "Apatite" => "Ap",
        "Calcite" => "Cal",
        "Silicate glass/melt" | "Volatile-rich silicate melt" => "melt",
        "Carbonate melt" => "carbonate melt",
        _ => return None,
    })
}

/// Phase names, and for each run with a fit and an x value (sorted by x) the top of each phase's band:
/// the modes in wt.% added up in the order of the names. The melt comes first, so its band starts at zero
/// and the melt fraction reads straight off the axis.
fn stacked(runs: &[Run], ax: usize) -> (Vec<String>, Vec<(f64, Vec<f64>)>) {
    // The melt names first (Melt, Glass ...), so the melt is the bottom band; each name once.
    let melts = runs.iter().filter_map(|r| r.project.melt.and_then(|m| r.project.phases.get(m)).map(|e| &e.phase.name));
    let mut names: Vec<String> = vec![];
    for n in melts.chain(runs.iter().filter_map(Run::fit).flat_map(|f| &f.names)) {
        if !names.contains(n) {
            names.push(n.clone());
        }
    }
    let mut out: Vec<(f64, Vec<f64>)> = (0..runs.len())
        .filter_map(|k| {
            let (x, f) = (x_value(runs, ax, k)?, runs[k].fit()?);
            let tops = names.iter().scan(0.0, |sum, n| {
                *sum += f.names.iter().position(|m| m == n).map_or(0.0, |j| 100.0 * f.modes[j]);
                Some(*sum)
            });
            Some((x, tops.collect()))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    (names, out)
}

/// The names alone of a label of `assemblages`: "R1: Ol + melt; R2: melt" is "R1, R2".
fn run_names(label: &str) -> String {
    label.split("; ").map(|r| r.split(": ").next().unwrap_or(r)).collect::<Vec<_>>().join(", ")
}

/// Runs with both a temperature and a pressure: (T in \u{b0}C, P in GPa, "run: phase + phase", melt mode as a fraction).
/// Runs at the same temperature and pressure (a time series, a reversal) share one marker and one label.
fn assemblages(runs: &[Run]) -> Vec<(f64, f64, String, f64)> {
    let mut out: Vec<(f64, f64, String, f64)> = vec![];
    for q in (0..runs.len())
        .filter_map(|k| {
            let (t, p) = (x_value(runs, 1, k)?, x_value(runs, 2, k)?);
            let r = &runs[k];
            let f = r.fit();
            let short = |name: &str| r.project.phases.iter().find(|e| e.phase.name == name).and_then(|e| abbreviation(&e.choice)).unwrap_or(name).to_string();
            let phases = f.map_or("not solved".into(), |f| (0..f.names.len()).filter(|&j| f.modes[j] > 0.005).map(|j| short(&f.names[j])).collect::<Vec<_>>().join(" + "));
            let melt = f.zip(r.project.melt.and_then(|m| r.project.phases.get(m))).and_then(|(f, e)| f.names.iter().position(|n| *n == e.phase.name).map(|j| f.modes[j]));
            Some((t, p, format!("{}: {phases}", r.label), melt.unwrap_or(0.0)))
        })
    {
        match out.iter_mut().find(|o| o.0 == q.0 && o.1 == q.1) {
            Some(o) => (o.2, o.3) = (format!("{}; {}", o.2, q.2), o.3.max(q.3)),
            None => out.push(q),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_one_point_are_all_named() {
        assert_eq!(super::run_names("R1: Ol + melt; R 2: not solved"), "R1, R 2");
    }

    #[test]
    fn thermobar_columns() {
        let mut app = App::default();
        app.example();
        let mut p = app.doc.project.clone();
        p.meta.pressure = "1 GPa".into();
        p.meta.temperature = "1200 C".into();
        // A Cr-spinel is a spinel to Thermobar too.
        let mut sp = p.phases[p.phases.len() - 1].clone();
        sp.choice = "Chromite/Cr-spinel".into();
        p.phases.push(sp);
        let t = thermobar([("R1", &p)]);
        let (head, row) = t.split_once('\n').expect("two lines");
        assert!(head.starts_with("Sample_ID,P_kbar,T_K,SiO2_Liq,") && head.contains(",Fe3Fet_Liq,SiO2_Ol,") && head.contains(",SiO2_Sp,") && !head.contains("Other"), "{head}");
        assert!(row.starts_with("R1,10.0000,1473.1500,"), "{row}");
    }

    #[test]
    fn series_of_the_synthetic_example() {
        assert_eq!((leading("1250 C"), leading("P = 1.5 GPa"), leading("n/a"), leading("48 h.")), (Some(1250.0), Some(1.5), None, Some(48.0)));
        let mut app = App::default();
        app.example();
        let mut two = app.doc.project.clone();
        two.meta.temperature = "1300 C".into();
        two.phases[1].phase.name = "Ol".into();
        let runs = vec![Run::new("a/first.json", app.doc.project.clone()), Run::new("second.json", two)];
        assert_eq!((runs[0].label.as_str(), runs[0].file.as_str()), ("Synthetic example", "first.json"));
        let cols = columns(&runs);
        // Known answer of the example: Fe deficit 23.26 %, sum of yields 0.96.
        assert!((cols[0].1[0].unwrap() - 23.2558).abs() < 1e-3 && (cols[2].1[1].unwrap() - 0.96).abs() < 1e-6);
        let cols: Vec<(String, Vec<Option<f64>>)> = cols.into_iter().map(|c| (c.0, c.1)).collect();
        // Phase names are matched by name: "Olivine" exists in the first run only, "Ol" in the second.
        let names: Vec<&str> = cols.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(&names[5..8], ["Melt (wt.%)", "Olivine (wt.%)", "Ol (wt.%)"]);
        // Then the melt: the oxides it holds (SiO2, FeOT, MgO in the example) and its Mg#.
        assert_eq!(&names[8..], ["Melt SiO2 (wt.%)", "Melt FeOT (wt.%)", "Melt MgO (wt.%)", "Melt Mg#"]);
        assert!(cols[6].1[1].is_none() && cols[7].1[0].is_none());
        assert_eq!((x_value(&runs, 1, 1), x_value(&runs, 1, 0), x_value(&runs, 0, 1)), (Some(1300.0), None, Some(1.0)));
        // Melt MgO (index 6 of Comp) and the melt fraction of the fit, the axes of a Harker-type plot.
        assert_eq!(mb_core::comp::NAMES[6], "MgO");
        assert!(x_value(&runs, 4, 0).is_some() && x_value(&runs, 5, 0) == cols[5].1[0]);
        assert_eq!(csv(&runs).lines().count(), 3);
        // Only a run with both T and P goes on the P-T diagram.
        assert!(assemblages(&runs).is_empty());
        let mut pt = app.doc.project.clone();
        (pt.meta.temperature, pt.meta.pressure) = ("1250 C".into(), "10 kbar".into());
        let a = assemblages(&[Run::new("pt.json", pt.clone()), Run::new("pt again.json", pt)]);
        // Stacked modes: the bands of the last phase reach the sum of the modes, 100 %.
        let (names, st) = stacked(&runs, 0);
        assert_eq!((names.len(), st.len(), names[0].as_str()), (3, 2, "Melt"));
        assert!(st.iter().all(|(_, top)| (top[names.len() - 1] - 100.0).abs() < 1e-6 && top.windows(2).all(|w| w[1] >= w[0])), "{st:?}");
        // Melt names that are not next to each other (Melt, Glass, Melt) are still each counted once.
        let mut glass = app.doc.project.clone();
        let m = glass.melt.expect("melt");
        glass.phases[m].phase.name = "Glass".into();
        let mixed = [Run::new("1.json", app.doc.project.clone()), Run::new("2.json", glass), Run::new("3.json", app.doc.project.clone())];
        let (names, st) = stacked(&mixed, 0);
        assert_eq!((names.iter().filter(|n| *n == "Melt").count(), &names[..2]), (1, &["Melt".to_string(), "Glass".to_string()][..]));
        assert!(st.iter().all(|(_, top)| (top[names.len() - 1] - 100.0).abs() < 1e-6), "{st:?}");
        // Two runs at the same P and T: one marker, both labels.
        assert_eq!((a.len(), a[0].0, a[0].1, a[0].2.matches("Synthetic example:").count()), (1, 1250.0, 1.0, 2));
        assert!(a[0].2.starts_with("Synthetic example: melt + Ol") || a[0].2.starts_with("Synthetic example: Melt + Ol"), "{}", a[0].2);
        // Units: everything is brought to deg C, GPa and hours.
        let close = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-9);
        assert!(close(in_unit("1523 K", 0), 1249.85) && close(in_unit("1250 C", 0), 1250.0) && close(in_unit("T = 1250", 0), 1250.0));
        assert!(close(in_unit("15 kbar", 1), 1.5) && close(in_unit("1500 MPa", 1), 1.5) && close(in_unit("1.5 GPa", 1), 1.5));
        assert!(close(in_unit("15 \u{b1} 0.5 kbar", 1), 1.5) && close(in_unit("15-20 kbar", 1), 1.5) && close(in_unit("1 atm", 1), 1.01325e-4));
        assert!(close(in_unit("1,5 GPa", 1), 1.5) && close(in_unit("1,250 \u{b0}C", 0), 1250.0) && close(in_unit("0,125 GPa", 1), 0.125));
        let mut names = ["R10", "r2", "R2b", "MB-1", "R1"];
        names.sort_by_key(|n| natural(n));
        assert_eq!(names, ["MB-1", "R1", "r2", "R2b", "R10"]);
        assert!(close(in_unit("101.325 kPa", 1), 1.01325e-4) && close(in_unit("1e-4 GPa", 1), 1e-4) && close(in_unit("1.0E-4GPa", 1), 1e-4));
        assert!(in_unit("10^-4 GPa", 1).is_none() && in_unit("1 x 10^-4 GPa", 1).is_none());
        assert!(close(in_unit("1 250 \u{b0}C", 0), 1250.0) && close(in_unit("1\u{a0}523 K", 0), 1249.85) && close(in_unit("1250 \u{b0}C / 1523 K", 0), 1250.0));
        assert!(close(in_unit("2 h 30 min", 2), 2.5) && close(in_unit("1 d 12 h", 2), 36.0) && close(in_unit("48 h (2 days)", 2), 48.0) && close(in_unit("24-48 h", 2), 24.0) && close(in_unit("48 h 2 stages", 2), 48.0));
        assert!(close(in_unit("90 min", 2), 1.5) && close(in_unit("2 d", 2), 48.0) && close(in_unit("48 h.", 2), 48.0) && in_unit("n/a", 2).is_none());
        // A phase with an entered SD gives the run Monte Carlo error bars; the series file brings both runs back.
        let mut three = app.doc.project.clone();
        let mut sd = [0.0; mb_core::comp::N];
        sd[0] = 0.5;
        three.phases[0].sd = Some(sd);
        three.draws = 200;
        let runs = vec![runs.into_iter().next().unwrap(), Run::new("third.json", three)];
        let cols = columns(&runs);
        let b = cols[0].2[1].expect("band");
        assert!(cols[0].2[0].is_none() && b[0] <= b[1] && b[1] < b[2] && b[2] <= b[3]);
        let file = SeriesFile { modalyx_series: 1, runs: runs.iter().map(|r| (r.file.clone(), r.project.clone())).collect() };
        app.series.clear();
        app.add_run("set.modalyx-series", serde_json::to_string(&file).unwrap().as_bytes());
        assert_eq!((app.series.len(), app.series[1].file.as_str()), (2, "third.json"));
        // Only a run that no file holds asks a question before the window closes.
        let ctx = egui::Context::default();
        assert!(app.loose_run().is_none());
        app.series[1].loose = true;
        app.proceed(crate::Pending::Close, &ctx);
        assert!(!app.quit && app.confirm == Some(crate::Pending::CloseSeries));
        // Saving the project it came from puts it in a file.
        app.series[1].doc = serde_json::to_vec(&app.doc).unwrap();
        app.run_in_file();
        app.confirm = None;
        app.proceed(crate::Pending::Close, &ctx);
        assert!(std::mem::take(&mut app.quit) && app.confirm.is_none());
        // Runs taken away come back in their places: one of them, then all, also when another series took their place.
        let order = |a: &App| a.series.iter().map(|r| r.file.clone()).collect::<Vec<_>>();
        let was = order(&app);
        app.cleared = vec![(0, app.series.remove(0))];
        app.bring_back();
        app.take_all_runs();
        assert!(app.series.is_empty());
        app.bring_back();
        assert_eq!((order(&app), app.cleared.len()), (was.clone(), 0));
        app.add_run("set.modalyx-series", serde_json::to_string(&file).unwrap().as_bytes());
        assert_eq!((app.series.len(), app.cleared.len()), (2, 2));
        app.cleared.clear();
        // A run of a saved series has no project file to open; a project file keeps its analyses for "open".
        assert!(app.series[1].doc.is_empty() && workbook(&app.series).unwrap().starts_with(b"PK"));
        app.add_run("C:/runs/one.modalyx", &serde_json::to_vec(&app.doc).unwrap());
        assert_eq!((app.series.len(), app.series[0].path.as_str(), app.series[0].doc.is_empty()), (2, "C:/runs/one.modalyx", false));
    }
}
