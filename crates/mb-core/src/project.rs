//! A whole analysis as one serialisable value, and the function that runs it.
//! The interface and the command line both call `run`, so a saved project
//! reproduces the same numbers on another machine without the interface.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::balance::{fit, Fit, Mode, Phase, Spec};
use crate::charge::{joint, Charge, Joint};
use crate::cipw::{self, Norm};
use crate::comp::{Comp, NAMES};
use crate::mc::{self, McOut};
use crate::restore::{restore, Restore};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PhaseEntry {
    pub phase: Phase,
    /// One of `qc::CHOICES`.
    pub choice: String,
    /// Spatial domain, relict or quench status: recorded, not used by the whole-charge balance.
    pub domain: String,
    /// Approved analyses behind the mean (empty for a directly entered composition).
    pub spots: Vec<Comp>,
    pub spot_ids: Vec<String>,
    /// Sample SD of the mean's analyses, or a user-entered uncertainty.
    pub sd: Option<Comp>,
    /// Minor analytes of the analyses that have no row of their own (NiO, BaO, F ...):
    /// (name, mean wt.%, sample SD, analyses that report it). Balanced together as "Other".
    #[serde(default)]
    pub minor: Vec<(String, f64, Option<f64>, usize)>,
}

impl PhaseEntry {
    /// Component `i` was typed over the mean of the analyses, so their SD does not belong to it.
    pub fn edited(&self, i: usize) -> bool {
        // A box left with Tab rounds its value to four decimals: that is no edit.
        !self.spots.is_empty() && (crate::comp::mean(&self.spots)[i] - self.phase.comp[i]).abs() > 1e-4
    }

    pub fn any_edited(&self) -> bool {
        (0..crate::comp::N).any(|i| self.edited(i))
    }

    /// A total no real analysis of this phase has: a mistyped oxide. Wide limits, since magnetite (93 wt.% as FeOT)
    /// and hydrous glasses are fine; None for phases whose total is not bound to 100.
    pub fn total_doubt(&self) -> Option<String> {
        let low = match crate::qc::class_of(&self.choice) {
            crate::qc::Class::Nam => 85.0,
            crate::qc::Class::Hydrous => 75.0,
            _ if self.choice == "Silicate glass/melt" => 75.0,
            _ => 0.0,
        };
        let t = crate::comp::total(&self.phase.comp);
        // Metal and sulfide written as oxides total well above 100.
        let high = if matches!(self.choice.as_str(), "Metal/alloy" | "Sulfide") { f64::MAX } else { 105.0 };
        (t < low || t > high).then(|| format!("{} totals {t:.2} wt.%", self.phase.name))
    }

    /// SD of component `i`; None for one typed over the mean.
    pub fn sd_of(&self, i: usize) -> Option<f64> {
        self.sd.filter(|_| !self.edited(i)).map(|s| s[i])
    }

