//! Reading session folders and table files, and saving files (a file dialog on the desktop,
//! a download in the browser).
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>
use crate::*;

pub fn save_text(name: &str, text: String) -> bool {
    // Excel reads a CSV with letters beyond ASCII (\u{b5}, \u{b1}) as UTF-8 only when it starts with this mark.
    let mark = if name.ends_with(".csv") && !text.is_ascii() { "\u{feff}" } else { "" };
    save_bytes(name, format!("{mark}{text}").into_bytes())
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    /// Browser downloads: the file name and whether the browser took it, read by `update` for the status line.
    pub static DOWNLOADED: std::cell::RefCell<Vec<(String, bool)>> = Default::default();
}

/// True when the file was written. In the browser the answer comes later (`DOWNLOADED`), so this is false.
pub fn save_bytes(name: &str, text: Vec<u8>) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let ext = name.rsplit('.').next().unwrap_or("");
        rfd::FileDialog::new().add_filter(ext.to_uppercase(), &[ext]).set_file_name(name).save_file().is_some_and(|p| std::fs::write(p, text).is_ok())
    }
    #[cfg(target_arch = "wasm32")]
    {
        use eframe::wasm_bindgen::JsCast as _;
        use eframe::web_sys;
        // A download link pressed by the program: the browser puts the file in its downloads at once, with no question in between.
        // ponytail: the object URL is not revoked (a few kB per save until the page closes); revoke on a timer if saves get large.
        let ok = (|| {
            let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(&text[..]));
            let url = web_sys::Url::create_object_url_with_blob(&web_sys::Blob::new_with_u8_array_sequence(&parts).ok()?).ok()?;
            let a = web_sys::window()?.document()?.create_element("a").ok()?.dyn_into::<web_sys::HtmlElement>().ok()?;
            a.set_attribute("href", &url).ok()?;
            a.set_attribute("download", name).ok()?;
            a.click();
            Some(())
        })()
        .is_some();
        DOWNLOADED.with(|d| d.borrow_mut().push((name.to_string(), ok)));
        false
    }
}

