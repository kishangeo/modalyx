//! Phase suggestions from the RockMin ID mineral reference (https://rockminid.github.io):
//! per-mineral percentile bands (p10-p90) of about 1.1 million accepted analyses.
//! A suggestion is evidence to review; the user keeps authority over identification.
//!
//! When the reference is used, cite RockMin ID, which documents the sources of its data:
//! Tiwari and Ghosh (2026), SoftwareX 36, 103264, https://doi.org/10.1016/j.softx.2026.103264.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::comp::{self, Comp, NDRY};
use crate::formula;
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

/// Rank the mineral choices for one analysis. The first entry may be
/// "Silicate glass/melt" when no mineral fits both chemistry and formula.
/// The phase an operator wrote in a point's comment ("ol", "cpx core", "glass", "ol rim?"), when it is one of
/// the choices of `qc::CHOICES`. The first word that names one counts. The operator saw the texture; the
/// chemistry cannot always separate glass from amphibole or mica.
pub fn from_comment(comment: &str) -> Option<&'static str> {
    comment.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).find_map(|w| {
        Some(match w {
            "gl" | "glass" | "melt" | "liq" | "liquid" => "Silicate glass/melt",
            "ol" | "olivine" => "Olivine",
            "opx" | "orthopyroxene" | "enstatite" => "Orthopyroxene",
            "cpx" | "clinopyroxene" | "aug" | "augite" | "diopside" => "Clinopyroxene",
            "grt" | "gt" | "garnet" => "Garnet",
            "pl" | "plag" | "plagioclase" => "Plagioclase",
            "kfs" | "afs" | "sanidine" => "Alkali feldspar",
            "sp" | "spl" | "spinel" => "Mg-Al spinel",
            "chr" | "chromite" => "Chromite/Cr-spinel",
            "mt" | "mag" | "magnetite" => "Magnetite series",
            "ilm" | "ilmenite" => "Ilmenite",
            "rt" | "rutile" => "Rutile",
            "qz" | "qtz" | "quartz" => "Quartz",
            "amp" | "amph" | "hbl" | "amphibole" | "hornblende" => "Amphibole",
            "bt" | "bio" | "biotite" | "phl" | "phlogopite" => "Biotite group",
            "ap" | "apatite" => "Apatite",
            "cal" | "calcite" => "Calcite",
            "std" | "standard" => crate::qc::STANDARD,
            _ => return None,
        })
    })
}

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
        if best.get(choice).map_or(true, |b| s.distance < b.distance) {
            best.insert(choice, s);
        }
    }
    let mut out: Vec<Suggestion> = best.into_values().collect();
    // A formula that misses the ideal cation sum by more than 2 % counts against the match.
    let rank = |s: &Suggestion| {
        s.distance + s.stoich.map_or(0.0, |e| (e.abs() / 0.02).powi(2)) + if s.total_ok { 0.0 } else { 10.0 }
    };
    out.sort_by(|a, b| rank(a).total_cmp(&rank(b)));
    out.truncate(3);
    let good = out.first().map_or(false, |s| rank(s) < 2.5);
    // Amphibole and mica have no fixed anhydrous cation sum to test, and their chemistry
    // overlaps mafic glass: glass is then offered as the alternative, not ruled out.
    let untested = out.first().map_or(false, |s| s.stoich.is_none());
    if (!good || untested) && c[0] > 30.0 {
        let mut reason = if good {
            format!(
                "{} has no fixed formula to test, so chemistry alone cannot separate it from glass: check the texture",
                out[0].choice
            )
        } else {
            "No mineral in the RockMin ID reference fits both the chemistry and its formula".to_string()
        };
        if total < 97.0 {
            reason += &format!(
                "; the total is {total:.1} wt.%, which may reflect volatiles, but a low total alone does not establish that"
            );
        }
        out.insert(
            good as usize,
            Suggestion {
                choice: "Silicate glass/melt",
                group: String::new(),
                n: 0,
                distance: f64::NAN,
                stoich: None,
                total_ok: true,
                reason,
            },
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comp::from_pairs;

    #[test]
    fn phase_named_in_the_comment() {
        for (c, want) in [("ol", Some("Olivine")), ("ol crack", Some("Olivine")), ("cpx core", Some("Clinopyroxene")), ("Glass", Some("Silicate glass/melt")), ("rim 2", None), ("", None), ("core/ol?", Some("Olivine"))] {
            assert_eq!(from_comment(c), want, "{c}");
        }
        // Every name is one of the choices.
        for c in ["gl", "ol", "opx", "cpx", "grt", "pl", "kfs", "sp", "chr", "mt", "ilm", "rt", "qz", "amp", "bt", "ap", "cal", "std"] {
            let n = from_comment(c).unwrap();
            assert!(crate::qc::CHOICES.iter().any(|(k, _)| *k == n), "{n}");
        }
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
        // A basaltic glass overlaps amphibole chemically: glass must be among the options.
        let glass = suggest(&from_pairs([("SiO2", 46.0), ("TiO2", 1.5), ("Al2O3", 15.0), ("FeO", 9.0),
            ("MgO", 9.0), ("CaO", 11.0), ("Na2O", 3.0), ("K2O", 1.0)]));
        assert!(glass[..2].iter().any(|s| s.choice == "Silicate glass/melt"));
    }
}
