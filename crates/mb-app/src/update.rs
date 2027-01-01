//! Check for updates: asks the website for its version number, only when the button is pressed.
//! On Windows a newer version is downloaded and its installer started from inside the program;
//! on macOS and Linux the download page opens, since those packages are installed by the system.
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>
use std::process::Command;
use std::sync::{Mutex, MutexGuard};

const SITE: &str = "https://modalyx-geo.vercel.app";
const CHECKING: &str = "...";
/// None: not asked yet. CHECKING while the answer is awaited, "" when it failed, else the version on the website.
static FOUND: Mutex<Option<String>> = Mutex::new(None);
/// The in-program update: None before it is asked for, then CHECKING while downloading, "" once the
/// installer runs, else the reason it failed.
#[cfg(windows)]
static GET: Mutex<Option<String>> = Mutex::new(None);

/// The lock even if a thread panicked while holding it: the value is a message, never half-written.
fn lock(m: &Mutex<Option<String>>) -> MutexGuard<'_, Option<String>> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn numbers(v: &str) -> Vec<u32> {
    v.trim().split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

fn newer(latest: &str, mine: &str) -> bool {
    numbers(latest) > numbers(mine)
}

fn curl(args: &[&str]) -> Option<std::process::Output> {
    // ponytail: curl is part of Windows 10 and later, macOS and most Linux systems; use an HTTP crate if that fails somewhere.
    run("curl", args)
}

fn run(program: &str, args: &[&str]) -> Option<std::process::Output> {
    let mut c = Command::new(program);
    c.args(args);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no console window
    c.output().ok()
}

/// The SHA-256 the website lists for `name` in download/SHA256SUMS (written by tools/build_site.py).
#[cfg(windows)]
fn listed_sha256(name: &str) -> Option<String> {
    let out = curl(&["-fsSL", "--max-time", "10", &format!("{SITE}/download/SHA256SUMS")])?;
    let text = String::from_utf8(out.stdout).ok()?;
    sum_for(&text, name)
}

/// The hash on the line of `name` in a sha256sum listing ("<64 hex>  name").
#[cfg(any(windows, test))]
fn sum_for(listing: &str, name: &str) -> Option<String> {
    listing.lines().find_map(|l| {
        let (hash, file) = l.trim().split_once(char::is_whitespace)?;
        (file.trim().trim_start_matches('*') == name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hash.to_ascii_lowercase())
    })
}

/// SHA-256 of a file by certutil, which every Windows has: no hashing library for one check.
#[cfg(windows)]
fn sha256(path: &std::path::Path) -> Option<String> {
    let out = run("certutil", &["-hashfile", &path.display().to_string(), "SHA256"])?;
    // The one line of 64 hex digits (older Windows versions put spaces between the bytes); the
    // lines around it are in the language of Windows.
    let text = String::from_utf8_lossy(&out.stdout);
    let hash = text.lines().map(|l| l.split_whitespace().collect::<String>()).find(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    out.status.success().then(|| hash.to_ascii_lowercase())
}

fn fetch() -> Option<String> {
    let out = curl(&["-fsSL", "--max-time", "10", &format!("{SITE}/version.txt")])?;
    let v = String::from_utf8(out.stdout).ok()?.trim().to_string();
    // Only a plain version number is accepted from the network.
    let plain = !v.is_empty() && v.len() < 20 && v.chars().all(|ch| ch.is_ascii_digit() || ch == '.');
    (out.status.success() && plain).then_some(v)
}

/// Ask the website for its version number, in the background.
pub fn check(ctx: &egui::Context) {
    if lock(&FOUND).as_deref() == Some(CHECKING) {
        return;
    }
    *lock(&FOUND) = Some(CHECKING.into());
    // A download that failed, or an installer that was closed, can be tried again.
    #[cfg(windows)]
    lock(&GET).take_if(|g| g != CHECKING);
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        *lock(&FOUND) = Some(fetch().unwrap_or_default());
        ctx.request_repaint();
    });
}

/// Installers of earlier updates, which would stay in the temporary folder for good. Only the installer is deleted,
/// and its folder when nothing else is in it; one that is still running stays.
#[cfg(windows)]
fn clear_old(temp: &std::path::Path) {
    let list = |d: &std::path::Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
    let named = |p: &std::path::Path, a: &str, z: &str| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(a) && n.ends_with(z));
    for dir in list(temp).into_iter().filter(|d| named(d, "modalyx-update-", "") && !d.is_symlink()) {
        for f in list(&dir).into_iter().filter(|f| named(f, "modalyx_", "_x64-setup.exe")) {
            let _ = std::fs::remove_file(f);
        }
        let _ = std::fs::remove_dir(dir);
    }
}

/// Download the Windows installer of the website and start it; Modalyx then closes the usual way
/// (asking about unsaved changes), so the installer can replace it.
#[cfg(windows)]
fn install(ctx: &egui::Context, v: String) {
    *lock(&GET) = Some(CHECKING.into());
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        clear_old(&std::env::temp_dir());
        // A new folder for each download (create_dir fails if it exists), so no file planted beforehand is run.
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("modalyx-update-{}-{stamp}", std::process::id()));
        let exe = dir.join(format!("modalyx_{v}_x64-setup.exe"));
        let p = exe.display().to_string();
        let got = std::fs::create_dir(&dir).is_ok()
            && curl(&["-fsSL", "--max-time", "600", "-o", &p, &format!("{SITE}/download/modalyx-setup.exe")]).is_some_and(|o| o.status.success())
            // A Windows program starts with "MZ"; anything else (an error page) is not run.
            && std::fs::read(&exe).is_ok_and(|b| b.starts_with(b"MZ"));
        // The installer runs only if its SHA-256 is the one the website lists: a cut-off or altered download is not run.
        let checked = got && listed_sha256("modalyx-setup.exe").is_some_and(|want| sha256(&exe) == Some(want));
        let result = if !got {
            let _ = std::fs::remove_dir_all(&dir);
            "The installer could not be downloaded from modalyx-geo.vercel.app.".to_string()
        } else if !checked {
            let _ = std::fs::remove_dir_all(&dir);
            "The downloaded installer does not match the checksum listed on modalyx-geo.vercel.app, so it was not started. Press Check for updates to try again, or download it from the website.".to_string()
        } else {
            match Command::new(&exe).spawn() {
                Ok(_) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    String::new()
                }
                Err(e) => format!("The installer could not be started: {e}."),
            }
        };
        *lock(&GET) = Some(result);
        ctx.request_repaint();
    });
}

