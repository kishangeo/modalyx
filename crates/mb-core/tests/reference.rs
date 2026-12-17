//! Reference checks: the hand-calculated synthetic case, a laboratory
//! workbook (private fixture, skipped when absent) and layered-charge behaviour.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use mb_core::balance::{fit, Fit, Mode, Phase, Spec};
use mb_core::charge::{joint, Charge, Geometry};
use mb_core::comp::{self, from_pairs, Comp, FE, N};
use mb_core::restore::restore;

fn phase(name: &str, comp: Comp) -> Phase {
    Phase { name: name.into(), comp, active: true, restore: true, k_override: None }
}

fn close(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * b.abs().max(1.0), "{a} vs {b}");
}

/// Development prompt, validation E: bulk (50.4, 32.4, 17.2), A (60, 30, 10), B (40, 40, 20).
fn hand_case() -> (Comp, Vec<Phase>, Spec) {
    let c = |si, mg, fe| from_pairs([("SiO2", si), ("MgO", mg), ("FeOT", fe)]);
    let mut spec = Spec::default();
    spec.full = [false; N];
    spec.full[0] = true;
    spec.full[comp::MG] = true;
    (c(50.4, 32.4, 17.2), vec![phase("A", c(60.0, 30.0, 10.0)), phase("B", c(40.0, 40.0, 20.0))], spec)
}

#[test]
fn hand_checked_fe_deficit() {
    let (bulk, phases, spec) = hand_case();
    let f = fit(&bulk, &phases, &spec, Mode::Wet).unwrap();
    close(f.y[0], 0.60, 1e-12);
    close(f.y[1], 0.36, 1e-12);
    close(f.modes[0], 0.625, 1e-12);
    close(f.modes[1], 0.375, 1e-12);
    close(f.calc[FE], 13.2, 1e-12);
    close(f.fe_d, 4.0, 1e-12);
    close(f.fe_pct.unwrap(), 23.2558139535, 1e-9);
    close(f.fe_elem, 4.0 * 55.845 / 71.844, 1e-12);
    assert_eq!(f.doubt(), None);
}

/// Experiment C321 of Krawczynski and Grove (2012), from the analyses published with LIME (Prissel et al., 2023,
/// doi:10.1029/2023GC011234, Table 1: glass 91 +/- 1, orthopyroxene 5 +/- 2, olivine 4 +/- 1 wt.%).
#[test]
fn published_experiment_agrees_with_lime() {
    let c = |v: [f64; 9]| from_pairs(["SiO2", "TiO2", "Al2O3", "Cr2O3", "FeOT", "MnO", "MgO", "CaO", "Na2O"].into_iter().zip(v));
    let bulk = c([35.8, 13.5, 7.11, 0.74, 22.0, 0.24, 12.5, 7.74, 0.31]);
    let phases = [
        phase("glass", c([35.1007, 14.4107, 7.4353, 0.7278, 22.7563, 0.2509, 10.7533, 8.3633, 0.3521])),
        phase("opx", c([52.3621, 1.5922, 4.1397, 0.8180, 13.8200, 0.1875, 26.0036, 1.9461, 0.0517])),
        phase("olivine", c([37.6883, 0.2285, 0.1174, 0.4041, 22.2633, 0.1772, 39.0450, 0.2645, 0.0])),
    ];
    let f = fit(&bulk, &phases, &Spec::default(), Mode::Wet).unwrap();
    for (m, (lime, sd)) in f.modes.iter().zip([(91.0, 1.0), (5.0, 2.0), (4.0, 1.0)]) {
        assert!((100.0 * m - lime).abs() <= 2.0 * sd, "{:?}", f.modes);
    }
    assert!((0.99..1.01).contains(&f.sum_y) && f.fe_pct.unwrap().abs() < 5.0);
}

#[test]
fn a_mistyped_starting_composition_is_not_called_solved() {
    let (mut bulk, phases, spec) = hand_case();
    bulk[FE] = 0.001;
    assert!(fit(&bulk, &phases, &spec, Mode::Wet).unwrap().doubt().is_some());
    let (mut bulk, phases, spec) = hand_case();
    bulk[0] += 30.0;
    assert!(fit(&bulk, &phases, &spec, Mode::Wet).unwrap().doubt().is_some());
}

