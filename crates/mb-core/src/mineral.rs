//! Mineral formulas as tests: does an analysis fill the sites of a mineral, and what is the mineral called?
//! The cation numbers come from the ratios of the oxides, so a low or high total does not change them, and an
//! oxide that was not measured counts as zero. Iron is taken as Fe2+ and, where a mineral holds Fe3+, as
//! much Fe3+ as the cation sum asks for (Droop 1987).
//!
//! Scored on published analyses (see the manual): the LEPR compilation of experiments, which is independent of
//! the reference bands, and natural minerals and glasses of PetDB, which may share entries with them.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::comp::{self, Comp};
use crate::formula::{apfu, ternary};

const SI: usize = 0;
const TI: usize = 1;
const AL: usize = 2;
const CR: usize = 3;
const FE: usize = 4;
const MN: usize = 5;
const MG: usize = 6;
const CA: usize = 7;
const NA: usize = 8;
const K: usize = 9;
const P: usize = 10;

/// How far `v` lies outside `lo..hi`, in units of `tol`.
fn dep(v: f64, lo: f64, hi: f64, tol: f64) -> f64 {
    (lo - v).max(v - hi).max(0.0) / tol
}

/// Cations scaled to the ideal sum `t` per `x` oxygens, the Fe3+ among them, and the relative cation-sum
/// error that Fe3+ cannot explain (`ferric`: the mineral holds Fe3+).
fn sites(c: &Comp, x: f64, t: f64, ferric: bool) -> Option<([f64; 11], f64, f64)> {
    let (a, s) = apfu(c, x)?;
    let a3 = a.map(|v| v * t / s);
    if !ferric || s <= t {
        return Some((a3, 0.0, (s - t) / t));
    }
    let need = 2.0 * x * (1.0 - t / s);
    let fe3 = need.min(a3[FE]);
    // All Fe as Fe3+ brings more oxygen: what stays above the ideal sum is the error.
    let rest = (s * x / (x + 0.5 * a[FE]) - t).max(0.0) / t;
    Some((a3, fe3, if need <= a3[FE] { 0.0 } else { rest }))
}

