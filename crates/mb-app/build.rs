// Puts the logo into the Windows programs, so the file, its shortcuts and the taskbar show it.
// Needs windres (part of MinGW); set WINDRES to its full path when it is not on PATH.
// Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");
    let cfg = |k: &str| env::var(k).unwrap_or_default();
    if cfg("CARGO_CFG_TARGET_OS") != "windows" || cfg("CARGO_CFG_TARGET_ENV") != "gnu" {
        return;
    }
    let out = PathBuf::from(cfg("OUT_DIR"));
    let ico = env::current_dir().unwrap().join("assets/icon.ico");
    fs::write(out.join("icon.rc"), format!("1 ICON \"{}\"\n", ico.display().to_string().replace('\\', "/"))).unwrap();
    // Run inside the folder with short names: windres fails on paths with spaces.
    let windres = env::var("WINDRES").unwrap_or_else(|_| "windres".into());
    match Command::new(windres).current_dir(&out).args(["icon.rc", "-O", "coff", "-o", "icon.o"]).status() {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", out.join("icon.o").display()),
        _ => println!("cargo:warning=windres did not run: the programs get no icon (set WINDRES to its path)"),
    }
}
