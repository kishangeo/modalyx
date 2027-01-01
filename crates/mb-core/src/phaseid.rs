//! Phase suggestions from the RockMin ID mineral reference (https://rockminid.github.io):
//! per-mineral percentile bands (p10-p90) of about 1.1 million accepted analyses.
//! A suggestion is evidence to review; the user keeps authority over identification.
//!
//! When the reference is used, cite RockMin ID, which documents the sources of its data:
//! Tiwari and Ghosh (2026), SoftwareX 36, 103264, https://doi.org/10.1016/j.softx.2026.103264.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::comp::{self, Comp, NDRY};
use crate::{formula, mineral};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize)]
struct Stats {
    #[serde(default)]
    p10: f64,
    #[serde(default)]
    p50: f64,
    #[serde(default)]
    p90: f64,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    n: u64,
    oxides: HashMap<String, Stats>,
}

#[derive(Deserialize)]
struct Library {
    entries: Vec<Entry>,
}

fn library() -> &'static Library {
    static LIB: OnceLock<Library> = OnceLock::new();
    LIB.get_or_init(|| {
        serde_json::from_str(include_str!("../data/rockmin-id-minerals.json"))
            .expect("bundled RockMin ID library")
    })
}

/// RockMin ID mineral name -> one of the application's mineral choices.
fn choice_of(name: &str) -> Option<&'static str> {
    Some(match name {
        "OLIVINE" | "FORSTERITE" | "FAYALITE" => "Olivine",
        "ORTHOPYROXENE" | "ENSTATITE" => "Orthopyroxene",
        "CLINOPYROXENE" | "AUGITE" | "DIOPSIDE" | "PIGEONITE" | "OMPHACITE" | "CR-DIOPSIDE"
        | "AEGIRINE" | "TITAN-AUGITE" => "Clinopyroxene",
        "GARNET" | "ANDRADITE" => "Garnet",
        "PLAGIOCLASE" | "ALBITE" | "OLIGOCLASE" | "ANDESINE" | "LABRADORITE" | "BYTOWNITE"
        | "ANORTHITE" => "Plagioclase",
        "ALKALI FELDSPAR" | "SANIDINE" | "ANORTHOCLASE" | "ORTHOCLASE" | "MICROCLINE" => {
            "Alkali feldspar"
        }
        "SPINEL" => "Mg-Al spinel",
        "CHROMITE" | "CHROME-SPINEL" | "FE-CHROMITE" => "Chromite/Cr-spinel",
        "MAGNETITE" | "TITANO-MAGNETITE" | "ULVOSPINEL" => "Magnetite series",
        "ILMENITE" => "Ilmenite",
        "RUTILE" => "Rutile",
        "QUARTZ" => "Quartz",
        "NEPHELINE" => "Nepheline",
        "AMPHIBOLE" | "HORNBLENDE" | "PARGASITE" | "KAERSUTITE" | "MAGNESIO-HORNBLENDE"
        | "RICHTERITE" | "ACTINOLITE" | "MAGNESIO-HASTINGSITE" | "CUMMINGTONITE" | "TREMOLITE"
        | "EDENITE" | "HASTINGSITE" | "TSCHERMAKITE" | "ARFVEDSONITE" | "RIEBECKITE" => {
            "Amphibole"
        }
        "BIOTITE" | "PHLOGOPITE" | "ANNITE" | "MICA" => "Biotite group",
        "MUSCOVITE" | "PARAGONITE" | "SERICITE" => "White mica",
        "APATITE" => "Apatite",
        "CALCITE" => "Calcite",
        "DOLOMITE" | "ANKERITE" => "Dolomite group",
        _ => return None, // broad groups (PYROXENE, FELDSPAR) and minerals outside the 20 choices
    })
}

