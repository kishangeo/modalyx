//! Reading session folders and table files, and saving files (a file dialog on the desktop,
//! a download in the browser).
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>
use crate::*;

pub fn save_text(name: &str, text: String) -> bool {
    // Excel reads a CSV with letters beyond ASCII (\u{b5}, \u{b1}) as UTF-8 only when it starts with this mark.
    let mark = if name.ends_with(".csv") && !text.is_ascii() { "\u{feff}" } else { "" };
    save_bytes(name, format!("{mark}{text}").into_bytes())
}

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    /// What became of the last file written, read by `update` for the status line.
    pub static WRITTEN: std::cell::Cell<Option<String>> = const { std::cell::Cell::new(None) };
}

/// Writes beside the file and then puts the new one in its place, so that a full disk or a crash never
/// leaves half a file where a whole one was. A failure is told in a dialog as well as in the status line.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_file(path: &std::path::Path, body: &[u8]) -> bool {
    let done = replace_file(path, body);
    WRITTEN.set(Some(match &done {
        Ok(()) => format!("Saved {}.", path.display()),
        Err(e) => {
            let why = format!("Cannot write {}: {e}. If the file is open in another program, close it there or save under another name.", path.display());
            rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Not saved").set_description(&why).show();
            why
        }
    }));
    done.is_ok()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn replace_file(path: &std::path::Path, body: &[u8]) -> std::io::Result<()> {
    // A link keeps pointing at its file: the file is replaced, not the link.
    let path = std::fs::canonicalize(path).unwrap_or(path.to_path_buf());
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let tmp = path.with_file_name(name);
    // On the disk before it takes the place of the good file: a power cut must not leave an empty one.
    match std::fs::File::create(&tmp).and_then(|mut f| std::io::Write::write_all(&mut f, body).and_then(|_| f.sync_all())) {
        Ok(()) => {}
        // A folder that takes no new files, though this one may be changed.
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && path.is_file() => return std::fs::write(&path, body),
        // A full disk, for one: what was written so far must not take the place of the good file.
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    }
    // The new file keeps who may read and write the old one.
    if let Ok(m) = std::fs::metadata(&path) {
        let _ = std::fs::set_permissions(&tmp, m.permissions());
    }
    let done = std::fs::rename(&tmp, &path);
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

/// The text of a table file: UTF-8, UTF-16 (Excel's "Unicode Text") or the older one-byte Western encoding.
pub fn decode(bytes: &[u8]) -> String {
    let wide = |f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&bytes[2..].as_chunks::<2>().0.iter().map(|b| f(*b)).collect::<Vec<_>>());
    match bytes {
        [0xFF, 0xFE, ..] => wide(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => wide(u16::from_be_bytes),
        _ => String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.iter().map(|&b| b as char).collect()),
    }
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
        rfd::FileDialog::new().add_filter(ext.to_uppercase(), &[ext]).set_file_name(name).save_file().is_some_and(|p| write_file(&p, &text))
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

/// A picture file, by its extension: opened as a table, it is placed by hand on Images.
pub fn is_picture(name: &str) -> bool {
    let x = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    ["png", "tif", "tiff", "jpg", "jpeg", "bmp"].contains(&x.as_str())
}

/// Last part of a path, for display.
pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// A sheet as tab-separated text. The cells are read one by one: a full grid would reach to the last cell, and
/// a stray one in the far corner of a sheet then asks for hundreds of gigabytes, which ends the program.
fn sheet_text<R: std::io::Read + std::io::Seek>(wb: &mut calamine::Sheets<R>, sheet: &str) -> Option<String> {
    use calamine::{Data, Reader, Sheets};
    let mut rows: std::collections::BTreeMap<u32, Vec<(u32, String)>> = Default::default();
    let mut put = |(r, c): (u32, u32), v: Data| {
        let v = v.to_string().replace(['\t', '\n', '\r'], " ");
        if !v.is_empty() {
            rows.entry(r).or_default().push((c, v));
        }
    };
    match wb {
        Sheets::Xlsx(x) => {
            let mut cells = x.worksheet_cells_reader(sheet).ok()?;
            while let Some(c) = cells.next_cell().ok()? {
                put(c.get_position(), c.get_value().clone().into());
            }
        }
        Sheets::Xlsb(x) => {
            let mut cells = x.worksheet_cells_reader(sheet).ok()?;
            while let Some(c) = cells.next_cell().ok()? {
                put(c.get_position(), c.get_value().clone().into());
            }
        }
        // The older formats end at 65536 rows and 256 columns.
        _ => {
            let range = wb.worksheet_range(sheet).ok()?;
            for (r, c, v) in range.used_cells() {
                put((r as u32, c as u32), v.clone());
            }
        }
    }
    let first = rows.values().flatten().map(|c| c.0).min()?;
    let mut out = String::new();
    for cells in rows.values_mut() {
        cells.sort_by_key(|c| c.0);
        let mut at = first;
        for (c, v) in cells {
            out.extend(std::iter::repeat_n('\t', c.saturating_sub(at) as usize));
            out.push_str(v);
            at = *c;
        }
        out.push('\n');
    }
    Some(out)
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
            let Some(text) = sheet_text(&mut wb, &sheet) else { continue };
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
        let text = decode(bytes);
        out = jeol::parse_table(&text, name);
        cols = jeol::table_columns(&text);
        for s in out.iter_mut().filter(|s| s.sample.is_empty()) {
            s.sample = stem.to_string();
        }
    }
    if out.is_empty() {
        return Err(format!("No analyses found in {file}. A table needs the names of the oxides (SiO2, MgO ...) in a header row or in its first column, and at least three oxide values per analysis. Element columns are converted to oxides only with a weight unit (Si wt%, Si(Mass%)); bare symbols (Si, Mg) may be atoms or cations, so export oxide or element wt.%."));
    }
    Ok(Preview { name: name.to_string(), spots: out, cols })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_in_other_encodings_are_read() {
        let text = "Sample\tSiO2\tMgO\tFeO\r\nr\u{e9}f\t40\t50\t10\r\n";
        let wide = |mark: [u8; 2], f: fn(u16) -> [u8; 2]| mark.into_iter().chain(text.encode_utf16().flat_map(f)).collect::<Vec<u8>>();
        let western: Vec<u8> = text.chars().map(|c| c as u8).collect();
        for b in [text.as_bytes().to_vec(), wide([0xFF, 0xFE], u16::to_le_bytes), wide([0xFE, 0xFF], u16::to_be_bytes), western] {
            let p = table_preview("t.txt", &b).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!((p.spots.len(), p.spots[0].sample.as_str(), p.spots[0].total), (1, "r\u{e9}f", 100.0));
        }
    }

    #[test]
    fn a_stray_cell_in_the_far_corner_of_a_sheet_does_no_harm() {
        let mut wb = rust_xlsxwriter::Workbook::new();
        let w = wb.add_worksheet();
        for (c, (n, v)) in [("SiO2", 40.0), ("MgO", 50.0), ("FeO", 10.0)].into_iter().enumerate() {
            w.write(2, 3 + c as u16, n).unwrap();
            w.write(3, 3 + c as u16, v).unwrap();
        }
        w.write(1_048_575, 16_383, "x").unwrap();
        let p = table_preview("t.xlsx", &wb.save_to_buffer().unwrap()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((p.spots.len(), p.spots[0].total, p.spots[0].sample.as_str()), (1, 100.0, "Sheet1"));
    }

    #[test]
    fn a_file_is_replaced_whole_or_not_at_all() {
        let dir = std::env::temp_dir().join(format!("modalyx-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.modalyx");
        replace_file(&f, b"one").unwrap();
        replace_file(&f, b"two").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"two");
        // A folder of that name cannot be replaced: an error, and nothing left beside it.
        assert!(replace_file(&dir, b"x").is_err());
        assert!(replace_file(&dir.join("no/such/folder.csv"), b"x").is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
