//! Project files written by earlier versions still open and give their result.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use mb_core::balance::Mode;
use mb_core::project::{run, Project};

#[test]
fn project_of_0_1_0_opens() {
    let v: serde_json::Value = serde_json::from_str(include_str!("examples/project_0_1_0.json")).unwrap();
    assert_eq!(v["project"]["software"], "mb-core 0.1.0");
    let p: Project = serde_json::from_value(v["project"].clone()).expect("0.1.0 project parses");
    let out = run(&p, false);
    let dry = out.fits.iter().find(|(m, _)| *m == Mode::Dry).and_then(|(_, r)| r.as_ref().ok()).expect("dry fit");
    // The file's own note: Fe deficit 25 %.
    assert!((dry.fe_pct.unwrap() - 25.0).abs() < 0.5, "{:?}", dry.fe_pct);
}
