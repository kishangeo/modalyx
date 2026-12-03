//! Project files written by earlier versions still open and give their result.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use mb_core::balance::Mode;
use mb_core::project::{run, Project};

fn open(text: &str, version: &str) -> Project {
    let v: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(v["project"]["software"], format!("mb-core {version}"));
    serde_json::from_value(v["project"].clone()).unwrap_or_else(|e| panic!("{version} project parses: {e}"))
}

#[test]
fn project_of_0_1_0_opens() {
    let p = open(include_str!("examples/project_0_1_0.json"), "0.1.0");
    let out = run(&p, false);
    let dry = out.fits.iter().find(|(m, _)| *m == Mode::Dry).and_then(|(_, r)| r.as_ref().ok()).expect("dry fit");
    // The file's own note: Fe deficit 25 %.
    assert!((dry.fe_pct.unwrap() - 25.0).abs() < 0.5, "{:?}", dry.fe_pct);
}

/// The demo project as written by 0.3.0 gives, fit by fit, the result of the demo project of today.
#[test]
fn project_of_0_3_0_gives_todays_result() {
    let old = run(&open(include_str!("examples/project_0_3_0.json"), "0.3.0"), false);
    let now = run(&serde_json::from_value(serde_json::from_str::<serde_json::Value>(include_str!("../../../examples/demo_project.json")).unwrap()["project"].clone()).unwrap(), false);
    assert_eq!(old.fits.len(), now.fits.len());
    for ((m, a), (_, b)) in old.fits.iter().zip(&now.fits) {
        match (a, b) {
            (Ok(a), Ok(b)) => {
                assert_eq!(a.status, b.status, "{m:?}");
                assert!(a.y.iter().zip(&b.y).all(|(x, y)| (x - y).abs() < 1e-12), "{m:?}");
                assert_eq!(a.fe_pct.map(|v| (v * 1e9).round()), b.fe_pct.map(|v| (v * 1e9).round()), "{m:?}");
            }
            (Err(a), Err(b)) => assert_eq!(a, b),
            _ => panic!("{m:?}: one version solves, the other does not"),
        }
    }
    // The file's own note: Fe deficit 20 %.
    let wet = old.fits.iter().find(|(m, _)| *m == Mode::Wet).and_then(|(_, r)| r.as_ref().ok()).expect("wet fit");
    assert!((wet.fe_pct.unwrap() - 20.0).abs() < 1e-6, "{:?}", wet.fe_pct);
}
