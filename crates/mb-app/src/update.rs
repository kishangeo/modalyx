//! Check for updates: asks the website for its version number, only when the button is pressed.
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>
use std::process::Command;
use std::sync::Mutex;

const SITE: &str = "https://modalyx-geo.vercel.app";
const CHECKING: &str = "...";
/// None: not asked yet. CHECKING while the answer is awaited, "" when it failed, else the version on the website.
static FOUND: Mutex<Option<String>> = Mutex::new(None);

fn numbers(v: &str) -> Vec<u32> {
    v.trim().split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

fn newer(latest: &str, mine: &str) -> bool {
    numbers(latest) > numbers(mine)
}

fn curl(args: &[&str]) -> Option<std::process::Output> {
    // ponytail: curl is part of Windows 10 and later, macOS and most Linux systems; use an HTTP crate if that fails somewhere.
    let mut c = Command::new("curl");
    c.args(args);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no console window
    c.output().ok()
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
    if FOUND.lock().unwrap().as_deref() == Some(CHECKING) {
        return;
    }
    *FOUND.lock().unwrap() = Some(CHECKING.into());
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        *FOUND.lock().unwrap() = Some(fetch().unwrap_or_default());
        ctx.request_repaint();
    });
}

/// The manual as PDF, fetched from the website into a file the user chooses. Err holds the reason.
pub fn save_manual_pdf() -> Option<Result<String, String>> {
    let path = rfd::FileDialog::new().set_file_name("modalyx-manual.pdf").add_filter("PDF", &["pdf"]).save_file()?;
    let p = path.display().to_string();
    let ok = curl(&["-fsSL", "--max-time", "120", "-o", &p, &format!("{SITE}/modalyx-manual.pdf")]).is_some_and(|o| o.status.success())
        && std::fs::read(&path).is_ok_and(|b| b.starts_with(b"%PDF"));
    Some(if ok { Ok(p) } else {
        let _ = std::fs::remove_file(&path);
        Err("The PDF could not be fetched from modalyx-geo.vercel.app. Without internet, the same text is here under Manual.".into())
    })
}

pub fn ui(ui: &mut egui::Ui) {
    let found = FOUND.lock().unwrap().clone();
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
}
