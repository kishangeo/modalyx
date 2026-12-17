//! Comparison with MassBalanceCal (github.com/eazzzon/MassBalanceCal), an independent Python program
//! that solves the same non-negative least squares on compositions normalised to 100.
//! Data: its tutorial input (Tutorial/input_comp.xlsx: nine runs at 1160-1320 C and QFM, one starting
//! composition) and its single-run result (benchmark/SingleRunBatchBulk/output.xlsx). MassBalanceCal
//! fits FeO and adds pure FeO and pure Na2O as phases for iron and sodium loss.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use mb_core::balance::{fit, Mode, Phase, Spec};
use mb_core::comp::{from_pairs, Comp};

const OX: [&str; 11] = ["SiO2", "Al2O3", "P2O5", "CaO", "FeO", "Na2O", "MgO", "TiO2", "K2O", "MnO", "Cr2O3"];

const BULK: [f64; 11] = [46.67, 10.14, 0.211, 11.55, 12.42, 1.96, 13.96, 2.42, 0.46, 0.2, 0.13];
// (run, [(phase, composition)], published proportions gl, ol, sp, py, pureFe, pureNa)
const RUNS: &[(&str, &[(&str, [f64; 11])], [f64; 6])] = &[
    ("02As1", &[("gl", [46.66, 10.16, 0.17, 11.64, 13.06, 1.95, 13.15, 2.43, 0.49, 0.19, 0.13]), ("ol", [39.35, 0.1, 0.12, 0.46, 12.2, 0.02, 47.25, 0.06, 0.0, 0.17, 0.1])], [0.981474, 0.020369, 0.0, 0.0, 0.0, 0.000462]),
    ("01As1", &[("gl", [46.96, 10.34, 0.2, 11.81, 13.21, 1.84, 12.16, 2.53, 0.44, 0.2, 0.13]), ("ol", [40.41, 0.06, 0.01, 0.42, 13.04, 0.01, 46.48, 0.03, 0.01, 0.17, 0.09])], [0.950733, 0.047547, 0.0, 0.0, 0.0, 0.002070]),
    ("04As1", &[("gl", [47.2, 10.8, 0.23, 12.13, 12.77, 1.87, 11.04, 2.65, 0.48, 0.18, 0.09]), ("ol", [39.83, 0.06, 0.03, 0.39, 11.19, 0.01, 49.01, 0.03, 0.01, 0.19, 0.08]), ("sp", [0.31, 10.72, 0.03, 0.22, 34.62, 0.02, 13.16, 2.08, 0.01, 0.29, 34.28])], [0.922193, 0.074606, 0.0, 0.0, 0.0, 0.002250]),
    ("03As1", &[("gl", [48.38, 11.36, 0.18, 12.63, 13.03, 1.42, 10.35, 2.54, 0.43, 0.18, 0.13]), ("ol", [39.78, 0.12, 0.04, 0.51, 11.86, 0.02, 48.6, 0.1, 0.01, 0.21, 0.08]), ("sp", [0.6, 10.56, 0.01, 0.24, 36.86, 0.03, 13.31, 2.17, 0.02, 0.27, 32.53])], [0.892114, 0.097574, 0.0, 0.0, 0.0, 0.006992]),
    ("05As1", &[("gl", [47.18, 11.63, 0.23, 12.84, 12.57, 2.04, 9.42, 2.6, 0.51, 0.2, 0.1]), ("ol", [39.35, 0.08, 0.05, 0.49, 14.54, 0.01, 44.74, 0.07, 0.01, 0.2, 0.11])], [0.877024, 0.124189, 0.0, 0.0, 0.0, 0.001573]),
    ("06As1", &[("gl", [48.12, 12.23, 0.25, 13.45, 12.1, 2.16, 7.91, 2.68, 0.55, 0.16, 0.05]), ("ol", [39.08, 0.07, 0.03, 0.56, 16.59, 0.01, 43.41, 0.07, 0.01, 0.23, 0.07]), ("sp", [0.55, 11.43, 0.01, 0.48, 24.05, 0.02, 16.17, 2.64, 0.01, 0.37, 40.65]), ("py", [50.320000, 1.98978, 0.01984, 21.598, 5.157999, 0.32578, 17.692, 0.637899, 0.008119, 0.13338, 0.82904])], [0.808211, 0.160886, 0.000471, 0.026836, 0.0, 0.001978]),
    ("15As1", &[("gl", [48.1, 13.02, 0.21, 12.73, 12.19, 2.47, 7.13, 3.07, 0.63, 0.17, 0.06]), ("ol", [38.81, 0.07, 0.02, 0.47, 18.69, 0.01, 41.31, 0.07, 0.0, 0.25, 0.04]), ("py", [50.255833, 3.476483, 0.015333, 20.848333, 7.026666, 0.211541, 15.785833, 1.038608, 0.017583, 0.129858, 0.584208])], [0.723188, 0.167361, 0.0, 0.105728, 0.0, 0.001456]),
    ("17As1", &[("gl", [48.24, 13.38, 0.23, 12.58, 11.72, 2.55, 6.93, 2.94, 0.64, 0.16, 0.02]), ("ol", [38.94, 0.07, 0.01, 0.5, 19.02, 0.01, 40.81, 0.1, 0.01, 0.27, 0.04]), ("py", [51.263125, 2.987068, 0.016481, 20.665625, 6.309375, 0.252618, 16.39125, 0.974399, 0.013775, 0.137137, 0.593568])], [0.711417, 0.173237, 0.0, 0.107548, 0.000475, 0.001057]),
    ("14As1", &[("gl", [47.95, 13.7, 0.25, 12.08, 11.89, 2.52, 6.62, 3.27, 0.67, 0.18, 0.06]), ("ol", [38.55, 0.14, 0.04, 0.55, 19.61, 0.03, 41.21, 0.12, 0.01, 0.27, 0.08]), ("py", [49.313, 4.3305, 0.024275, 20.0735, 7.580499, 0.379975, 15.862, 1.339165, 0.05945, 0.15024, 0.51288])], [0.669179, 0.166932, 0.0, 0.161217, 0.0, 0.001934]),
];

