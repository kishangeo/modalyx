//! The web version's start: the browser checks before the program runs, the copy of unsaved work
//! kept in the browser, and the message when the program cannot start.
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>
use crate::*;

/// Unsaved changes in the web version: closing or reloading the tab asks first.
pub static UNSAVED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn start() {
    use eframe::wasm_bindgen::JsCast as _;
    if let Some(w) = eframe::web_sys::window() {
        let ask = eframe::wasm_bindgen::closure::Closure::<dyn FnMut(eframe::web_sys::Event)>::new(|e: eframe::web_sys::Event| {
            if UNSAVED.load(std::sync::atomic::Ordering::Relaxed) {
                e.prevent_default();
            }
        });
        w.set_onbeforeunload(Some(ask.as_ref().unchecked_ref()));
        ask.forget();
    }
    wasm_bindgen_futures::spawn_local(async {
        let canvas = eframe::web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("the_canvas_id"))
            .expect("canvas element")
            .dyn_into::<eframe::web_sys::HtmlCanvasElement>()
            .expect("canvas element");
        let w = eframe::web_sys::window().expect("window");
        let mut app = App::default();
        if w.inner_width().ok().and_then(|v| v.as_f64()).is_some_and(|v| v < 768.0) {
            app.status = "Modalyx is made for a screen at least 768 pixels wide: turn the phone sideways, or use a tablet or computer.".into();
        }
        app.dark = w.local_storage().ok().flatten().and_then(|s| s.get_item(THEME).ok().flatten()).as_deref() != Some("light");
        // Unsaved work of the last visit, kept in this browser by `keep`.
        let stored = w.local_storage().ok().flatten().and_then(|s| s.get_item(KEPT).ok().flatten());
        app.kept = stored.clone().unwrap_or_default();
        if let Some(mut doc) = stored.and_then(|t| serde_json::from_str::<Doc>(&t).ok()) {
            rehint(&mut doc);
            app.doc = doc;
            app.recalculate();
            app.status = "Restored the unsaved project of your last visit, kept in this browser. Save project keeps it as a file.".into();
        }
        // app/?demo=1 (the website's Try the demo) opens the demo session, asking first if a restored project would be replaced.
        if w.location().search().unwrap_or_default().contains("demo=1") {
            if app.snapshot() != app.saved {
                app.confirm = Some(Pending::Demo);
            } else {
                app.demo();
            }
        }
        let started = eframe::WebRunner::new()
            .start(canvas, eframe::WebOptions::default(), Box::new(|cc| {
                theme::fonts(&cc.egui_ctx);
                Ok(Box::new(app))
            }))
            .await;
        // The loading note stays until the program runs; without WebGL it says why nothing else appears.
        if let Some(note) = w.document().and_then(|d| d.get_element_by_id("loading")) {
            match started {
                Ok(()) => note.remove(),
                Err(e) => {
                    let why = e.as_string().unwrap_or_else(|| format!("{e:?}")).replace('&', "&amp;").replace('<', "&lt;");
                    note.set_inner_html(&format!("<p>Modalyx could not start in this browser: it needs WebGL, which is turned off or not available here ({why}). Turn on hardware acceleration in the browser settings or try another browser, or <a href=\"../#download\">download Modalyx</a> for Windows, macOS or Linux.</p>"));
                }
            }
        }
    });
}

/// Browser storage key of the unsaved project (`keep`).
const KEPT: &str = "modalyx-unsaved-project";

/// Browser storage key of the theme.
const THEME: &str = "modalyx-theme";

/// The theme chosen last is the one of the next visit.
pub fn keep_theme(dark: bool) {
    if let Some(s) = eframe::web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.set_item(THEME, if dark { "dark" } else { "light" });
    }
}

/// Keeps the project in the browser while it has unsaved changes (None removes it), so a closed tab loses nothing.
pub fn keep(snap: Option<&str>) {
    let Some(s) = eframe::web_sys::window().and_then(|w| w.local_storage().ok().flatten()) else { return };
    // Too large for the browser's storage (about 5 MB): better nothing than an older project.
    if snap.is_none_or(|t| s.set_item(KEPT, t).is_err()) {
        let _ = s.remove_item(KEPT);
    }
}