#[test]
fn identical_phases_give_a_combined_amount_only() {
    let (bulk, mut phases, spec) = hand_case();
    let twin = phases[0].clone();
    phases.push(Phase { name: "A twin".into(), ..twin });
    let f = fit(&bulk, &phases, &spec, Mode::Wet).unwrap();
    assert_ne!(f.status, "Solved; inspect fit");
    assert!(f.gram_det.abs() < 1e-12);
    close(f.y[0] + f.y[2], 0.60, 1e-9);
    close(f.y[1], 0.36, 1e-9);
    assert!(f.notes.iter().any(|n| n.contains("A and A twin are indistinguishable")));
}

#[test]
fn closed_run_has_zero_deficit_and_negative_deficit_is_kept() {
    let (_, phases, spec) = hand_case();
    let mix = |fe: f64| from_pairs([("SiO2", 52.0), ("MgO", 34.0), ("FeOT", fe)]);
    // 0.6 A + 0.4 B = (52, 34, 14): closed.
    let f = fit(&mix(14.0), &phases, &spec, Mode::Wet).unwrap();
    assert!(f.fe_d.abs() < 1e-12 && (f.sum_y - 1.0).abs() < 1e-12);
    // Less Fe in the bulk than in the products: apparent gain stays negative.
    let f = fit(&mix(12.0), &phases, &spec, Mode::Wet).unwrap();
    close(f.fe_d, -2.0, 1e-12);
    // No initial Fe: the percentage is undefined, not zero.
    assert!(fit(&mix(0.0), &phases, &spec, Mode::Wet).unwrap().fe_pct.is_none());
}

#[test]
fn laboratory_workbook() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../private_fixtures/mass_balance_reference.json");
    let Ok(text) = std::fs::read_to_string(path) else {
        eprintln!("skipped: private fixture {path} not present");
        return;
    };
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let get = |k: &str| -> Comp {
        let a: Vec<f64> = v[k].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        a.try_into().unwrap()
    };
    let bulk = get("bulk");
    let phases = vec![phase("Melt", get("melt")), phase("Cpx", get("cpx")), phase("Opx", get("opx"))];
    let spec = Spec::default();
    // Excel Solver ran at 1e-9 precision; compare at 1e-6 relative.
    let t = 1e-6;
    // Expected values are unpublished results and live in the fixture, keyed by the expression checked.
    let e = |k: &str| v["expected"][k].as_f64().unwrap();

    // The workbook divides by every ticked oxide; Modalyx leaves out those that are zero everywhere.
    let wb = |f: &Fit| f.rmse * (f.n_fit as f64 / f.fitted.iter().filter(|&&x| x).count() as f64).sqrt();
    let d = fit(&bulk, &phases, &spec, Mode::Dry).unwrap();
    close(d.wss, e("d.wss"), t);
    close(wb(&d), e("d.rmse"), t);
    close(d.sum_y, e("d.sum_y"), t);
    close(d.fe_pct.unwrap(), e("d.fe_pct"), t);
    close(d.modes[0], e("d.modes[0]"), t);
    close(d.modes[1], e("d.modes[1]"), t);
    close(d.modes[2], e("d.modes[2]"), t);
    close(d.gram_det, e("d.gram_det"), t);
    assert_eq!((d.n_fit, d.fitted.iter().filter(|&&x| x).count()), (8, 11));

    let r = fit(&bulk, &phases, &spec, Mode::SelectedRaw).unwrap();
    close(r.fe_pct.unwrap(), e("r.fe_pct"), t);
    close(r.sum_y, e("r.sum_y"), t);
    close(wb(&r), e("r.rmse"), t);

    let n = fit(&bulk, &phases, &spec, Mode::SelectedNorm).unwrap();
    close(n.fe_pct.unwrap(), e("n.fe_pct"), t);
    close(n.sum_y, e("n.sum_y"), t);
    close(n.wss, e("n.wss"), t);
    close(wb(&n), e("n.rmse"), t);
    close(n.modes[0], e("n.modes[0]"), t);

    let x = restore(&d, &phases, Some(0)).unwrap();
    close(x.z, e("x.z"), t);
    close(x.z, x.z_direct, 1e-12);
    close(x.k[1], e("x.k[1]"), t);
    close(x.modes[0], e("x.modes[0]"), t);
    close(x.modes[1], e("x.modes[1]"), t);
    close(x.modes[2], e("x.modes[2]"), t);
    assert!(x.fe_closure.abs() < 1e-12);
    // Every held-fixed non-Fe inventory is conserved exactly.
    for i in (0..N).filter(|&i| i != FE) {
        let before: f64 = (0..3).map(|j| d.y[j] * d.comps[j][i]).sum();
        let after: f64 = (0..3).map(|j| x.y[j] * x.comps[j][i]).sum();
        close(after, before, 1e-12);
    }
}