#[derive(Clone, Debug)]
pub struct Suggestion {
    pub choice: &'static str,
    /// Reference group that matched best within this choice, and its analysis count.
    pub group: String,
    pub n: u64,
    /// RMS distance from the reference median in units of the p10-p90 half-width. Below 1.5 is a close match.
    pub distance: f64,
    /// Relative cation-sum error against the ideal formula, when the choice has one.
    pub stoich: Option<f64>,
    /// False when the as-reported total is far from what this mineral gives by EPMA.
    pub total_ok: bool,
    pub reason: String,
}

/// Usual as-reported EPMA total of each mineral choice (unmeasured OH, F, CO2 lower it).
/// Used only to rank suggestions; the laboratory acceptance rule lives in `qc`.
fn total_window(choice: &str) -> (f64, f64) {
    match choice {
        "Amphibole" => (94.0, 101.0),
        "Biotite group" | "White mica" => (91.0, 100.0),
        "Apatite" => (93.0, 102.0),
        "Calcite" | "Dolomite group" => (44.0, 62.0),
        _ => (96.0, 104.0),
    }
}

/// The phase an operator wrote in a point's comment ("ol", "cpx core", "glass", "ol rim?"), when it is one of
/// the choices of `qc::CHOICES`. The first word that names one counts, with or without a number after it
/// ("ol1", "cpx2"). "sp" (also spot) and "cal" (also calibration) are left to the chemistry.
/// The operator saw the texture; the chemistry cannot always separate glass from amphibole or mica.
/// "Spinel" names the whole group: which one it is follows from the composition (see `spinel_of`).
pub fn from_comment(comment: &str) -> Option<&'static str> {
    comment.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).find_map(|w| {
        let w = w.trim_end_matches(|c: char| c.is_ascii_digit());
        // "Olivines", over a block of a table.
        let w = if w.len() > 6 { w.strip_suffix('s').unwrap_or(w) } else { w };
        Some(match w {
            "gl" | "glass" | "glasse" | "melt" | "melts" | "liq" | "liquid" => "Silicate glass/melt",
            "ol" | "olivine" | "forsterite" | "fayalite" => "Olivine",
            "opx" | "orthopyroxene" | "enstatite" | "bronzite" | "hypersthene" | "ferrosilite" => "Orthopyroxene",
            "cpx" | "clinopyroxene" | "aug" | "augite" | "diopside" | "hedenbergite" | "pigeonite" => "Clinopyroxene",
            "grt" | "gt" | "garnet" | "pyrope" | "almandine" | "majorite" => "Garnet",
            "pl" | "plag" | "plagioclase" | "anorthite" | "bytownite" | "labradorite" => "Plagioclase",
            "kfs" | "afs" | "sanidine" | "orthoclase" | "microcline" => "Alkali feldspar",
            "spl" | "spinel" | "crsp" | "crspl" => "Mg-Al spinel",
            "chr" | "chromite" => "Chromite/Cr-spinel",
            "mt" | "mag" | "magnetite" => "Magnetite series",
            "ilm" | "ilmenite" => "Ilmenite",
            "rt" | "rutile" => "Rutile",
            "qz" | "qtz" | "quartz" => "Quartz",
            "amp" | "amph" | "hbl" | "amphibole" | "hornblende" => "Amphibole",
            "bt" | "bio" | "biotite" | "phl" | "phlogopite" => "Biotite group",
            "ap" | "apatite" => "Apatite",
            "calcite" => "Calcite",
            "dolomite" => "Dolomite group",
            "musc" | "muscovite" => "White mica",
            "neph" | "nepheline" => "Nepheline",
            "lct" | "leucite" => "Leucite",
            "mll" | "melilite" => "Melilite",
            "crn" | "corundum" => "Corundum",
            "kyanite" | "sillimanite" | "andalusite" => "Al2SiO5 polymorph",
            "ttn" | "titanite" | "sphene" => "Titanite",
            "crd" | "cordierite" => "Cordierite",
            "fper" | "ferropericlase" | "periclase" => "Ferropericlase",
            "epidote" => "Epidote group",
            "hem" | "hematite" => "Hematite",
            "std" | "standard" => crate::qc::STANDARD,
            _ => return None,
        })
    })
}

