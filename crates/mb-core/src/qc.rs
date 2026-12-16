//! Phase choices and the laboratory oxide-total rule.
//! Mineral identity, analytical flag and inclusion decision are separate fields.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Class {
    /// Nominally anhydrous mineral: as-reported total must be 98.5-101.5 wt.% inclusive.
    Nam,
    /// Hydrous or halogen-bearing mineral: no total threshold.
    Hydrous,
    /// Carbonate mineral or carbonate melt: no total threshold.
    Carbonate,
    /// Silicate glass/melt, volatile-rich melt, quench, fluid, metal, sulfide: no default threshold.
    NoRule,
    /// The user has to establish the class first.
    Unknown,
}

/// The 20 mineral choices followed by the non-mineral choices.
/// Fe-Mg exchange coefficient with the melt at equilibrium, K_D = (Fe/Mg)mineral / (Fe/Mg)melt:
/// (centre, half-width, source). Defined for Fe2+; with total Fe the measured value is a minimum.
pub fn kd_fe_mg(choice: &str) -> Option<(f64, f64, &'static str)> {
    match choice {
        "Olivine" => Some((0.30, 0.03, "Roeder & Emslie 1970; Putirka 2008")),
        "Orthopyroxene" => Some((0.29, 0.06, "Putirka 2008")),
        "Clinopyroxene" => Some((0.28, 0.08, "Putirka 2008")),
        // 0.45 +/- 0.06 at 3-7 GPa (Walter 1998) and 0.51 +/- 0.02 at 2.2-2.8 GPa (Grove et al. 2013): one window over both.
        "Garnet" => Some((0.47, 0.08, "Walter 1998; Grove et al. 2013")),
        _ => None,
    }
}

/// Plagioclase-melt Ca-Na exchange, K_D = (Ca/Na)plagioclase / (Ca/Na)melt, molar.
/// It rises with dissolved water (Sisson & Grove 1993), so it is reported with that guide, not a pass/fail range.
pub fn kd_ca_na(plag: &crate::comp::Comp, melt: &crate::comp::Comp) -> Option<f64> {
    // Molar Ca/Na from wt.% CaO (56.077) and Na2O (61.979, two Na).
    let r = |c: &crate::comp::Comp| (c[8] > 0.0 && c[7] > 0.0).then(|| (c[7] / 56.077) / (2.0 * c[8] / 61.979));
    Some(r(plag)? / r(melt)?)
}

pub const KD_CA_NA_GUIDE: &str = "mostly below 2 in dry melts (rising with pressure, all below 2.5 up to 20 kbar), about 1.7 at 2 wt.%, 3.4 at 4 wt.% and 5.5 at 6 wt.% H2O in the melt (Sisson & Grove 1993)";

/// Where a measured k sits against the published range of its mineral:
/// ("within" | "below" | "above", centre, half-width, source).
pub fn kd_check(choice: &str, k: f64) -> Option<(&'static str, f64, f64, &'static str)> {
    let (mid, half, source) = kd_fe_mg(choice)?;
    let word = if (k - mid).abs() <= half { "within" } else if k < mid { "below" } else { "above" };
    Some((word, mid, half, source))
}

/// A secondary standard measured with the session: kept out of every phase mean.
pub const STANDARD: &str = "Standard";

pub const CHOICES: [(&str, Class); 40] = [
    ("Olivine", Class::Nam),
    ("Orthopyroxene", Class::Nam),
    ("Clinopyroxene", Class::Nam),
    ("Garnet", Class::Nam),
    ("Plagioclase", Class::Nam),
    ("Alkali feldspar", Class::Nam),
    ("Mg-Al spinel", Class::Nam),
    ("Chromite/Cr-spinel", Class::Nam),
    ("Magnetite series", Class::Nam),
    ("Hematite", Class::Nam),
    ("Ilmenite", Class::Nam),
    ("Rutile", Class::Nam),
    ("Quartz", Class::Nam),
    ("Nepheline", Class::Nam),
    ("Leucite", Class::Nam),
    ("Melilite", Class::Nam),
    ("Al2SiO5 polymorph", Class::Nam),
    ("Corundum", Class::Nam),
    ("Ca-perovskite", Class::Nam),
    ("Titanite", Class::Nam),
    ("Ferropericlase", Class::Nam),
    ("Cordierite", Class::Nam),
    ("Amphibole", Class::Hydrous),
    ("Biotite group", Class::Hydrous),
    ("White mica", Class::Hydrous),
    ("Epidote group", Class::Hydrous),
    ("Apatite", Class::Hydrous),
    ("Calcite", Class::Carbonate),
    ("Dolomite group", Class::Carbonate),
    ("Silicate glass/melt", Class::NoRule),
    ("Volatile-rich silicate melt", Class::NoRule),
    ("Carbonate melt", Class::Carbonate),
    ("Mixed quench aggregate", Class::NoRule),
    ("Metal/alloy", Class::NoRule),
    ("Sulfide", Class::NoRule),
    ("Fluid", Class::NoRule),
    ("Mixed spot", Class::NoRule),
    (STANDARD, Class::NoRule),
    ("Custom phase", Class::NoRule),
    ("Unidentified", Class::Unknown),
];

