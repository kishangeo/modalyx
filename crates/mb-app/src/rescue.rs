//! Unsaved work survives a crash or a power cut: while the project has unsaved changes, a copy lies beside the list
//! of recent files. A normal end removes it; a copy that no running Modalyx holds is opened at the next start.
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

/// The copy this window keeps. The lock tells other windows that its owner is alive.
pub struct Copy {
    path: PathBuf,
    file: File,
}

impl Copy {
    pub fn new(dir: &Path) -> Option<Copy> {
        std::fs::create_dir_all(dir).ok()?;
        let path = dir.join(format!("unsaved-{}.txt", std::process::id()));
        let file = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&path).ok()?;
        file.try_lock().ok()?;
        Some(Copy { path, file })
    }

    /// First line: the project's own file ("" for none); then the project.
    pub fn write(&mut self, project_file: &str, doc: &str) {
        // ponytail: written in place; a power cut within these milliseconds loses the copy, not the saved project.
        let _ = self.file.rewind();
        let _ = self.file.set_len(0);
        let _ = write!(self.file, "{}\n{doc}", project_file.replace('\n', " "));
    }

    pub fn remove(self) {
        drop(self.file);
        let _ = std::fs::remove_file(self.path);
    }
}

/// The project file and the content of a copy whose owner did not end normally. It is taken away.
pub fn left_behind(dir: &Path) -> Option<(String, String)> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
        if !(name.starts_with("unsaved-") && name.ends_with(".txt")) {
            continue;
        }
        let Ok(mut f) = OpenOptions::new().read(true).write(true).open(&path) else { continue };
        if f.try_lock().is_err() {
            continue; // its window is open
        }
        let mut s = String::new();
        let read = f.read_to_string(&mut s);
        drop(f);
        let _ = std::fs::remove_file(&path);
        if let (Ok(_), Some((file, doc))) = (read, s.split_once('\n')) {
            if !doc.is_empty() {
                return Some((file.to_string(), doc.to_string()));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_copy_without_an_owner_comes_back() {
        let dir = std::env::temp_dir().join(format!("modalyx-rescue-{}", std::process::id()));
        let mut c = Copy::new(&dir).unwrap();
        c.write("C:/runs/a.modalyx", "a longer project");
        c.write("C:/runs/a.modalyx", "{project}");
        assert_eq!(left_behind(&dir), None);
        drop(c); // as when the program is ended from outside: the file stays, the lock goes
        assert_eq!(left_behind(&dir), Some(("C:/runs/a.modalyx".into(), "{project}".into())));
        assert_eq!(left_behind(&dir), None);
        let mut c = Copy::new(&dir).unwrap();
        c.write("", "{project}");
        c.remove();
        assert_eq!(left_behind(&dir), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