fn comp(v: &[f64; 11]) -> Comp {
    from_pairs(OX.iter().copied().zip(v.iter().copied()))
}

fn phase(name: &str, c: Comp) -> Phase {
    Phase { name: name.into(), comp: c, active: true, restore: true, k_override: None }
}

fn pure(i: usize) -> [f64; 11] {
    let mut v = [0.0; 11];
    v[i] = 100.0;
    v
}

/// Proportion of each named phase in a fit, 0 when the phase is absent.
fn share(f: &mb_core::balance::Fit, name: &str) -> f64 {
    f.names.iter().position(|n| n == name).map_or(0.0, |j| f.y[j])
}

const NAMES: [&str; 6] = ["gl", "ol", "sp", "py", "pureFe", "pureNa"];

#[test]
fn same_phases_and_fit_as_massbalancecal() {
    // Same phases, FeO fitted. Modalyx closes the yields to 1 when FeO is fitted; MassBalanceCal does not,
    // and its sums lie between 0.994 and 1.003. The largest difference is 0.0034 (17As1, glass).
    for (run, ph, publ) in RUNS {
        let mut phases: Vec<Phase> = ph.iter().map(|(n, c)| phase(n, comp(c))).collect();
        phases.push(phase("pureFe", comp(&pure(4))));
        phases.push(phase("pureNa", comp(&pure(5))));
        let f = fit(&comp(&BULK), &phases, &Spec::default(), Mode::ClosedFe).unwrap();
        for (k, n) in NAMES.iter().enumerate() {
            let d = share(&f, n) - publ[k];
            assert!(d.abs() < 0.005, "{run} {n}: Modalyx {:.4}, MassBalanceCal {:.4}", share(&f, n), publ[k]);
        }
    }
}

#[test]
fn fe_deficit_matches_pure_feo_phase() {
    // Modalyx leaves FeO out and reports the deficit instead of a pure FeO phase. Only 17As1 lost iron in
    // MassBalanceCal (0.0005, i.e. 0.05 g FeO per 100 g); its Modalyx deficit is 0.047 g. The other runs have a
    // small negative deficit where the pure FeO phase is zero. Proportions differ by at most 0.015 (15As1).
    for (run, ph, publ) in RUNS {
        let mut phases: Vec<Phase> = ph.iter().map(|(n, c)| phase(n, comp(c))).collect();
        phases.push(phase("pureNa", comp(&pure(5))));
        let f = fit(&comp(&BULK), &phases, &Spec::default(), Mode::Dry).unwrap();
        // A pure FeO phase cannot go below zero; the deficit can (phases holding a little more FeO than loaded).
        assert!((f.fe_d.max(0.0) - 100.0 * publ[4]).abs() < 0.05, "{run}: deficit {:.3}, pure FeO {:.4}", f.fe_d, publ[4]);
        for (k, n) in NAMES.iter().enumerate().take(4) {
            assert!((share(&f, n) - publ[k]).abs() < 0.02, "{run} {n}: Modalyx {:.4}, MassBalanceCal {:.4}", share(&f, n), publ[k]);
        }
    }
}
