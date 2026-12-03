//! The console program prints the report of the windowed program to a pipe or file.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

#[test]
fn cli_run_prints_the_report() {
    // Both programs are built side by side for this test; the console one starts the other.
    let _ = env!("CARGO_BIN_EXE_modalyx");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_modalyx-cli"))
        .args(["run", concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/demo_project.json")])
        .output()
        .expect("modalyx-cli starts");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(text.lines().count() > 50 && text.contains("Fe deficit"), "{text}");
}