/// Departure of an analysis from the formula and sites of a mineral choice: 0 fits, up to 1 is within the
/// scatter of good analyses, above it is another phase, a mixed spot or quench. None for choices without a test.
pub fn misfit(choice: &str, c: &Comp) -> Option<f64> {
    let total = comp::dry_total(c);
    // Cation-sum error on the scale of the site departures: 1.5 % is the limit of a good analysis.
    let sum = |e: f64| e.abs() / 0.015;
    Some(match choice {
        "Olivine" => {
            let (a, _, e) = sites(c, 4.0, 3.0, false)?;
            sum(e) * 0.6 + dep(a[SI], 0.95, 1.04, 0.04) + dep(a[AL] + a[CR] + a[TI], 0.0, 0.03, 0.05) + dep(a[NA] + a[K] + a[P], 0.0, 0.02, 0.03)
        }
        "Orthopyroxene" | "Clinopyroxene" => {
            let (a, fe3, e) = sites(c, 6.0, 4.0, true)?;
            let opx = a[CA] < 0.125 && a[NA] < 0.12;
            // Al beyond Tschermak and jadeite proportions, K and P mark a basaltic melt, whose cation sum can close by chance.
            let m = sum(e) * 0.75
                + dep(a[SI], 1.45, 2.03, 0.04)
                + dep(a[AL] + a[CR], 0.0, if opx { 0.5 } else { 0.45 + a[NA].min(0.6) }, 0.1)
                + dep(a[TI], 0.0, 0.2, 0.05)
                + dep(a[K], 0.0, 0.012, 0.012)
                + dep(a[P], 0.0, 0.004, 0.006)
                + dep(a[CA] + a[NA], 0.0, 1.04, 0.05)
                // Porous or volatile-rich quench has the ratios of its melt and a total no pyroxene has.
                + dep(total, 94.0, 104.0, 3.0)
                // Fe3+ beyond what Na and Al on the tetrahedral site ask for is a sign of a wrong formula.
                + dep(fe3, 0.0, a[NA] + (2.0 - a[SI]).max(0.0) + 0.05, 0.1);
            if opx == (choice == "Orthopyroxene") { m } else { m + dep(a[CA] + a[NA], 0.125, if opx { 4.0 } else { 0.125 }, 0.03) + 0.5 }
        }
        "Garnet" => {
            let (a, fe3, e) = sites(c, 12.0, 8.0, true)?;
            sum(e) * 0.75
                + dep(a[SI], 2.75, 3.6, 0.1)
                + dep(a[AL] + a[CR] + fe3 + a[TI], 1.15, 2.4, 0.1)
                // Between the two, the analysis is an aluminous pyroxene before it is a majorite.
                + dep(a[AL] + a[CR] + fe3 + a[TI], 1.5, 2.4, 0.4)
                + dep(total, 94.0, 104.0, 3.0)
                + dep(a[NA] + a[K], 0.0, 0.15, 0.1)
                + dep(a[K], 0.0, 0.03, 0.03)
                + dep(a[CA] + a[MG] + a[MN] + a[FE] - fe3, 2.6, 3.6, 0.15)
        }
        "Plagioclase" | "Alkali feldspar" => {
            let (a, _, e) = sites(c, 8.0, 5.0, false)?;
            let [an, _, or] = ternary(choice, c)?;
            let alkali = or >= 10.0 && or > an;
            sum(e) * 0.6
                + dep(a[SI], 1.95, 3.04, 0.05)
                + dep(a[AL], 0.9, 2.05, 0.05)
                + dep(a[CA] + a[NA] + a[K], 0.88, 1.08, 0.05)
                + dep(a[MG] + a[FE] + a[MN] + a[TI], 0.0, 0.08, 0.05)
                + if alkali == (choice == "Alkali feldspar") { 0.0 } else { 0.5 + dep(or, if alkali { 0.0 } else { 10.0 }, if alkali { 10.0 } else { 100.0 }, 10.0) }
        }
        "Nepheline" => {
            // Vacancies (excess silica) are common: the framework is the test, not the sum.
            let (a, _) = apfu(c, 4.0)?;
            dep(a[SI] + a[AL], 1.95, 2.04, 0.03) + dep(a[SI], 0.93, 1.25, 0.04) + dep(a[NA] + a[K] + a[CA], 0.72, 1.05, 0.05) + dep(a[MG] + a[FE] + a[TI], 0.0, 0.08, 0.04)
        }
        "Leucite" => {
            let (a, _, e) = sites(c, 6.0, 4.0, false)?;
            sum(e) * 0.5 + dep(a[SI], 1.9, 2.15, 0.05) + dep(a[AL], 0.82, 1.05, 0.05) + dep(a[K], 0.75, 1.05, 0.06) + dep(a[CA], 0.0, 0.05, 0.05)
        }
        "Quartz" => {
            let (a, _) = apfu(c, 2.0)?;
            dep(a[SI], 0.97, 1.0, 0.012) + dep(total, 90.0, 104.0, 4.0)
        }
        "Rutile" => {
            let (a, _) = apfu(c, 2.0)?;
            dep(a[TI], 0.93, 1.0, 0.04)
        }
        "Ilmenite" => {
            let (a, _, e) = sites(c, 3.0, 2.0, true)?;
            // Below 0.7 Ti the same oxides are titanomagnetite: total Fe alone cannot tell, the Ti content does.
            sum(e) * 0.4 + dep(a[TI], 0.7, 1.03, 0.03) + dep(a[SI] + a[CA], 0.0, 0.05, 0.03) + dep(a[AL] + a[CR], 0.0, 0.2, 0.1)
        }
        "Mg-Al spinel" | "Chromite/Cr-spinel" | "Magnetite series" => {
            let (a, fe3, e) = sites(c, 4.0, 3.0, true)?;
            let iron = fe3 + 2.0 * a[TI];
            let kind = if iron > a[AL] && iron > a[CR] {
                "Magnetite series"
            } else if a[CR] >= 0.25 * (a[CR] + a[AL]) {
                "Chromite/Cr-spinel"
            } else {
                "Mg-Al spinel"
            };
            // High-temperature spinels hold vacancies (towards Al2O3), so the sum is a softer test than in silicates.
            sum(e) * 0.4 + dep(a[SI], 0.0, 0.04, 0.03) + dep(a[CA], 0.0, 0.04, 0.03) + dep(a[MG] + a[FE] + a[MN], 0.75, 3.0, 0.1) + dep(a[NA] + a[K], 0.0, 0.04, 0.03) + dep(a[TI], 0.0, 1.05, 0.03) + dep(total, 72.0, 110.0, 5.0) + if kind == choice { 0.0 } else { 0.6 }
        }
        "Corundum" => {
            let (a, _) = apfu(c, 3.0)?;
            dep(a[AL] + a[CR], 1.88, 2.0, 0.06)
        }
        "Al2SiO5 polymorph" => {
            let (a, _, e) = sites(c, 5.0, 3.0, false)?;
            sum(e) * 0.4 + dep(a[AL] + a[CR] + a[FE], 1.92, 2.06, 0.05) + dep(a[SI], 0.94, 1.05, 0.04)
        }
        "Ca-perovskite" => {
            let (a, _, e) = sites(c, 3.0, 2.0, true)?;
            sum(e) * 0.4 + dep(a[CA] + a[NA], 0.85, 1.05, 0.05) + dep(a[TI] + a[SI], 0.75, 1.05, 0.06) + dep(a[MG] + a[MN], 0.0, 0.12, 0.06)
        }
        "Titanite" => {
            let (a, _, _) = sites(c, 5.0, 3.0, false)?;
            dep(a[CA], 0.88, 1.06, 0.05) + dep(a[SI], 0.9, 1.08, 0.05) + dep(a[TI], 0.5, 1.05, 0.06) + dep(a[TI] + a[AL] + a[FE], 0.85, 1.12, 0.05)
        }
        "Ferropericlase" => {
            let (a, s) = apfu(c, 1.0)?;
            dep((a[MG] + a[FE] + a[MN]) / s, 0.93, 1.0, 0.03) + dep(a[MG] / s, 0.15, 1.0, 0.05) + dep(total, 85.0, 110.0, 5.0)
        }
        "Melilite" => {
            let (a, _, e) = sites(c, 7.0, 5.0, true)?;
            sum(e) * 0.5 + dep(a[CA] + a[NA] + a[K], 1.85, 2.08, 0.05) + dep(a[SI], 0.95, 2.08, 0.06) + dep(a[MG] + a[FE] + a[AL] + a[SI], 2.85, 3.15, 0.06) + dep(a[FE], 0.0, 0.5, 0.1)
        }
        "Cordierite" => {
            let (a, _, e) = sites(c, 18.0, 11.0, false)?;
            sum(e) * 0.5 + dep(a[SI], 4.8, 5.2, 0.12) + dep(a[AL], 3.7, 4.15, 0.12) + dep(a[MG] + a[FE] + a[MN], 1.8, 2.15, 0.12)
        }
        "Epidote group" => {
            // All Fe as Fe3+.
            let (a, s) = apfu(c, 12.5)?;
            let f = 12.5 / (12.5 + 0.5 * a[FE]);
            let a = a.map(|v| v * f);
            sum((s * f - 8.0) / 8.0) * 0.5 + dep(a[SI], 2.9, 3.12, 0.06) + dep(a[CA], 1.6, 2.06, 0.08) + dep(a[AL] + a[FE] + a[CR], 2.85, 3.2, 0.08) + dep(total, 93.0, 99.5, 1.5)
        }
        "Amphibole" => {
            let (a, _) = apfu(c, 23.0)?;
            let big = a[CA] + a[NA] + a[K];
            let small = a[SI] + a[TI] + a[AL] + a[CR] + a[FE] + a[MN] + a[MG];
            dep(small, 12.95, 13.65, 0.15)
                + dep(a[SI], 5.5, 8.05, 0.12)
                + dep(big, 1.7, 3.08, 0.12)
                + dep(a[SI] + a[AL] - 8.0, -0.3, 1.45, 0.15)
                + dep(a[MG] + a[FE] + a[MN], 2.9, 5.3, 0.15)
                + dep(a[P], 0.0, 0.03, 0.03)
                + dep(total, 94.5, 99.2, 1.0)
        }
        "Biotite group" | "White mica" => {
            let (a, _) = apfu(c, 11.0)?;
            let small = a[SI] + a[TI] + a[AL] + a[CR] + a[FE] + a[MN] + a[MG];
            let tri = choice == "Biotite group";
            let (lo, hi) = if tri { (6.65, 7.12) } else { (5.92, 6.25) };
            dep(small, lo, hi, 0.1) + dep(a[SI], if tri { 2.5 } else { 2.85 }, if tri { 3.25 } else { 3.7 }, 0.08) + dep(a[NA] + a[K], 0.72, 1.06, 0.07) + dep(a[CA], 0.0, 0.06, 0.04) + dep(total, 88.0, 99.0, 1.5)
        }
        "Apatite" => dep(c[P], 37.0, 48.0, 2.0) + dep(c[CA], 43.0, 58.0, 2.5),
        "Calcite" | "Dolomite group" => {
            // Oxides of a carbonate total 44 to 62 wt.% without their CO2.
            let (a, s) = apfu(c, 1.0)?;
            let m = a[CA] + a[MG] + a[FE] + a[MN];
            let ca = a[CA] / m.max(1e-9);
            dep(total, 42.0, 64.0, 2.0) + dep(m / s, 0.97, 1.0, 0.02) + if (ca >= 0.85) == (choice == "Calcite") { 0.0 } else { 0.6 }
        }
        _ => return None,
    })
}