    /// The analyses as Monte Carlo draws them: a component typed over the mean keeps the typed value.
    fn drawn(&self) -> Vec<Comp> {
        let own: Vec<usize> = (0..crate::comp::N).filter(|&i| self.edited(i)).collect();
        let mut spots = self.spots.clone();
        for s in &mut spots {
            for &i in &own {
                s[i] = self.phase.comp[i];
            }
        }
        spots
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Meta {
    pub run_id: String,
    pub pressure: String,
    pub temperature: String,
    pub duration: String,
    pub capsule: String,
    pub liner: String,
    pub sample_metal_contact: String,
    pub notes: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub software: String,
    pub meta: Meta,
    pub charge: Charge,
    pub phases: Vec<PhaseEntry>,
    /// Index of the melt in `phases`: the Fe/Mg reference for restoration.
    pub melt: Option<usize>,
    pub spec: Spec,
    /// Fit that feeds restoration and Monte Carlo (workbook Inputs B6).
    pub source: Mode,
    /// RMSE tolerance (wt.%) that defines the feasible range of unknown load fractions.
    pub joint_tol: f64,
    pub seed: u64,
    pub draws: usize,
    /// Melt Fe3+/(total Fe): used for the CIPW norm of the melt and for the Fe2+-corrected K_D (0 = all Fe as FeO).
    #[serde(default)]
    pub cipw_fe3: f64,
    /// Monte Carlo draws one analysis per phase (heterogeneity) instead of a resampled mean.
    #[serde(default)]
    pub mc_single: bool,
}

impl Default for Project {
    fn default() -> Self {
        Project {
            software: SOFTWARE.into(),
            meta: Meta::default(),
            charge: Charge::default(),
            phases: vec![],
            melt: None,
            spec: Spec::default(),
            source: Mode::Dry,
            joint_tol: 0.05,
            seed: 20261202,
            draws: 2000,
            cipw_fe3: 0.0,
            mc_single: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Results {
    pub bulk: Result<Comp, String>,
    /// Wet mass fraction of each material from the weighed loads, when loads are known.
    pub load_fractions: Vec<f64>,
    pub joint: Option<Result<Joint, String>>,
    pub fits: Vec<(Mode, Result<Fit, String>)>,
    pub restore: Option<Result<Restore, String>>,
    pub mc: Option<Result<McOut, String>>,
}

/// Largest change of a phase proportion (wt.%) between the scales set and relative scales before the reported fit gets a note.
/// Set from four experiments: 0.9 and 2.4 wt.% in two charges, 6.9 and 24.5 wt.% in two others.
pub const WEIGHT_NOTE: f64 = 5.0;

pub fn run(p: &Project, with_mc: bool) -> Results {
    let phases: Vec<Phase> = p.phases.iter().map(|e| e.phase.clone()).collect();
    let mut out = Results {
        bulk: Err(String::new()),
        load_fractions: vec![],
        joint: None,
        fits: vec![],
        restore: None,
        mc: None,
    };
    let unknown = !p.charge.loads_known && p.charge.geometry.n_materials() > 1;
    if unknown {
        let j = joint(&p.charge, &phases, &p.spec, p.joint_tol);
        out.bulk = j.as_ref().map(|j| j.bulk).map_err(|e| e.clone());
        out.joint = Some(j);
    } else {
        match p.charge.bulk() {
            Ok((b, s)) => {
                out.bulk = Ok(b);
                out.load_fractions = s;
            }
            Err(e) => out.bulk = Err(e),
        }
    }
    let Ok(bulk) = out.bulk.clone() else { return out };
    // Minor-oxide rows: the whole-charge value mixes the materials like every other component.
    let mut spec = p.spec.clone();
    let mats = &p.charge.materials;
    let shares: Vec<f64> = match &out.joint {
        // Solved fractions are on the fitted basis: on the dry basis each material's value is scaled with its dry total.
        Some(Ok(j)) => (0..j.s.len()).map(|k| j.s[k] * if j.dry_basis { 100.0 / crate::comp::dry_total(&mats[k].comp) } else { 1.0 }).collect(),
        _ => out.load_fractions.clone(),
    };
    for e in &mut spec.extra {
        e.bulk = shares.iter().enumerate().map(|(k, s)| s * mats[k].minor_of(&e.name)).sum();
        let of = |x: &PhaseEntry| x.minor.iter().find(|m| m.0.eq_ignore_ascii_case(&e.name)).cloned();
        e.phases = p.phases.iter().map(|x| of(x).map_or(0.0, |m| m.1)).collect();
        e.spread = p.phases.iter().map(|x| of(x).map_or((0.0, 0), |m| (m.2.unwrap_or(0.0), m.3))).collect();
    }
    let p = &Project { spec, ..p.clone() };
    for mode in Mode::ALL {
        // Load fractions solved on one basis give a bulk on that basis only.
        let wet_fit = mode == Mode::Wet || (!p.spec.selected_dry && matches!(mode, Mode::SelectedRaw | Mode::SelectedNorm));
        let r = if unknown && wet_fit == p.spec.selected_dry {
            Err("Not available: the load fractions were solved on the other basis. Enter weighed loads to compare wet and dry.".to_string())
        } else {
            fit(&bulk, &phases, &p.spec, mode)
        };
        out.fits.push((mode, r));
    }
    // Weighting check on the reported fit: each oxide weighted by 1 % of its loaded amount (at least 0.01).
    let rel = Spec { scale: std::array::from_fn(|i| if p.spec.scale[i] > 0.0 { (0.01 * bulk[i]).max(0.01) } else { 0.0 }), ..p.spec.clone() };
    // Solved load fractions depend on the weighting as well: they are solved again with it.
    let rel_bulk = if unknown { joint(&p.charge, &phases, &rel, p.joint_tol).map(|j| j.bulk) } else { Ok(bulk) };
    if let (Some((_, Ok(f))), Ok(g)) = (out.fits.iter_mut().find(|(m, _)| *m == p.source), rel_bulk.and_then(|b| fit(&b, &phases, &rel, p.source))) {
        if let Some((d, j)) = (0..f.modes.len()).map(|j| (100.0 * (g.modes[j] - f.modes[j]).abs(), j)).max_by(|a, b| a.0.total_cmp(&b.0)) {
            if d > WEIGHT_NOTE {
                f.notes.push(format!(
                    "Weighting matters here: with each oxide weighted by 1 % of its loaded amount instead of the scales set{}, {} changes by {d:.1} wt.% ({:.1} instead of {:.1}). State the weighting used, and treat the proportions as uncertain by about that much.",
                    if unknown { " (and the load fractions solved again with it)" } else { "" },
                    f.names[j], 100.0 * g.modes[j], 100.0 * f.modes[j]
                ));
            }
        }
    }
    let source = out.fits.iter().find(|(m, _)| *m == p.source).and_then(|(_, r)| r.as_ref().ok());
    if let Some(f) = source {
        out.restore = Some(restore(f, &phases, p.melt));
        if with_mc {
            let spots: Vec<Vec<Comp>> = p.phases.iter().map(PhaseEntry::drawn).collect();
            let sds: Vec<Option<Comp>> = p.phases.iter().map(|e| e.sd).collect();
            // Solved load fractions have no weighed bulk to perturb: the bulk stays fixed then.
            let draw = |rng: &mut mc::Rng| p.charge.draw(rng);
            let bulk_draw: Option<&dyn Fn(&mut mc::Rng) -> Option<Comp>> = if !unknown && p.charge.uncertain() { Some(&draw) } else { None };
            out.mc = Some(mc::run(&bulk, bulk_draw, &phases, &spots, &sds, &p.spec, p.source, p.seed, p.draws, p.mc_single));
        }
    }
    out
}

/// Apparent k (total Fe) turned into the Fe2+-Mg exchange coefficient with the melt:
/// K_D = k / (1 - melt Fe3+/total Fe). Fe3+ in the mineral is neglected (good for olivine, a lower bound for pyroxene and spinel).
pub fn kd_fe2(p: &Project, k: f64) -> f64 {
    k / (1.0 - p.cipw_fe3).max(1e-9)
}

/// Volatile budget of the melt on the fit that feeds restoration, for a volatile-bearing charge:
/// (wt.% H2O + CO2 the melt would hold if it kept all of the charge's volatiles, 100 - analysed total of the melt).
/// The first is an upper bound when hydrous minerals, carbonate or a fluid are present; the second also
/// holds unanalysed elements, Fe3+ oxygen and beam effects. None without volatiles, melt or yield.
pub fn melt_volatiles(p: &Project, r: &Results) -> Option<(f64, f64)> {
    let bulk = r.bulk.as_ref().ok()?;
    let v = bulk[crate::comp::H2O] + bulk[crate::comp::CO2];
    let f = r.fits.iter().find(|(m, _)| *m == p.source)?.1.as_ref().ok()?;
    let melt = p.melt?;
    let y = f.y[f.idx.iter().position(|&j| j == melt)?];
    let c = &p.phases[melt].phase.comp;
    // Volatile-free melt mass per 100 g of loaded charge.
    let m = y * if f.dry_basis { crate::comp::dry_total(bulk) } else { 100.0 * crate::comp::dry_total(c) / crate::comp::total(c).max(1e-9) };
    (v > 0.0 && m > 0.0).then(|| (100.0 * v / (m + v), 100.0 - crate::comp::total(c)))
}

/// Mineral-melt exchange checks that are not part of the restoration table: one line per plagioclase.
pub fn exchange_notes(p: &Project) -> Vec<String> {
    let Some(melt) = p.melt.and_then(|m| p.phases.get(m)) else { return vec![] };
    p.phases
        .iter()
        .filter(|e| e.choice == "Plagioclase")
        .filter_map(|e| {
            let k = crate::qc::kd_ca_na(&e.phase.comp, &melt.phase.comp)?;
            Some(format!("{}: plagioclase-melt K_D(Ca-Na) = {k:.2}. Equilibrium values: {}.", e.phase.name, crate::qc::KD_CA_NA_GUIDE))
        })
        .collect()
}

fn num(v: f64) -> String {
    format!("{v:.6}")
}

/// CIPW norm of every melt-class phase (and of the phase marked as the melt).
pub fn melt_norms(p: &Project) -> Vec<(String, Norm)> {
    p.phases
        .iter()
        .enumerate()
        .filter(|(j, e)| (crate::qc::is_melt(&e.choice) || p.melt == Some(*j)) && crate::comp::dry_total(&e.phase.comp) > 0.0)
        .map(|(_, e)| (e.phase.name.clone(), cipw::norm(&cipw::Input::from_comp(&e.phase.comp, p.cipw_fe3))))
        .collect()
}

/// Why the fit should not be reported as it stands: two phases of one name (tables, charts and the run series
/// find a phase by its name) or an impossible phase total first, then `Fit::doubt`.
pub fn doubt(p: &Project, f: &crate::balance::Fit) -> Option<String> {
    if let Some(n) = f.names.iter().enumerate().find_map(|(j, n)| f.names[..j].contains(n).then_some(n)) {
        return Some(format!("two phases are named {n}: rename one on the Phases page"));
    }
    f.idx.iter().find_map(|&j| p.phases.get(j)?.total_doubt()).or_else(|| f.doubt())
}

/// Plain CSV report: opens directly in Excel.
pub fn report_csv(p: &Project, r: &Results) -> String {
    csv(report_rows(p, r))
}

/// Rows of cells as CSV, a cell quoted when it holds a comma, quote or line break.
pub fn csv(rows: impl IntoIterator<Item = Vec<String>>) -> String {
    let mut s = String::new();
    for cells in rows {
        let row: Vec<String> = cells
            .into_iter()
            .map(|c| if c.contains([',', '"', '\n', '\r']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c })
            .collect();
        s.push_str(&row.join(","));
        s.push('\n');
    }
    s
}

pub const SOFTWARE: &str = concat!("mb-core ", env!("CARGO_PKG_VERSION"));

/// The program as named in exports, with the DOI of all versions.
pub const CITE: &str = concat!("Modalyx ", env!("CARGO_PKG_VERSION"), " (Tiwari, 2027; https://doi.org/10.5281/zenodo.24786204)");

/// The report as rows of cells: the CSV and the Excel export are both written from this.
pub fn report_rows(p: &Project, r: &Results) -> Vec<Vec<String>> {
    let mut s: Vec<Vec<String>> = vec![];
    let mut line = |cells: Vec<String>| s.push(cells);
    line(vec!["Phase mass balance and Fe deficit report".into()]);
    // The version that calculated this report, not the one that first saved the project.
    line(vec!["Software".into(), CITE.into()]);
    for (k, v) in [
        ("Run ID", &p.meta.run_id),
        ("Pressure", &p.meta.pressure),
        ("Temperature", &p.meta.temperature),
        ("Duration", &p.meta.duration),
        ("Capsule", &p.meta.capsule),
        ("Liner", &p.meta.liner),
        ("Sample-metal contact", &p.meta.sample_metal_contact),
        ("Notes", &p.meta.notes),
    ] {
        line(vec![k.into(), v.clone()]);
    }
    line(vec!["Charge".into(), p.charge.geometry.label().into()]);
    line(vec!["Loads".into(), if p.charge.loads_known || p.charge.geometry.n_materials() == 1 { "weighed".into() } else { "solved from chemistry".into() }]);
    if let Some(Ok(j)) = &r.joint {
        for (k, m) in p.charge.materials.iter().take(j.s.len()).enumerate() {
            line(vec![format!("Load fraction {}", m.name), num(j.s[k]), num(j.range[k].0), num(j.range[k].1)]);
        }
        for n in &j.notes {
            line(vec!["Note".into(), n.clone()]);
        }
    }
    match &r.bulk {
        Ok(b) => {
            line(vec![]);
            line(std::iter::once("Component".to_string()).chain(NAMES.iter().map(|n| n.to_string())).collect());
            line(std::iter::once("Starting bulk (wt.%)".to_string()).chain(b.iter().map(|v| num(*v))).collect());
        }
        Err(e) => line(vec!["Bulk error".into(), e.clone()]),
    }
    if p.charge.uncertain() {
        for m in p.charge.materials.iter().take(p.charge.geometry.n_materials()) {
            line(std::iter::once(format!("1 SD of {} (entered, wt.%)", m.name)).chain(m.sd.iter().map(|v| num(*v))).collect());
        }
        if p.charge.geometry.n_materials() > 1 {
            line(vec!["1 SD of each weighed mass".into(), num(p.charge.weigh_sd)]);
        }
    }
    for e in &p.phases {
        line(std::iter::once(format!("{} [{}; n={}{}]", e.phase.name, e.choice, e.spots.len(), if e.any_edited() { "; edited by hand" } else { "" }))
            .chain(e.phase.comp.iter().map(|v| num(*v)))
            .collect());
        // Monte Carlo rests on these: with them the report can be calculated again.
        if e.sd.is_some() {
            line(std::iter::once(format!("1 SD of {} ({}, wt.%)", e.phase.name, if e.spots.len() < 2 { "entered" } else { "of the analyses" }))
                .chain((0..crate::comp::N).map(|i| e.sd_of(i).map_or(String::new(), num)))
                .collect());
        }
    }
    if p.phases.iter().any(|e| !e.minor.is_empty()) {
        line(vec![]);
        line(vec!["Minor analytes (part of Other; those listed under Minor-oxide rows are balanced on their own)".into()]);
        line(vec!["Phase".into(), "Analyte".into(), "Mean (wt.%)".into(), "SD".into(), "n".into()]);
        for e in &p.phases {
            for (name, mean, sd, n) in &e.minor {
                line(vec![e.phase.name.clone(), name.clone(), num(*mean), sd.map_or(String::new(), num), n.to_string()]);
            }
        }
    }
    if !p.spec.extra.is_empty() {
        line(vec![]);
        line(vec!["Minor-oxide rows".into(), "Fitted".into(), "Scale".into()].into_iter().chain(p.charge.materials.iter().take(p.charge.geometry.n_materials()).map(|m| format!("{} (wt.%)", m.name))).collect());
        for e in &p.spec.extra {
            line(vec![e.name.clone(), (e.fit as u8).to_string(), num(e.scale)].into_iter().chain(p.charge.materials.iter().take(p.charge.geometry.n_materials()).map(|m| num(m.minor_of(&e.name)))).collect());
        }
    }
    for (mode, f) in &r.fits {
        line(vec![]);
        line(vec![format!("Fit: {}", mode.label())]);
        let f = match f {
            Ok(f) => f,
            Err(e) => {
                line(vec!["Error".into(), e.clone()]);
                continue;
            }
        };
        line(vec!["Status".into(), f.status.clone()]);
        if let Some(why) = doubt(p, f) {
            line(vec!["Check this fit".into(), why]);
        }
        line(vec!["Basis".into(), if f.dry_basis { "dry".into() } else { "wet".into() }]);
        line(vec!["Weighted SS".into(), num(f.wss)]);
        line(vec!["RMSE (fitted space)".into(), num(f.rmse)]);
        line(vec!["Fitted oxides".into(), f.n_fit.to_string()]);
        line(vec!["Sum of yields".into(), num(f.sum_y)]);
        line(vec!["Gram determinant".into(), format!("{:e}", f.gram_det)]);
        line(vec!["Fe deficit D (g FeO eq. per 100 g initial)".into(), num(f.fe_d)]);
        line(vec!["Fe deficit (% of initial Fe)".into(), f.fe_pct.map_or("undefined (no initial Fe)".into(), num)]);
        line(vec!["Fe deficit (g Fe per 100 g initial)".into(), num(f.fe_elem)]);
        line(vec!["Phase".into(), "Yield y".into(), "Retained mode (wt.%)".into()]);
        for j in 0..f.names.len() {
            line(vec![f.names[j].clone(), num(f.y[j]), num(100.0 * f.modes[j])]);
        }
        line(vec!["Oxide".into(), "Target".into(), "Calculated".into(), "Calc - target".into(), "Fitted".into()]);
        for (name, bulk, calc, resid, fitted) in crate::balance::residual_rows(f) {
            line(vec![name, num(bulk), num(calc), num(resid), (fitted as u8).to_string()]);
        }
        for n in &f.notes {
            line(vec!["Note".into(), n.clone()]);
        }
    }
    if let Some(res) = &r.restore {
        line(vec![]);
        line(vec![format!("Fe restoration from {} (conditional sensitivity model)", p.source.label())]);
        match res {
            Err(e) => line(vec!["Not run".into(), e.clone()]),
            Ok(x) => {
                let f = r.fits.iter().find(|(m, _)| *m == p.source).and_then(|(_, f)| f.as_ref().ok()).unwrap();
                line(vec!["Status".into(), x.status.clone()]);
                line(vec!["Restored melt FeOT/MgO (bisection)".into(), num(x.z)]);
                line(vec!["Analytic root".into(), num(x.z_direct)]);
                line(vec!["Fe closure".into(), format!("{:e}", x.fe_closure)]);
                line(vec![
                    "Phase".into(),
                    "k (total Fe)".into(),
                    "K_D (Fe2+-Mg)".into(),
                    "Fe addition per old mass".into(),
                    "Restored yield".into(),
                    "Restored mode (wt.%)".into(),
                    "Equilibrium K_D".into(),
                    "K_D half-width".into(),
                    "K_D (Fe2+-Mg) against equilibrium".into(),
                    "K_D source".into(),
                ]);
                for j in 0..f.names.len() {
                    let mut row = vec![f.names[j].clone(), num(x.k[j]), num(kd_fe2(p, x.k[j])), num(x.delta[j]), num(x.y[j]), num(100.0 * x.modes[j])];
                    let choice = p.phases.iter().find(|e| e.phase.name == f.names[j]).map(|e| e.choice.as_str());
                    if let Some((word, mid, half, source)) = choice.and_then(|c| crate::qc::kd_check(c, kd_fe2(p, x.k[j]))) {
                        row.extend([num(mid), num(half), word.to_string(), source.to_string()]);
                    }
                    line(row);
                }
                line(vec!["Note".into(), format!("k uses total Fe. K_D (Fe2+-Mg) = k / (1 - melt Fe3+/total Fe), with melt Fe3+/total Fe = {} (the value also used for the CIPW norm); Fe3+ in the minerals is neglected.", p.cipw_fe3)]);
                for n in exchange_notes(p) {
                    line(vec!["Note".into(), n]);
                }
                line(std::iter::once("Restored composition".to_string()).chain(NAMES.iter().map(|n| n.to_string())).collect());
                for j in 0..f.names.len() {
                    line(std::iter::once(f.names[j].clone()).chain(x.comps[j].iter().map(|v| num(*v))).collect());
                }
            }
        }
    }
    if let Some((implied, by_diff)) = melt_volatiles(p, r) {
        line(vec![]);
        line(vec!["Melt volatile budget".into()]);
        line(vec!["H2O + CO2 in the melt if it holds all volatiles of the charge (wt.%)".into(), num(implied)]);
        line(vec!["100 - analysed total of the melt (wt.%)".into(), num(by_diff)]);
        line(vec!["Note".into(), "The first value is an upper bound when hydrous minerals, carbonate or a fluid are present. A by-difference value well below it points to volatile loss or a fluid; well above it, to unanalysed elements, Fe3+ or beam damage.".into()]);
    }
    if let Some(Ok(m)) = &r.mc {
        line(vec![]);
        line(vec![format!("Monte Carlo on {} ({})", m.mode.label(), if p.mc_single { "one analysis per phase and draw: heterogeneity" } else { "uncertainty of the means" })]);
        line(vec!["Seed".into(), m.seed.to_string()]);
        line(vec!["Draws attempted / feasible".into(), m.attempted.to_string(), m.feasible.to_string()]);
        line(vec!["Boundary fraction".into(), num(m.boundary)]);
        line(vec!["Verdict".into(), m.verdict.clone()]);
        line(vec!["Quantity".into(), "Median".into(), "16 %".into(), "84 %".into(), "2.5 %".into(), "97.5 %".into()]);
        let q = |name: String, q: &mc::Quant, k: f64| {
            vec![name, num(k * q.median), num(k * q.lo68), num(k * q.hi68), num(k * q.lo95), num(k * q.hi95)]
        };
        for j in 0..m.names.len() {
            line(q(format!("{} mode (wt.%)", m.names[j]), &m.modes[j], 100.0));
        }
        line(q("Sum of yields".into(), &m.sum_y, 1.0));
        line(q("Fe deficit (%)".into(), &m.fe_pct, 1.0));
        for n in &m.notes {
            line(vec!["Note".into(), n.clone()]);
        }
    }
    let norms = melt_norms(p);
    if !norms.is_empty() {
        let col = |label: &str, f: &dyn Fn(&(String, Norm)) -> String| -> Vec<String> {
            std::iter::once(label.to_string()).chain(norms.iter().map(f)).collect()
        };
        line(vec![]);
        line(vec![format!(
            "CIPW norm (Hollocher workbook steps after Johannsen 1931; volatile-free, normalised to 100 %; Fe3+/total Fe = {})",
            p.cipw_fe3
        )]);
        line(col("Corrected analysis (wt.%)", &|x| x.0.clone()));
        for (k, name) in cipw::PCT.iter().enumerate().take(11) {
            line(col(name, &|x| num(x.1.corrected[k])));
        }
        line(col("Cr2O3", &|x| num(x.1.corrected[19])));
        line(col("Normative mineral (wt.%)", &|x| x.0.clone()));
        for (k, name) in cipw::MINERALS.iter().enumerate() {
            if norms.iter().any(|(_, n)| n.wt[k] != 0.0) {
                line(col(name, &|x| num(x.1.wt[k])));
            }
        }
        line(col("Total", &|x| num(x.1.total)));
        line(col("Normative mineral (vol.%)", &|x| x.0.clone()));
        for (k, name) in cipw::MINERALS.iter().enumerate() {
            if norms.iter().any(|(_, n)| n.vol[k] != 0.0) {
                line(col(name, &|x| num(x.1.vol[k])));
            }
        }
        line(col("Density of the normative assemblage (g/cc)", &|x| num(x.1.density)));
        line(col("100 Ca/(Ca+Na) in plagioclase", &|x| num(x.1.an)));
        line(col("100 Mg/(Mg+Fe2+) in rock", &|x| num(x.1.mg_rock)));
        line(col("100 Mg/(Mg+Fe2+) in silicates", &|x| num(x.1.mg_sil)));
        line(col("Differentiation index", &|x| num(x.1.di)));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comp::{from_pairs, Comp, N};

    /// A charge of 60 % olivine and 40 % melt, with 2 wt.% H2O loaded: the checks added with the bulk uncertainty.
    #[test]
    fn bulk_uncertainty_volatiles_and_corrected_kd() {
        let ol: Comp = from_pairs([("SiO2", 40.0), ("FeO", 12.0), ("MgO", 48.0)]);
        let gl: Comp = from_pairs([("SiO2", 52.0), ("Al2O3", 16.0), ("FeO", 9.0), ("MgO", 9.0), ("CaO", 11.0), ("Na2O", 3.0)]);
        let mut p = Project::default();
        let mut bulk = [0.0; N];
        for i in 0..N {
            bulk[i] = 0.98 * (0.6 * ol[i] + 0.4 * gl[i]);
        }
        bulk[crate::comp::H2O] = 2.0;
        p.charge.materials[0].comp = bulk;
        for (name, c, choice) in [("Olivine", ol, "Olivine"), ("Glass", gl, "Silicate glass/melt")] {
            p.phases.push(PhaseEntry {
                phase: Phase { name: name.into(), comp: c, active: true, restore: true, k_override: None },
                choice: choice.into(),
                domain: String::new(),
                spots: vec![],
                spot_ids: vec![],
                sd: None,
                minor: vec![],
            });
        }
        p.melt = Some(1);
        p.draws = 300;
        // Nothing varies yet.
        assert!(run(&p, true).mc.unwrap().is_err());
        p.charge.materials[0].sd[0] = 0.5;
        let r = run(&p, true);
        let m = r.mc.clone().unwrap().unwrap();
        assert!(m.modes[0].hi95 > m.modes[0].lo95, "bulk SD widens the modes");
        assert!(m.notes.iter().any(|n| n.starts_with("The starting bulk varies")));
        // 2 g H2O with 0.4 x 98 g of melt: 2 / 41.2 = 4.85 wt.%; the glass total is 100, so nothing by difference.
        let (implied, by_diff) = melt_volatiles(&p, &r).unwrap();
        assert!((implied - 100.0 * 2.0 / 41.2).abs() < 0.05 && by_diff.abs() < 1e-9, "{implied} {by_diff}");
        p.cipw_fe3 = 0.2;
        assert!((kd_fe2(&p, 0.24) - 0.30).abs() < 1e-12);
    }

    /// The note on weighting: absent for an exact mixture, present when a minor oxide disagrees with the majors.
    #[test]
    fn weighting_note() {
        let a: Comp = from_pairs([("SiO2", 40.0), ("MgO", 60.0)]);
        let b: Comp = from_pairs([("SiO2", 80.0), ("MgO", 10.0), ("Na2O", 10.0)]);
        let mut p = Project::default();
        for (name, c) in [("A", a), ("B", b)] {
            let phase = Phase { name: name.into(), comp: c, active: true, restore: true, k_override: None };
            p.phases.push(PhaseEntry { phase, choice: String::new(), domain: String::new(), spots: vec![], spot_ids: vec![], sd: None, minor: vec![] });
        }
        let note = |p: &Project| {
            let r = run(p, false);
            let f = r.fits.iter().find(|(m, _)| *m == p.source).unwrap().1.clone().unwrap();
            f.notes.iter().any(|n| n.starts_with("Weighting matters"))
        };
        p.charge.materials[0].comp = std::array::from_fn(|i| 0.5 * a[i] + 0.5 * b[i]);
        assert!(!note(&p));
        // Two phases of one name are told.
        let mut q = p.clone();
        q.phases[1].phase.name = "A".into();
        let why = |p: &Project| doubt(p, run(p, false).fits[1].1.as_ref().unwrap());
        assert!(why(&p).is_none() && why(&q).unwrap().contains("two phases are named A"));
        p.charge.materials[0].comp[crate::comp::NAMES.iter().position(|n| *n == "Na2O").unwrap()] = 1.0;
        assert!(note(&p));
        // Load fractions solved from the chemistry: the check solves them again and finds the same exact mixture.
        p.charge.geometry = crate::charge::Geometry::Bilayer;
        (p.charge.materials[0].comp, p.charge.materials[1].comp, p.charge.loads_known) = (a, b, false);
        assert!(matches!(run(&p, false).joint, Some(Ok(_))) && !note(&p));
    }
}
