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
pub const CHOICES: [(&str, Class); 30] = [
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
    ("Amphibole", Class::Hydrous),
    ("Biotite group", Class::Hydrous),
    ("White mica", Class::Hydrous),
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
    }
}