#[test]
fn restoration_needs_a_melt() {
    let (bulk, phases, spec) = hand_case();
    let f = fit(&bulk, &phases, &spec, Mode::Wet).unwrap();
    assert!(restore(&f, &phases, None).is_err());
    let x = restore(&f, &phases, Some(0)).unwrap();
    assert!(x.fe_closure.abs() < 1e-12);
}

fn layered(geometry: Geometry, a: Comp, b: Comp, masses: [f64; 3]) -> Charge {
    let mut c = Charge::default();
    c.geometry = geometry;
    c.materials[0].comp = a;
    c.materials[1].comp = b;
    c.masses = masses;
    c
}

#[test]
fn layered_bulk_uses_weighed_masses_and_sandwich_order_is_irrelevant() {
    let a = from_pairs([("SiO2", 45.0), ("MgO", 35.0), ("FeOT", 10.0), ("H2O", 10.0)]);
    let b = from_pairs([("SiO2", 50.0), ("MgO", 10.0), ("FeOT", 10.0), ("CaO", 30.0)]);
    let (bulk, s) = layered(Geometry::Bilayer, a, b, [1.0, 1.0, 0.0]).bulk().unwrap();
    close(s[0], 0.5, 1e-12);
    close(bulk[comp::H2O], 5.0, 1e-12);
    // Dry bulk: A contributes 0.9 g dry per g loaded, B 1.0 g.
    let (da, db, dry) = (comp::dry(&a).unwrap(), comp::dry(&b).unwrap(), comp::dry(&bulk).unwrap());
    for i in 0..N {
        close(dry[i], (0.9 * da[i] + 1.0 * db[i]) / 1.9, 1e-12);
    }
    // Changing the wet mass ratio changes the dry bulk.
    let (bulk2, _) = layered(Geometry::Bilayer, a, b, [2.0, 1.0, 0.0]).bulk().unwrap();
    assert!((comp::dry(&bulk2).unwrap()[comp::MG] - dry[comp::MG]).abs() > 1.0);
    // A | B | A: swapping the outer masses leaves the whole-charge bulk unchanged.
    let (x, _) = layered(Geometry::SandwichABA, a, b, [1.0, 2.0, 3.0]).bulk().unwrap();
    let (y, _) = layered(Geometry::SandwichABA, a, b, [3.0, 2.0, 1.0]).bulk().unwrap();
    for i in 0..N {
        close(x[i], y[i], 1e-12);
    }
}