/// The mineral choices with a structural test, in the order they win a tie.
pub const TESTED: [&str; 28] = [
    "Olivine", "Orthopyroxene", "Clinopyroxene", "Garnet", "Plagioclase", "Alkali feldspar", "Mg-Al spinel", "Chromite/Cr-spinel", "Magnetite series", "Ilmenite", "Rutile", "Quartz", "Nepheline",
    "Leucite", "Melilite", "Al2SiO5 polymorph", "Corundum", "Ca-perovskite", "Titanite", "Ferropericlase", "Cordierite", "Epidote group", "Amphibole", "Biotite group", "White mica", "Apatite", "Calcite", "Dolomite group",
];

/// The choices an analysis fits (misfit up to 1), best first.
pub fn fits(c: &Comp) -> Vec<(&'static str, f64)> {
    let mut v: Vec<(&'static str, f64)> = TESTED.iter().filter_map(|k| misfit(k, c).filter(|m| *m <= 1.0).map(|m| (*k, m))).collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    // An amphibole also closes a pyroxene formula within a percent or two: the alkalis or the Ca content, with a
    // total that leaves room for water, decide. Measured on the published analyses: a lower limit of the total (98.5)
    // loses some 200 amphiboles to save 10 pyroxenes, and asking for a competitive misfit loses 7 to save 10.
    if let Some(k) = v.iter().position(|f| f.0 == "Amphibole") {
        let water = comp::dry_total(c) < 98.9 && (c[NA] + c[K] >= 0.9 || (8.0..13.5).contains(&c[CA]));
        let amp = v.remove(k);
        v.insert(if water { 0 } else { v.len() }, amp);
    }
    v
}

/// The species name within a mineral group, from the composition: diopside, forsterite, pyrope, labradorite ...
/// Names by the dominant end-member; pyroxenes after Morimoto (1988), feldspars after Deer, Howie & Zussman
/// (1992), calcic amphiboles after Leake et al. (1997). None where the group has no further name here.
pub fn species(choice: &str, c: &Comp) -> Option<&'static str> {
    let top = |v: &[(&'static str, f64)]| v.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)).filter(|b| b.1 > 0.0).map(|b| b.0);
    Some(match choice {
        "Olivine" => {
            let (a, _) = apfu(c, 4.0)?;
            if a[CA] > 0.5 { "monticellite" } else { top(&[("forsterite", a[MG]), ("fayalite", a[FE]), ("tephroite", a[MN])])? }
        }
        "Orthopyroxene" => {
            let [_, en, fs] = ternary(choice, c)?;
            if en >= fs { "enstatite" } else { "ferrosilite" }
        }
        "Clinopyroxene" => {
            let (a, fe3, _) = sites(c, 6.0, 4.0, true)?;
            let quad = a[CA] + a[MG] + a[FE] - fe3;
            let q = quad / (quad + 2.0 * a[NA]).max(1e-9);
            let [wo, en, fs] = ternary(choice, c).unwrap_or_default();
            match () {
                _ if q < 0.2 => if fe3 > a[AL] { "aegirine" } else { "jadeite" },
                _ if q < 0.8 => if fe3 > a[AL] { "aegirine-augite" } else { "omphacite" },
                _ if wo >= 45.0 => if en >= fs { "diopside" } else { "hedenbergite" },
                _ if wo >= 20.0 => "augite",
                _ if wo >= 5.0 => "pigeonite",
                _ => if en >= fs { "clinoenstatite" } else { "clinoferrosilite" },
            }
        }
        "Garnet" => {
            let (a, fe3, _) = sites(c, 12.0, 8.0, true)?;
            match top(&[("pyrope", a[MG]), ("almandine", a[FE] - fe3), ("grossular", a[CA]), ("spessartine", a[MN])])? {
                _ if a[SI] > 3.12 => "majoritic garnet",
                "grossular" => top(&[("grossular", a[AL]), ("andradite", fe3), ("uvarovite", a[CR])])?,
                "pyrope" if a[CR] > a[AL] => "knorringite",
                n => n,
            }
        }
        "Plagioclase" | "Alkali feldspar" => {
            let [an, ab, or] = ternary(choice, c)?;
            let x = 100.0 * an / (an + ab).max(1e-9);
            match () {
                _ if or > 37.0 => if ab > 5.0 { "sanidine or orthoclase" } else { "K-feldspar" },
                _ if or >= 10.0 && or > an => "anorthoclase",
                _ if x < 10.0 => "albite",
                _ if x < 30.0 => "oligoclase",
                _ if x < 50.0 => "andesine",
                _ if x < 70.0 => "labradorite",
                _ if x < 90.0 => "bytownite",
                _ => "anorthite",
            }
        }
        "Mg-Al spinel" | "Chromite/Cr-spinel" | "Magnetite series" => {
            let (a, fe3, _) = sites(c, 4.0, 3.0, true)?;
            let mg = a[MG] >= a[FE] - fe3;
            match top(&[("Al", a[AL]), ("Cr", a[CR]), ("Fe", fe3), ("Ti", 2.0 * a[TI])])? {
                "Al" => if mg { "spinel" } else { "hercynite" },
                "Cr" => if mg { "magnesiochromite" } else { "chromite" },
                "Ti" => "ulv\u{f6}spinel",
                _ => if mg { "magnesioferrite" } else if a[TI] > 0.1 { "titanomagnetite" } else { "magnetite" },
            }
        }
        "Nepheline" => {
            let (a, _) = apfu(c, 4.0)?;
            if a[K] > a[NA] { "kalsilite" } else { "nepheline" }
        }
        "Corundum" => {
            let (a, _) = apfu(c, 3.0)?;
            if a[CR] > a[AL] { "eskolaite" } else { "corundum" }
        }
        "Ca-perovskite" => {
            let (a, _) = apfu(c, 3.0)?;
            if a[TI] >= a[SI] { "perovskite" } else { "CaSiO3" }
        }
        "Melilite" => {
            let (a, _) = apfu(c, 7.0)?;
            if a[MG] + a[FE] >= 0.5 * a[AL] { "\u{e5}kermanite" } else { "gehlenite" }
        }
        "Ferropericlase" => {
            let (a, _) = apfu(c, 1.0)?;
            if a[MG] >= a[FE] { "periclase" } else { "w\u{fc}stite" }
        }
        "Biotite group" => {
            let (a, _) = apfu(c, 11.0)?;
            if a[MG] >= a[FE] { "phlogopite" } else { "annite" }
        }
        "White mica" => {
            let (a, _) = apfu(c, 11.0)?;
            if a[NA] > a[K] { "paragonite" } else if a[SI] > 3.25 { "phengite" } else { "muscovite" }
        }
        "Calcite" | "Dolomite group" => {
            let (a, _) = apfu(c, 1.0)?;
            let m = a[CA] + a[MG] + a[FE] + a[MN];
            if a[CA] > 0.75 * m { "calcite" } else if a[CA] > 0.25 * m { if a[FE] + a[MN] > a[MG] { "ankerite" } else { "dolomite" } } else { top(&[("magnesite", a[MG]), ("siderite", a[FE]), ("rhodochrosite", a[MN])])? }
        }
        "Amphibole" => {
            // 13 cations without Ca, Na and K (13eCNK); B filled with Ca, then Na.
            let (a, _) = apfu(c, 23.0)?;
            let f = 13.0 / (a[SI] + a[TI] + a[AL] + a[CR] + a[FE] + a[MN] + a[MG]);
            let a = a.map(|v| v * f);
            let nab = (2.0 - a[CA]).clamp(0.0, a[NA]);
            let on_a = a[NA] - nab + a[K];
            let mg = a[MG] >= a[FE];
            match () {
                _ if a[CA] < 1.0 && nab < 0.5 => "Mg-Fe-Mn amphibole",
                _ if nab >= 1.5 => "sodic amphibole",
                _ if nab >= 0.5 && a[CA] < 1.5 => if on_a >= 0.5 && a[SI] >= 7.5 { "richterite" } else { "sodic-calcic amphibole" },
                _ if a[TI] >= 0.5 && a[SI] < 6.5 && on_a >= 0.5 => "kaersutite",
                _ if on_a >= 0.5 => if a[SI] >= 6.5 { "edenite" } else if mg { "pargasite" } else { "hastingsite" },
                _ if a[SI] >= 7.5 => if a[MG] >= 9.0 * a[FE] { "tremolite" } else { "actinolite" },
                _ if a[SI] >= 6.5 => "hornblende",
                _ => "tschermakite",
            }
        }
        _ => return None,
    })
}

/// "diopside (En 48.1 Fs 5.2 Wo 46.7)": the species with its end-member proportions, for the tables.
pub fn name(choice: &str, c: &Comp) -> Option<String> {
    let n = species(choice, c)?;
    let detail = crate::formula::summary(choice, c);
    let first = detail.split(';').next().unwrap_or("");
    Some(if ["Fo ", "En ", "An ", "Prp "].iter().any(|p| first.starts_with(p)) || (first.starts_with("Mg# ") && choice != "Calcite") { format!("{n} ({first})") } else { n.to_string() })
}

/// Why an analysis named as `choice` does not look like one: a formula that does not close. Such spots are
/// quench growth, beam overlap or another phase. None when it fits or the choice has no test.
pub fn warning(choice: &str, c: &Comp) -> Option<String> {
    let m = misfit(choice, c).filter(|m| *m > 1.0)?;
    let sum = crate::formula::ideal(choice).and_then(|(o, t)| apfu(c, o).map(|(_, s)| format!(" ({s:.2} cations per {o:.0} O, ideal {t:.0})"))).unwrap_or_default();
    Some(format!("{} the {} formula{sum}: possible quench crystal, beam overlap or another phase", if m > 2.5 { "does not fit" } else { "only roughly fits" }, choice.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comp::from_pairs;

    /// Ideal end-members in wt.% oxides: each is its own choice and carries its own name.
    #[test]
    fn end_members_are_recognised_and_named() {
        for (pairs, choice, species_) in [
            (&[("SiO2", 42.71), ("MgO", 57.29)][..], "Olivine", "forsterite"),
            (&[("SiO2", 29.49), ("FeO", 70.51)], "Olivine", "fayalite"),
            (&[("SiO2", 59.85), ("MgO", 40.15)], "Orthopyroxene", "enstatite"),
            (&[("SiO2", 55.49), ("MgO", 18.61), ("CaO", 25.90)], "Clinopyroxene", "diopside"),
            (&[("SiO2", 48.44), ("FeO", 28.96), ("CaO", 22.60)], "Clinopyroxene", "hedenbergite"),
            (&[("SiO2", 59.45), ("Al2O3", 25.22), ("Na2O", 15.33)], "Clinopyroxene", "jadeite"),
            (&[("SiO2", 52.02), ("FeO", 31.10), ("Na2O", 13.42)], "Clinopyroxene", "aegirine"),
            (&[("SiO2", 44.71), ("Al2O3", 25.29), ("MgO", 30.00)], "Garnet", "pyrope"),
            (&[("SiO2", 36.21), ("Al2O3", 20.49), ("FeO", 43.30)], "Garnet", "almandine"),
            (&[("SiO2", 40.02), ("Al2O3", 22.63), ("CaO", 37.35)], "Garnet", "grossular"),
            (&[("SiO2", 35.47), ("FeO", 28.28), ("CaO", 33.11)], "Garnet", "andradite"),
            (&[("SiO2", 43.19), ("Al2O3", 36.65), ("CaO", 20.16)], "Plagioclase", "anorthite"),
            (&[("SiO2", 68.74), ("Al2O3", 19.44), ("Na2O", 11.82)], "Plagioclase", "albite"),
            (&[("SiO2", 64.76), ("Al2O3", 18.32), ("K2O", 16.92)], "Alkali feldspar", "K-feldspar"),
            (&[("Al2O3", 71.67), ("MgO", 28.33)], "Mg-Al spinel", "spinel"),
            (&[("Cr2O3", 67.90), ("FeO", 32.10)], "Chromite/Cr-spinel", "chromite"),
            (&[("FeO", 93.09)], "Magnetite series", "magnetite"),
            (&[("TiO2", 35.73), ("FeO", 64.27)], "Magnetite series", "ulv\u{f6}spinel"),
            (&[("SiO2", 42.30), ("Al2O3", 35.89), ("Na2O", 21.81)], "Nepheline", "nepheline"),
            (&[("SiO2", 41.71), ("Al2O3", 12.18), ("MgO", 28.90), ("K2O", 11.25)], "Biotite group", "phlogopite"),
            (&[("SiO2", 45.25), ("Al2O3", 38.40), ("K2O", 11.82)], "White mica", "muscovite"),
            (&[("SiO2", 59.17), ("MgO", 24.81), ("CaO", 13.81)], "Amphibole", "tremolite"),
            (&[("CaO", 56.03)], "Calcite", "calcite"),
            (&[("CaO", 30.41), ("MgO", 21.86)], "Dolomite group", "dolomite"),
            (&[("Al2O3", 100.0)], "Corundum", "corundum"),
            (&[("MgO", 100.0)], "Ferropericlase", "periclase"),
            (&[("CaO", 41.25), ("TiO2", 58.75)], "Ca-perovskite", "perovskite"),
        ] {
            let c = from_pairs(pairs.iter().copied());
            let f = fits(&c);
            assert_eq!(f.first().map(|f| f.0), Some(choice), "{species_}: {f:?} {:?}", misfit(choice, &c));
            assert_eq!(species(choice, &c), Some(species_));
            assert!(warning(choice, &c).is_none());
            // The ratios decide, not the total (water-bearing minerals and carbonates are also told by theirs).
            if !matches!(choice, "Amphibole" | "Biotite group" | "White mica" | "Calcite" | "Dolomite group") {
                assert_eq!(fits(&c.map(|v| 0.96 * v)).first().map(|f| f.0), Some(choice), "{species_} at a low total");
            }
        }
        for (pairs, choice) in [
            (&[("TiO2", 52.65), ("FeO", 47.35)][..], "Ilmenite"), (&[("TiO2", 100.0)], "Rutile"), (&[("SiO2", 100.0)], "Quartz"), (&[("SiO2", 55.06), ("Al2O3", 23.36), ("K2O", 21.58)], "Leucite"),
            (&[("SiO2", 37.08), ("Al2O3", 62.92)], "Al2SiO5 polymorph"), (&[("CaO", 28.60), ("TiO2", 40.74), ("SiO2", 30.65)], "Titanite"), (&[("CaO", 55.6), ("P2O5", 42.2)], "Apatite"),
            (&[("SiO2", 51.36), ("Al2O3", 34.86), ("MgO", 13.78)], "Cordierite"), (&[("CaO", 41.14), ("MgO", 14.78), ("SiO2", 44.08)], "Melilite"),
        ] {
            assert_eq!(fits(&from_pairs(pairs.iter().copied())).first().map(|f| f.0), Some(choice));
        }
    }

    #[test]
    fn glass_and_mixed_spots_fit_nothing() {
        // A generic mid-ocean-ridge glass and a rhyolite (rounded, made up).
        for g in [
            &[("SiO2", 50.5), ("TiO2", 1.5), ("Al2O3", 15.2), ("FeO", 10.0), ("MnO", 0.2), ("MgO", 7.8), ("CaO", 11.5), ("Na2O", 2.7), ("K2O", 0.15), ("P2O5", 0.15)][..],
            &[("SiO2", 75.0), ("TiO2", 0.2), ("Al2O3", 13.0), ("FeO", 1.5), ("MgO", 0.2), ("CaO", 1.0), ("Na2O", 3.5), ("K2O", 4.8)],
        ] {
            assert_eq!(fits(&from_pairs(g.iter().copied())), vec![], "{g:?}");
        }
        // Olivine with a tenth of a basaltic melt under the beam is called out, the olivine itself is not.
        let ol = from_pairs([("SiO2", 40.8), ("FeO", 9.6), ("MgO", 49.4), ("CaO", 0.2)]);
        let melt = from_pairs([("SiO2", 50.0), ("Al2O3", 15.0), ("FeO", 10.0), ("MgO", 9.0), ("CaO", 12.0), ("Na2O", 3.0)]);
        assert_eq!(warning("Olivine", &ol), None);
        let mix: Comp = std::array::from_fn(|i| 0.85 * ol[i] + 0.15 * melt[i]);
        assert!(warning("Olivine", &mix).unwrap().contains("beam overlap"));
        assert_eq!(name("Olivine", &ol).as_deref(), Some("forsterite (Fo 90.2)"));
    }
}
