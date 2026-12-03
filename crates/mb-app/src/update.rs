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

fn fetch() -> Option<String> {
    // ponytail: curl is part of Windows 10 and later, macOS and most Linux systems; use an HTTP crate if that fails somewhere.
    let mut c = Command::new("curl");
    c.args(["-fsSL", "--max-time", "10", &format!("{SITE}/version.txt")]);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no console window
    let out = c.output().ok()?;
    let v = String::from_utf8(out.stdout).ok()?.trim().to_string();
    // Only a plain version number is accepted from the network.
    let plain = !v.is_empty() && v.len() < 20 && v.chars().all(|ch| ch.is_ascii_digit() || ch == '.');
    (out.status.success() && plain).then_some(v)
}

pub fn ui(ui: &mut egui::Ui) {
    let found = FOUND.lock().unwrap().clone();
    ui.horizontal(|ui| {
        let button = ui.add_enabled(found.as_deref() != Some(CHECKING), egui::Button::new("Check for updates"));
        if button.on_hover_text("Asks modalyx-geo.vercel.app for the newest version number. Nothing is sent, and nothing is asked unless this button is pressed.").clicked() {
            *FOUND.lock().unwrap() = Some(CHECKING.into());
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                *FOUND.lock().unwrap() = Some(fetch().unwrap_or_default());
                ctx.request_repaint();
            });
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
