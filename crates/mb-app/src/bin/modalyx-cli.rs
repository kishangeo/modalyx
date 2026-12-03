//! Console front of Modalyx for scripts and batch work.
//!
//! `modalyx.exe` is a windowed program, so PowerShell does not wait for it and `>` gets nothing.
//! This console program passes its arguments to the `modalyx` beside it, lends it its own
//! output, waits and returns its exit code.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

fn main() {
    let gui = std::env::current_exe().expect("own path").with_file_name(if cfg!(windows) { "modalyx.exe" } else { "modalyx" });
    match std::process::Command::new(&gui).args(std::env::args_os().skip(1)).status() {
        Ok(s) => std::process::exit(s.code().unwrap_or(1)),
        Err(e) => {
            eprintln!("cannot start {}: {e}", gui.display());
            std::process::exit(1);
        }
    }
}
