//! The console program prints the report of the windowed program to a pipe or file, and that
//! report stays the same from version to version and from system to system.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

fn report(args: &[&str]) -> String {
    // Both programs are built side by side for this test; the console one starts the other.
    let _ = env!("CARGO_BIN_EXE_modalyx");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_modalyx-cli"))
        .args(["run", concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/demo_project.json")])
        .args(args)
        .output()
        .expect("modalyx-cli starts");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn cli_run_prints_the_report() {
    let text = report(&[]);
    assert!(text.lines().count() > 50 && text.contains("Fe deficit"), "{text}");
}

#[test]
fn cli_import_reads_a_table() {
    let path = std::env::temp_dir().join(format!("modalyx-cli-table-{}.csv", std::process::id()));
    std::fs::write(&path, "Olivine,,,\nPoint,SiO2,MgO,FeO\n1,40,49,10\n").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_modalyx-cli")).arg("import").arg(&path).output().expect("modalyx-cli starts");
    std::fs::remove_file(&path).unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success() && text.lines().count() == 2 && text.contains(",1,99.000,Olivine,"), "{text}");
}

/// The report of the demo project, Monte Carlo included, against the one stored in
/// tests/examples/demo_report.csv. Numbers may differ in the last printed digit (the maths
/// library of each system rounds its last bit its own way); everything else must be equal.
/// After a deliberate change of the results: `MODALYX_BLESS=1 cargo test -p modalyx --test cli`.
#[test]
fn report_matches_the_stored_one() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/examples/demo_report.csv");
    // The version line changes with every release and is left out.
    let now: String = report(&["--mc"]).lines().filter(|l| !l.starts_with("Software,")).map(|l| format!("{l}\n")).collect();
    if std::env::var_os("MODALYX_BLESS").is_some() {
        std::fs::write(path, &now).unwrap();
    }
    let stored = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let (a, b): (Vec<&str>, Vec<&str>) = (stored.lines().collect(), now.lines().collect());
    assert_eq!(a.len(), b.len(), "number of lines");
    for (n, (x, y)) in a.iter().zip(&b).enumerate() {
        let same = x.split(',').count() == y.split(',').count()
            && x.split(',').zip(y.split(',')).all(|(p, q)| match (p.parse::<f64>(), q.parse::<f64>()) {
                (Ok(p), Ok(q)) => (p - q).abs() <= 2e-6 + 1e-9 * p.abs(),
                _ => p == q,
            });
        assert!(same, "line {}:\nstored {x}\nnow    {y}", n + 1);
    }
}