/// The manual as PDF, fetched from the website into a file the user chooses. A file already there is replaced
/// only by a complete PDF. Err holds the reason.
pub fn save_manual_pdf() -> Option<Result<(), String>> {
    let path = rfd::FileDialog::new().set_file_name("modalyx-manual.pdf").add_filter("PDF", &["pdf"]).save_file()?;
    match curl(&["-fsSL", "--max-time", "120", &format!("{SITE}/modalyx-manual.pdf")]) {
        Some(o) if o.status.success() && o.stdout.starts_with(b"%PDF") => {
            crate::io::write_file(&path, &o.stdout); // tells where it went, or why not
            Some(Ok(()))
        }
        _ => Some(Err("The PDF could not be fetched from modalyx-geo.vercel.app. Without internet, the same text is here under Manual.".into())),
    }
}

pub fn ui(ui: &mut egui::Ui) {
    let found = lock(&FOUND).clone();
    ui.horizontal(|ui| {
        let button = ui.add_enabled(found.as_deref() != Some(CHECKING), egui::Button::new("Check for updates"));
        if button.on_hover_text("Asks modalyx-geo.vercel.app for the newest version number. Nothing is sent, and nothing is asked unless this button is pressed.").clicked() {
            check(ui.ctx());
        }
        let page = format!("{SITE}/#download");
        match found.as_deref() {
            None => {}
            Some(CHECKING) => drop(ui.label("Checking...")),
            Some("") => {
                ui.label("The website could not be reached.");
                ui.hyperlink_to("Open the download page", page);
            }
            Some(v) if newer(v, env!("CARGO_PKG_VERSION")) => {
                ui.label(format!("Version {v} is available."));
                #[cfg(windows)]
                {
                    // Read the state first: a lock held through the match would block install() below.
                    let got = lock(&GET).clone();
                    match got.as_deref() {
                        None => {
                            if ui.button("Download and install").on_hover_text("Downloads the installer of the new version and starts it. Modalyx then closes (asking first about unsaved changes) so that the installer can replace it.").clicked() {
                                install(ui.ctx(), v.to_string());
                            }
                        }
                        Some(CHECKING) => {
                            ui.spinner();
                            ui.label("Downloading the installer...");
                        }
                        Some("") => drop(ui.label("Follow the installer to finish the update.")),
                        Some(e) => {
                            ui.label(e);
                            ui.hyperlink_to("Open the download page", page);
                        }
                    }
                }
                #[cfg(not(windows))]
                ui.hyperlink_to("Download it", page);
            }
            Some(_) => drop(ui.label("This is the newest version.")),
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn newer_compares_numbers_not_text() {
        assert!(super::newer("0.10.0", "0.9.3"));
        assert!(super::newer("0.4.1\n", "0.4.0"));
        assert!(!super::newer("0.4.0", "0.4.0"));
        assert!(!super::newer("0.3.9", "0.4.0"));
    }

    #[cfg(windows)]
    #[test]
    fn only_old_installers_are_deleted() {
        let temp = std::env::temp_dir().join(format!("modalyx-test-update-{}", std::process::id()));
        let put = |f: &str| {
            let f = temp.join(f);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, "MZ").unwrap();
        };
        ["modalyx-update-1-2/modalyx_0.4.9_x64-setup.exe", "modalyx-update-3-4/notes.txt", "other/modalyx_0.4.9_x64-setup.exe"].iter().for_each(|f| put(f));
        super::clear_old(&temp);
        let left = ["modalyx-update-1-2", "modalyx-update-3-4/notes.txt", "other/modalyx_0.4.9_x64-setup.exe"].map(|f| temp.join(f).exists());
        std::fs::remove_dir_all(&temp).unwrap();
        assert_eq!(left, [false, true, true]);
    }

    #[test]
    fn checksum_line_of_the_installer() {
        let h = "9e341ae4cae8c32153e8478d122674e268310830c0bc74cfad84bea63f9c4f85";
        let list = format!("{h}  modalyx-setup.exe\n{}  modalyx-macos.dmg\n", "0".repeat(64));
        assert_eq!(super::sum_for(&list, "modalyx-setup.exe").as_deref(), Some(h));
        assert_eq!(super::sum_for(&format!("{}  modalyx-setup.exe", h.to_uppercase()), "modalyx-setup.exe").as_deref(), Some(h));
        assert_eq!(super::sum_for(&list, "modalyx-linux.deb"), None);
        assert_eq!(super::sum_for("abc  modalyx-setup.exe", "modalyx-setup.exe"), None);
    }

    #[cfg(windows)]
    #[test]
    fn certutil_hash_is_sha256() {
        let f = std::env::temp_dir().join(format!("modalyx-sha-test-{}", std::process::id()));
        std::fs::write(&f, "abc").unwrap();
        let h = super::sha256(&f);
        let _ = std::fs::remove_file(&f);
        assert_eq!(h.as_deref(), Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
    }
}