#[test]
fn unknown_loads_recovered_when_identifiable_and_reported_as_a_range_when_not() {
    let c = |v: [f64; 5]| {
        from_pairs([("SiO2", v[0]), ("Al2O3", v[1]), ("MgO", v[2]), ("CaO", v[3]), ("FeOT", v[4])])
    };
    let (p1, p2, p3) =
        (c([40.0, 0.0, 50.0, 0.0, 10.0]), c([52.0, 4.0, 18.0, 20.0, 6.0]), c([48.0, 16.0, 9.0, 12.0, 15.0]));
    let add = |w: &[(f64, Comp)]| {
        let mut o = [0.0; N];
        for (k, c) in w {
            for i in 0..N {
                o[i] += k * c[i];
            }
        }
        o
    };
    let spec = Spec::default();

    // Two product phases: only the 30:70 mix of A and B lies in their plane.
    let target = add(&[(0.6, p1), (0.4, p2)]);
    let d = c([3.0, 2.0, -4.0, -1.0, 0.0]);
    let a = add(&[(1.0, target), (1.0, d)]);
    let b = add(&[(1.0, target), (-0.3 / 0.7, d)]);
    let mut ch = layered(Geometry::Bilayer, a, b, [1.0; 3]);
    ch.loads_known = false;
    let phases = vec![phase("P1", p1), phase("P2", p2)];
    let j = joint(&ch, &phases, &spec, 0.05).unwrap();
    close(j.s[0], 0.3, 1e-9);
    assert!(j.range[0].1 - j.range[0].0 < 0.05, "{:?}", j.range);
    let f = fit(&j.bulk, &phases, &spec, Mode::Dry).unwrap();
    close(f.y[0], 0.6, 1e-9);
    close(f.y[1], 0.4, 1e-9);

    // Three phases that can build both starting materials: any ratio fits.
    let a = add(&[(0.8, p1), (0.2, p2)]);
    let b = add(&[(0.2, p1), (0.3, p2), (0.5, p3)]);
    let mut ch = layered(Geometry::Bilayer, a, b, [1.0; 3]);
    ch.loads_known = false;
    let phases = vec![phase("P1", p1), phase("P2", p2), phase("P3", p3)];
    let j = joint(&ch, &phases, &spec, 0.05).unwrap();
    assert!(j.range[0].0 < 0.01 && j.range[0].1 > 0.99, "{:?}", j.range);
    assert!(j.notes.iter().any(|n| n.contains("poorly constrained")));
}

/// Every block of the lab's Hollocher 'CIPW workings' sheet (private fixture, skipped when absent).
#[test]
fn cipw_matches_the_hollocher_workbook() {
    use mb_core::cipw::{norm, Input, MINERALS};
    let Ok(text) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../private_fixtures/cipw_reference.json")) else {
        eprintln!("private fixture absent: skipped");
        return;
    };
    let blocks: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    assert!(blocks.len() >= 15);
    for b in &blocks {
        let arr = |k: &str| -> Vec<f64> { b[k].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect() };
        let x = Input {
            pct: arr("pct").try_into().unwrap(),
            ppm: arr("ppm").try_into().unwrap(),
            fe3: b["fe3"].as_f64().unwrap(),
            normalise: b["normalise"].as_bool().unwrap(),
        };
        let n = norm(&x);
        for (k, want) in arr("wt").iter().enumerate() {
            assert!((n.wt[k] - want).abs() < 0.0051, "{} {}: {} vs {}", b["sample"], MINERALS[k], n.wt[k], want);
        }
        for (k, want) in arr("vol").iter().enumerate() {
            assert!((n.vol[k] - want).abs() < 0.0051, "{} vol {}: {} vs {}", b["sample"], MINERALS[k], n.vol[k], want);
        }
        assert!((n.density - b["density"].as_f64().unwrap()).abs() < 1e-6, "{} density {}", b["sample"], n.density);
    }
}

/// Public check: the norm conserves mass and switches silica saturation correctly.
#[test]
fn cipw_saturation_and_closure() {
    use mb_core::cipw::{norm, Input, MINERALS};
    let wt = |n: &mb_core::cipw::Norm, m: &str| n.wt[MINERALS.iter().position(|x| *x == m).unwrap()];
    let c = |si: f64, na: f64| {
        from_pairs([("SiO2", si), ("TiO2", 1.5), ("Al2O3", 15.0), ("FeOT", 10.0), ("MgO", 8.0), ("CaO", 10.0), ("Na2O", na), ("K2O", 0.8), ("P2O5", 0.2)])
    };
    let q = norm(&Input::from_comp(&c(60.0, 2.5), 0.0));
    assert!(wt(&q, "Quartz") > 0.0 && wt(&q, "Olivine") == 0.0 && wt(&q, "Nepheline") == 0.0);
    let ne = norm(&Input::from_comp(&c(43.0, 5.0), 0.1));
    assert!(wt(&ne, "Nepheline") > 0.0 && wt(&ne, "Olivine") > 0.0 && wt(&ne, "Quartz") == 0.0 && wt(&ne, "Hypersthene") == 0.0);
    assert!(wt(&ne, "Magnetite") > 0.0);
    for n in [&q, &ne] {
        assert!((n.total - 100.0).abs() < 0.15, "{}", n.total);
    }
}