pub fn class_of(choice: &str) -> Class {
    CHOICES.iter().find(|(n, _)| *n == choice).map_or(Class::Unknown, |(_, c)| *c)
}

pub fn is_melt(choice: &str) -> bool {
    choice.contains("melt")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TotalFlag {
    InRange,
    OutsideLabRange,
    NoThreshold,
    ClassNeeded,
}

impl TotalFlag {
    pub fn label(self) -> &'static str {
        match self {
            TotalFlag::InRange => "total in lab range",
            TotalFlag::OutsideLabRange => "total outside lab range",
            TotalFlag::NoThreshold => "no total rule for this class",
            TotalFlag::ClassNeeded => "assign a phase first",
        }
    }
}

/// Lab rule on the unnormalised, as-reported total. A low total alone neither
/// identifies a hydrous phase nor quantifies H2O or CO2.
pub fn total_flag(choice: &str, reported_total: f64) -> TotalFlag {
    match class_of(choice) {
        Class::Nam if (98.5..=101.5).contains(&reported_total) => TotalFlag::InRange,
        Class::Nam => TotalFlag::OutsideLabRange,
        Class::Unknown => TotalFlag::ClassNeeded,
        _ => TotalFlag::NoThreshold,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundaries_are_inclusive_and_volatile_phases_never_fail() {
        assert_eq!(total_flag("Garnet", 98.5), TotalFlag::InRange);
        assert_eq!(total_flag("Garnet", 101.5), TotalFlag::InRange);
        assert_eq!(total_flag("Garnet", 101.501), TotalFlag::OutsideLabRange);
        assert_eq!(total_flag("Garnet", 98.499), TotalFlag::OutsideLabRange);
        for c in ["Amphibole", "Calcite", "Volatile-rich silicate melt", "Carbonate melt"] {
            assert_eq!(total_flag(c, 62.0), TotalFlag::NoThreshold);
        }
        assert_eq!(total_flag("Unidentified", 100.0), TotalFlag::ClassNeeded);
        assert_eq!(kd_check("Garnet", 0.51).unwrap().0, "within");
        assert_eq!(kd_check("Garnet", 0.30).unwrap().0, "below");
        // An50 plagioclase (CaO 10.2, Na2O 5.7) against a melt with molar Ca/Na = 1.5 times less sodic ratio.
        let pl = crate::comp::from_pairs([("CaO", 10.0), ("Na2O", 5.0)]);
        let melt = crate::comp::from_pairs([("CaO", 10.0), ("Na2O", 10.0)]);
        assert!((kd_ca_na(&pl, &melt).unwrap() - 2.0).abs() < 1e-12);
        assert_eq!(kd_ca_na(&pl, &crate::comp::from_pairs([("CaO", 10.0)])), None);
    }
}

/// Analyses that stand apart from the others of the same phase.
///
/// For each oxide whose median is at least 0.5 wt.%, the modified z-score
/// 0.6745 (x - median) / MAD is computed (Iglewicz and Hoaglin, 1993); an analysis is
/// flagged when its largest |z| exceeds 3.5. Returns, per analysis, the oxide index and
/// z of that largest departure. Fewer than five analyses are never flagged: the median
/// and MAD mean little then. A flag is a prompt to look at the point, not a rejection.
pub fn outliers(comps: &[crate::comp::Comp]) -> Vec<Option<(usize, f64)>> {
    let mut out = vec![None; comps.len()];
    if comps.len() < 5 {
        return out;
    }
    let median = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        let n = v.len();
        if n % 2 == 1 { v[n / 2] } else { 0.5 * (v[n / 2 - 1] + v[n / 2]) }
    };
    for i in 0..crate::comp::N {
        let med = median(comps.iter().map(|c| c[i]).collect());
        if med < 0.5 {
            continue;
        }
        // The floor keeps a tightly clustered oxide from flagging differences below microprobe precision (1 % relative).
        let mad = median(comps.iter().map(|c| (c[i] - med).abs()).collect()).max(0.01 * med * 0.6745);
        for (k, c) in comps.iter().enumerate() {
            let z = 0.6745 * (c[i] - med) / mad;
            if z.abs() > 3.5 && out[k].is_none_or(|(_, old): (usize, f64)| z.abs() > old.abs()) {
                out[k] = Some((i, z));
            }
        }
    }
    out
}

#[cfg(test)]
mod outlier_tests {
    use super::outliers;
    use crate::comp::{from_pairs, FE};

    #[test]
    fn flags_the_odd_analysis_only() {
        let ol = |fe: f64| from_pairs([("SiO2", 40.0), ("MgO", 60.0 - fe - 0.3), ("FeO", fe), ("MnO", 0.3)]);
        let mut set: Vec<_> = [14.0, 14.1, 13.9, 14.05, 13.95, 14.02].into_iter().map(ol).collect();
        assert!(outliers(&set).iter().all(|o| o.is_none()));
        set.push(ol(11.0)); // a beam that caught glass
        let flags = outliers(&set);
        assert_eq!(flags.iter().filter(|o| o.is_some()).count(), 1);
        let (oxide, z) = flags[6].unwrap();
        assert!(oxide == FE && z < -3.5, "{oxide} {z}");
        assert!(outliers(&set[3..]).iter().all(|o| o.is_none()), "fewer than five are never flagged");
    }
}