/// The analyses and calibrated BSE images of one session folder, from its file names and a reader.
pub fn read_entries(
    dir: &str,
    names: &[String],
    read: &dyn Fn(&str) -> Option<Vec<u8>>,
    path: &dyn Fn(&str) -> String,
    out: &mut Vec<Spot>,
    images: &mut Vec<bse::Image>,
) {
    let find = |n: &str| names.iter().find(|m| m.eq_ignore_ascii_case(n));
    let text = |n: &str| find(n).and_then(|m| read(m)).map(|b| String::from_utf8_lossy(&b).into_owned());
    let folder = dir.rsplit(['/', '\\']).next().unwrap_or(dir);
    // A picture with a JEOL sidecar (.txt) is a calibrated BSE image; .ipr and *_PosInfo.xml refine it.
    for txt in names.iter().filter(|n| n.to_ascii_lowercase().ends_with(".txt")) {
        let stem = &txt[..txt.len() - 4];
        let Some(pic) = ["bmp", "tif", "tiff", "jpg", "png"].iter().find_map(|x| find(&format!("{stem}.{x}"))) else { continue };
        let Some(mut im) = text(txt).and_then(|t| bse::parse_sidecar(&t, text(&format!("{stem}.ipr")).as_deref())) else { continue };
        im.name = format!("{folder}/{pic}");
        im.path = path(pic);
        if let Some(x) = text(&format!("{stem}_PosInfo.xml")) {
            im.links = bse::parse_posinfo(&x);
        }
        images.push(im);
    }
    if let (Some(e), Some(w)) = (text("elem.qnt"), text("wt.qnt")) {
        let mut spots = jeol::parse_qnt(&e, &w, text("stg.qnt").as_deref(), text("summary.qnt").as_deref(), dir);
        for s in &mut spots {
            if s.sample.is_empty() {
                s.sample = folder.to_string();
            }
            s.beam_um = read(&format!("Pos_{:04}/data001.cnd", s.no)).and_then(|b| jeol::beam_diameter(&String::from_utf8_lossy(&b)));
        }
        out.append(&mut spots);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn read_folder(dir: &std::path::Path, out: &mut Vec<Spot>, images: &mut Vec<bse::Image>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let entries: Vec<std::path::PathBuf> = entries.flatten().map(|e| e.path()).collect();
    let names: Vec<String> =
        entries.iter().filter(|p| p.is_file()).filter_map(|p| p.file_name().map(|f| f.to_string_lossy().into_owned())).collect();
    let (read, path) = (|n: &str| std::fs::read(dir.join(n)).ok(), |n: &str| dir.join(n).display().to_string());
    read_entries(&dir.display().to_string(), &names, &read, &path, out, images);
    for p in entries.iter().filter(|p| p.is_dir()) {
        read_folder(p, out, images);
    }
}

/// The files a session folder needs, by extension: the browser reads only these.
#[cfg(target_arch = "wasm32")]
pub fn session_file(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let x = name.rsplit('.').next().unwrap_or("");
    ["qnt", "txt", "ipr", "xml", "bmp", "tif", "tiff", "jpg", "png"].contains(&x) || name.ends_with("data001.cnd")
}

/// A session folder chosen in the browser: (path below the chosen folder, content) of every file.
/// Its pictures are kept in memory for the image viewer.
#[cfg(target_arch = "wasm32")]
pub fn read_files(files: Vec<(String, Vec<u8>)>, out: &mut Vec<Spot>, images: &mut Vec<bse::Image>) {
    let mut dirs: std::collections::BTreeMap<&str, Vec<(String, &Vec<u8>)>> = Default::default();
    let all: std::collections::HashMap<&str, &Vec<u8>> = files.iter().map(|(p, b)| (p.as_str(), b)).collect();
    for (p, b) in &files {
        let (dir, name) = p.rsplit_once('/').unwrap_or(("", p));
        dirs.entry(dir).or_default().push((name.to_string(), b));
    }
    for (dir, list) in &dirs {
        let names: Vec<String> = list.iter().map(|f| f.0.clone()).collect();
        let read = |n: &str| all.get(if dir.is_empty() { n.to_string() } else { format!("{dir}/{n}") }.as_str()).map(|b| b.to_vec());
        let path = |n: &str| format!("{}{dir}/{n}", viewer::KEPT);
        let first = images.len();
        read_entries(dir, &names, &read, &path, out, images);
        for im in &images[first..] {
            if let Some(b) = read(&im.path[viewer::KEPT.len() + dir.len() + 1..]) {
                viewer::keep(&im.path, b);
            }
        }
    }
}

/// Where the list of recent project files is kept.
#[cfg(not(target_arch = "wasm32"))]
pub fn recent_file() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(base.join("Modalyx").join("recent.txt"))
}

/// Why a project file could not be opened, in plain words.
pub fn not_a_project(name: &str, e: &serde_json::Error) -> String {
    let file = file_name(name);
    if e.is_eof() {
        format!("{file} is incomplete: the end of the file is missing, as after an interrupted copy or download. Nothing was opened; try another copy.")
    } else {
        format!("{file} is not a Modalyx project, or the file is damaged. Nothing was opened. ({e})")
    }
}

/// Last part of a path, for display.
pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The analyses of a table file (CSV or tab-separated text, or every sheet of an Excel workbook)
/// together with the reading of its columns.
pub fn table_preview(name: &str, bytes: &[u8]) -> Result<Preview, String> {
    let file = file_name(name);
    let (stem, ext) = file.rsplit_once('.').unwrap_or((file, ""));
    let mut out = vec![];
    let mut cols: Vec<(String, String)> = vec![];
    if matches!(ext.to_ascii_lowercase().as_str(), "xlsx" | "xlsm" | "xlsb" | "xls" | "ods") {
        use calamine::Reader;
        let mut wb = calamine::open_workbook_auto_from_rs(std::io::Cursor::new(bytes)).map_err(|e| format!("Cannot read {file}: {e}"))?;
        // A workbook of Modalyx: its other sheets hold means and fits, which are no analyses.
        let names = wb.sheet_names();
        let own = ["Raw data", "Manifest"].iter().all(|n| names.iter().any(|s| s == n));
        for sheet in names.into_iter().filter(|s| !own || s == "Raw data") {
            let Ok(range) = wb.worksheet_range(&sheet) else { continue };
            let text: String = range
                .rows()
                .map(|r| r.iter().map(|c| c.to_string().replace(['\t', '\n', '\r'], " ")).collect::<Vec<_>>().join("\t") + "\n")
                .collect();
            let mut spots = jeol::parse_table(&text, &format!("{name} [{sheet}]"));
            // Only sheets that give analyses count: a notes sheet with an SiO2 heading would only confuse.
            if !spots.is_empty() {
                for c in jeol::table_columns(&text) {
                    if !cols.contains(&c) {
                        cols.push(c);
                    }
                }
            }
            for s in spots.iter_mut().filter(|s| s.sample.is_empty()) {
                s.sample = sheet.clone();
            }
            out.append(&mut spots);
        }
    } else {
        out = jeol::parse_table(&String::from_utf8_lossy(bytes), name);
        cols = jeol::table_columns(&String::from_utf8_lossy(bytes));
        for s in out.iter_mut().filter(|s| s.sample.is_empty()) {
            s.sample = stem.to_string();
        }
    }
    if out.is_empty() {
        if matches!(ext.to_ascii_lowercase().as_str(), "png" | "tif" | "tiff" | "jpg" | "jpeg" | "bmp") {
            return Err(format!("{file} is a picture, not a table. BSE images are read with Import JEOL session folder, where a text file beside the image gives its scale and position; other pictures cannot be placed."));
        }
        return Err(format!("No analyses found in {file}. A table needs a header row that names the oxides (SiO2, MgO ...) and at least three oxide values per row. Element columns are converted to oxides only with a weight unit (Si wt%, Si(Mass%)); bare symbols (Si, Mg) may be atoms or cations, so export oxide or element wt.%."));
    }
    Ok(Preview { name: name.to_string(), spots: out, cols })
}