/// The spinel choice an analysis fits best; None when it is no spinel.
pub fn spinel_of(c: &Comp) -> Option<&'static str> {
    mineral::fits(c).into_iter().map(|f| f.0).find(|n| ["Mg-Al spinel", "Chromite/Cr-spinel", "Magnetite series"].contains(n))
}

/// Rank the mineral choices for one analysis. The first entry may be
/// "Silicate glass/melt" when no mineral fits both chemistry and formula.
pub fn suggest(c: &Comp) -> Vec<Suggestion> {
    let total = comp::total(c);
    let mut best: HashMap<&'static str, Suggestion> = HashMap::new();
    for e in &library().entries {
        let Some(choice) = choice_of(&e.name) else { continue };
        let (mut sum, mut n, mut inside) = (0.0, 0usize, 0usize);
        let mut worst = (0.0f64, "");
        for i in 0..NDRY - 1 {
            let x = c[i];
            let z = match e.oxides.get(comp::NAMES[i]) {
                Some(s) => {
                    // Floor on the band so trace oxides with a near-zero spread do not dominate.
                    let half = (0.5 * (s.p90 - s.p10)).max(0.3 + 0.02 * s.p50);
                    if x >= s.p10 && x <= s.p90 {
                        inside += 1;
                    }
                    (x - s.p50) / half
                }
                None if x > 0.5 => x / 0.5, // an oxide this mineral does not carry
                None => continue,
            };
            sum += z * z;
            n += 1;
            if z.abs() > worst.0.abs() {
                worst = (z, comp::NAMES[i]);
            }
        }
        if n == 0 {
            continue;
        }
        let distance = (sum / n as f64).sqrt();
        let stoich = formula::stoich_error(choice, c);
        let reason = format!(
            "{} of {} oxides inside the p10-p90 band of {} RockMin ID {} analyses; largest departure {} ({:+.1} half-widths)",
            inside, n, e.n, e.name.to_lowercase(), worst.1, worst.0
        );
        let mut s = Suggestion { choice, group: e.name.clone(), n: e.n, distance, stoich, total_ok: true, reason };
        let (lo, hi) = total_window(choice);
        if total < lo || total > hi {
            s.total_ok = false;
            s.reason += &format!("; but the total {total:.1} wt.% is outside the {lo:.0}-{hi:.0} usual for this mineral");
        }
        if best.get(choice).is_none_or(|b| s.distance < b.distance) {
            best.insert(choice, s);
        }
    }
    // The first suggestion is the mineral whose formula and sites the analysis fills. The reference bands only
    // add evidence and alternatives: distance to a band alone calls a basaltic glass an amphibole.
    let rank = |s: &Suggestion| s.distance + s.stoich.map_or(0.0, |e| (e.abs() / 0.02).powi(2)) + if s.total_ok { 0.0 } else { 10.0 };
    let plain = |choice: &'static str, reason: String| Suggestion { choice, group: String::new(), n: 0, distance: f64::NAN, stoich: None, total_ok: true, reason };
    let mut out: Vec<Suggestion> = vec![];
    for (choice, _) in mineral::fits(c) {
        let mut s = best.remove(choice).unwrap_or_else(|| plain(choice, String::new()));
        let sum = formula::ideal(choice).and_then(|(o, t)| formula::apfu(c, o).map(|(_, n)| format!(" ({n:.2} cations per {o:.0} O, ideal {t:.0}, all Fe as Fe2+)"))).unwrap_or_default();
        s.reason = format!("Fits the formula and sites of {}{sum}{}{}", mineral::species(choice, c).unwrap_or(choice), if s.reason.is_empty() { "" } else { "; " }, s.reason);
        out.push(s);
    }
    let fitted = out.len();
    let mut rest: Vec<Suggestion> = best.into_values().filter(|s| rank(s) < 2.5 && mineral::misfit(s.choice, c).is_none_or(|m| m < 4.0)).collect();
    rest.sort_by(|a, b| rank(a).total_cmp(&rank(b)));
    out.extend(rest);
    // Amphibole and mica overlap melts in chemistry even when their sites add up: glass stays an option there.
    let hydrous = out.first().is_some_and(|s| matches!(s.choice, "Amphibole" | "Biotite group" | "White mica" | "Epidote group"));
    // So do aluminous low-Ca augites: a komatiitic or picritic melt can close the pyroxene formula by chance.
    let meltlike = out.first().is_some_and(|s| matches!(s.choice, "Clinopyroxene" | "Garnet")) && c[2] > 5.0 && c[2] < 19.0 && (5.0..15.0).contains(&c[7]);
    if c[0] > 10.0 && (fitted == 0 || hydrous || meltlike) {
        let mut reason = if fitted > 0 {
            format!("The chemistry of {} overlaps that of melts: check the texture", out[0].choice.to_lowercase())
        } else {
            "The analysis fills the formula of none of the tested minerals: glass, quench or a mixed spot".to_string()
        };
        if total < 97.0 {
            reason += &format!("; the total is {total:.1} wt.%, which may reflect volatiles, but a low total alone does not establish that");
        }
        out.insert(fitted.min(1), plain("Silicate glass/melt", reason));
    } else if fitted == 0 && total < 80.0 && c[7] > 4.0 && c[comp::MG] + c[comp::FE] + c[7] > 0.5 * total {
        out.insert(0, plain("Carbonate melt", format!("Ca, Mg and Fe oxides with a total of {total:.1} wt.% and little silica, in the proportions of no single carbonate")));
    } else if fitted == 0 && total >= 80.0 {
        out.insert(0, plain("Mixed spot", "The analysis fills the formula of none of the tested minerals and holds too little silica for a silicate melt".into()));
    }
    out.truncate(3);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comp::from_pairs;

    #[test]
    fn phase_named_in_the_comment() {
        for (c, want) in [("ol1", Some("Olivine")), ("cpx2 rim", Some("Clinopyroxene")), ("gl3", Some("Silicate glass/melt")), ("A482", None), ("ol", Some("Olivine")), ("ol crack", Some("Olivine")), ("cpx core", Some("Clinopyroxene")), ("Olivines", Some("Olivine")), ("Glasses", Some("Silicate glass/melt")), ("Glass", Some("Silicate glass/melt")), ("rim 2", None), ("", None), ("core/ol?", Some("Olivine"))] {
            assert_eq!(from_comment(c), want, "{c}");
        }
        // Every name is one of the choices.
        for c in ["gl", "ol", "opx", "cpx", "grt", "pl", "kfs", "spl", "chr", "mt", "ilm", "rt", "qz", "amp", "bt", "ap", "calcite", "std", "dolomite", "musc", "neph", "lct", "mll", "crn", "kyanite", "ttn", "crd", "fper", "epidote", "hem"] {
            let n = from_comment(c).unwrap();
            assert!(crate::qc::CHOICES.iter().any(|(k, _)| *k == n), "{n}");
        }
    }

    #[test]
    fn a_spinel_in_the_comment_is_the_one_of_the_chemistry() {
        let chr = from_pairs([("Al2O3", 12.0), ("Cr2O3", 52.0), ("FeO", 22.0), ("MgO", 11.0)]);
        let spl = from_pairs([("Al2O3", 66.0), ("Cr2O3", 2.0), ("FeO", 10.0), ("MgO", 21.0)]);
        assert_eq!((spinel_of(&chr), spinel_of(&spl)), (Some("Chromite/Cr-spinel"), Some("Mg-Al spinel")));
        assert_eq!(spinel_of(&from_pairs([("SiO2", 50.0), ("Al2O3", 15.0), ("MgO", 10.0), ("CaO", 12.0)])), None);
    }

    #[test]
    fn recognises_common_phases() {
        let top = |pairs: &[(&str, f64)]| suggest(&from_pairs(pairs.iter().copied()))[0].choice;
        // Generic compositions: aluminous diopside, pyrope-rich garnet, forsteritic olivine.
        assert_eq!(
            top(&[("Na2O", 0.8), ("SiO2", 54.0), ("MgO", 17.0), ("Al2O3", 4.0),
                  ("CaO", 21.0), ("FeO", 2.5), ("TiO2", 0.3), ("Cr2O3", 0.3), ("MnO", 0.1)]),
            "Clinopyroxene"
        );
        assert_eq!(
            top(&[("SiO2", 42.0), ("MgO", 20.0), ("Al2O3", 23.0),
                  ("CaO", 5.0), ("FeO", 9.0), ("TiO2", 0.4), ("Cr2O3", 0.3), ("MnO", 0.3)]),
            "Garnet"
        );
        assert_eq!(
            top(&[("SiO2", 40.5), ("MgO", 49.0), ("FeO", 9.8), ("MnO", 0.15), ("CaO", 0.2), ("NiO", 0.3)]),
            "Olivine"
        );
        // A subcalcic clinopyroxene (made-up numbers): the oxides of tremolite, a full total and a pyroxene formula.
        let px = [("SiO2", 55.9), ("Al2O3", 2.7), ("Cr2O3", 0.5), ("FeO", 2.4), ("MgO", 23.6), ("CaO", 15.1), ("Na2O", 0.5)];
        assert_eq!(top(&px), "Clinopyroxene");
        // The ratios decide, not the total: at 98 wt.% it is the same pyroxene.
        let low: Vec<(&str, f64)> = px.iter().map(|(k, v)| (*k, v * 0.975)).collect();
        assert_eq!(top(&low), "Clinopyroxene");
        // A calcic amphibole (made-up) and a Ti-bearing magnetite, which distance to a band alone called mica.
        assert_eq!(top(&[("SiO2", 42.5), ("TiO2", 1.8), ("Al2O3", 12.5), ("FeO", 12.0), ("MgO", 13.5), ("CaO", 11.3), ("Na2O", 2.4), ("K2O", 0.6)]), "Amphibole");
        assert_eq!(top(&[("TiO2", 8.0), ("Al2O3", 3.0), ("FeO", 79.0), ("MgO", 3.0)]), "Magnetite series");
        // A silica-poor melt with a low total (made-up) is offered as melt, not as a mineral that does not fit.
        assert_eq!(top(&[("SiO2", 16.0), ("TiO2", 1.0), ("Al2O3", 5.5), ("FeO", 7.0), ("MgO", 10.0), ("CaO", 21.0), ("Na2O", 0.5), ("K2O", 1.4)]), "Silicate glass/melt");
        // A basaltic glass overlaps amphibole chemically, but does not fill its sites.
        let glass = suggest(&from_pairs([("SiO2", 46.0), ("TiO2", 1.5), ("Al2O3", 15.0), ("FeO", 9.0),
            ("MgO", 9.0), ("CaO", 11.0), ("Na2O", 3.0), ("K2O", 1.0)]));
        assert_eq!(glass[0].choice, "Silicate glass/melt");
        // A komatiitic melt closes the pyroxene formula by chance: glass is the second option.
        let k = suggest(&from_pairs([("SiO2", 47.0), ("TiO2", 0.5), ("Al2O3", 8.0), ("FeO", 11.0), ("MgO", 23.0), ("CaO", 8.5), ("Na2O", 0.8), ("K2O", 0.1)]));
        assert!(k[..2].iter().any(|s| s.choice == "Silicate glass/melt"));
    }
}
