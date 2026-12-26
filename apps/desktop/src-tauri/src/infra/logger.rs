use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

pub fn write_debug(log_path: Option<&Path>, line: &str) {
    let Some(path) = log_path else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{line}");
    }
}
