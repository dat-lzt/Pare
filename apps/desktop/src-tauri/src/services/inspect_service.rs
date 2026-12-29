use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use crate::domain::error::ErrorCode;
use crate::domain::error::PareError;
use crate::domain::path_rules::{sibling_output, zip_output};
use crate::domain::types::{FileRecord, InspectResult, Kind, WarningCode};
use crate::infra::fs_safe::TempDir;
use crate::infra::probe::probe_file;
use crate::infra::zip_io::expand_zip;

static ZIP_SESSION_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Default)]
pub struct InspectService {
    zip_sessions: Mutex<HashMap<String, TempDir>>,
}

impl InspectService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn inspect_paths(&self, paths: &[String]) -> InspectResult {
        let mut files = Vec::new();
        let mut roots = Vec::new();
        let mut zip_session_ids = Vec::new();
        let mut suggested = None;

        for raw in paths {
            let path = PathBuf::from(raw);
            if path.is_dir() {
                roots.push(path.to_string_lossy().to_string());
                if suggested.is_none() && paths.len() == 1 {
                    suggested = Some(sibling_output(&path).to_string_lossy().to_string());
                }
                walk_dir(&path, &path, None, &mut files);
            } else if is_zip(&path) {
                match expand_zip(&path) {
                    Ok(temp_dir) => {
                        let session_id =
                            format!("zip-{}-{}", std::process::id(), ZIP_SESSION_SEQ.fetch_add(1, Ordering::Relaxed));
                        let root_path = temp_dir.path().to_path_buf();
                        roots.push(root_path.to_string_lossy().to_string());
                        if suggested.is_none() && paths.len() == 1 {
                            suggested = Some(zip_output(&path).to_string_lossy().to_string());
                        }
                        walk_dir(&root_path, &root_path, Some(&session_id), &mut files);
                        self.zip_sessions
                            .lock()
                            .expect("zip_sessions")
                            .insert(session_id.clone(), temp_dir);
                        zip_session_ids.push(session_id);
                    }
                    Err(err) => {
                        push_error_record(&path, err, &mut files);
                    }
                }
            } else if path.is_file() {
                let rel = Path::new(path.file_name().unwrap_or_default());
                push_file(&path, rel, None, &mut files);
            }
        }

        InspectResult {
            files,
            roots,
            suggested_output: suggested,
            zip_session_ids,
        }
    }

    pub fn cleanup_sessions(&self, session_ids: &[String]) {
        let mut map = self.zip_sessions.lock().expect("zip_sessions");
        for id in session_ids {
            map.remove(id);
        }
    }

    pub fn cleanup_all(&self) {
        let mut map = self.zip_sessions.lock().expect("zip_sessions");
        map.clear();
    }
}

pub fn default_output_dir() -> PathBuf {
    let docs = dirs_document().unwrap_or_else(|| PathBuf::from("."));
    docs.join("Pare")
}

fn dirs_document() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("HOME") {
        let docs = PathBuf::from(&home).join("Documents");
        if docs.is_dir() {
            return Some(docs);
        }
        return Some(PathBuf::from(home));
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let docs = PathBuf::from(&profile).join("Documents");
        if docs.is_dir() {
            return Some(docs);
        }
        return Some(PathBuf::from(profile));
    }
    None
}

fn is_zip(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
}

fn walk_dir(root: &Path, dir: &Path, zip_session_id: Option<&str>, out: &mut Vec<FileRecord>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if name.starts_with('.') || name == "Thumbs.db" || name == "__MACOSX" {
            continue;
        }
        if path.is_dir() {
            walk_dir(root, &path, zip_session_id, out);
        } else if path.is_file() {
            let rel = path.strip_prefix(root).unwrap_or(&path);
            push_file(&path, rel, zip_session_id, out);
        }
    }
}

fn push_file(path: &Path, relative: &Path, zip_session_id: Option<&str>, out: &mut Vec<FileRecord>) {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name.starts_with('.') || name == ".DS_Store" || name == "Thumbs.db" {
        return;
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let kind = Kind::from_extension(ext);
    let input_bytes = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let meta = probe_file(path, kind);
    let warning_code = if kind == Kind::Webp && meta.animated {
        Some(WarningCode::AnimatedWebpPassthrough)
    } else {
        None
    };
    let error = if kind == Kind::Other {
        let label = if ext.is_empty() {
            String::new()
        } else {
            format!(".{ext}")
        };
        Some(PareError::new(ErrorCode::UnsupportedFormat).with_detail(label))
    } else {
        None
    };
    out.push(FileRecord {
        input_path: path.to_string_lossy().to_string(),
        relative_path: relative.to_string_lossy().replace('\\', "/"),
        input_bytes,
        kind,
        width: meta.width,
        height: meta.height,
        animated: meta.animated,
        has_alpha: meta.has_alpha,
        zip_session_id: zip_session_id.map(ToString::to_string),
        warning_code,
        error,
    });
}

fn push_error_record(path: &Path, error: PareError, out: &mut Vec<FileRecord>) {
    let name = path.file_name().unwrap_or_default();
    out.push(FileRecord {
        input_path: path.to_string_lossy().to_string(),
        relative_path: name.to_string_lossy().to_string(),
        input_bytes: fs::metadata(path).map(|m| m.len()).unwrap_or(0),
        kind: Kind::Other,
        width: None,
        height: None,
        animated: false,
        has_alpha: false,
        zip_session_id: None,
        warning_code: None,
        error: Some(error),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn inspect_dir_suggests_sibling_and_skips_hidden_noise() {
        let dir = TempDir::new("inspect-dir").unwrap();
        let folder = dir.path().join("Photos");
        fs::create_dir_all(folder.join("__MACOSX")).unwrap();
        fs::create_dir_all(folder.join("sub")).unwrap();
        fs::write(folder.join(".DS_Store"), b"noise").unwrap();
        fs::write(folder.join(".hidden.png"), b"noise").unwrap();
        fs::write(folder.join("Thumbs.db"), b"noise").unwrap();
        fs::write(folder.join("__MACOSX/ghost.png"), b"noise").unwrap();
        fs::write(folder.join("note.txt"), b"hello").unwrap();
        let good = folder.join("sub/cover.png");
        image::RgbImage::from_pixel(12, 8, image::Rgb([10, 20, 30])).save(&good).unwrap();

        let svc = InspectService::new();
        let res = svc.inspect_paths(&[folder.to_string_lossy().to_string()]);
        assert_eq!(res.suggested_output.as_deref(), Some(dir.path().join("Photos-pare").to_string_lossy().as_ref()));
        assert_eq!(res.files.len(), 2);

        let note = res.files.iter().find(|f| f.relative_path == "note.txt").unwrap();
        assert_eq!(note.kind, Kind::Other);
        assert_eq!(note.error.as_ref().unwrap().code, ErrorCode::UnsupportedFormat);

        let cover = res.files.iter().find(|f| f.relative_path == "sub/cover.png").unwrap();
        assert_eq!(cover.kind, Kind::Png);
        assert_eq!((cover.width, cover.height), (Some(12), Some(8)));
    }

    #[test]
    fn inspect_zip_tracks_and_cleans_session_temp_dirs() {
        let dir = TempDir::new("inspect-zip").unwrap();
        let png = dir.path().join("item.png");
        image::RgbImage::from_pixel(10, 10, image::Rgb([255, 0, 0])).save(&png).unwrap();
        let zip_path = dir.path().join("pack.zip");
        {
            let file = fs::File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            zw.start_file("nested/item.png", SimpleFileOptions::default()).unwrap();
            zw.write_all(&fs::read(&png).unwrap()).unwrap();
            zw.finish().unwrap();
        }

        let svc = InspectService::new();
        let res = svc.inspect_paths(&[zip_path.to_string_lossy().to_string()]);
        assert_eq!(res.zip_session_ids.len(), 1);
        assert_eq!(res.files.len(), 1);
        assert_eq!(res.files[0].relative_path, "nested/item.png");
        let extracted_root = PathBuf::from(&res.roots[0]);
        assert!(extracted_root.is_dir());

        svc.cleanup_sessions(&res.zip_session_ids);
        assert!(!extracted_root.exists());
    }

    #[test]
    fn inspect_multi_dir_omits_suggestion_and_reports_corrupt_zip() {
        let dir = TempDir::new("inspect-multi").unwrap();
        let d1 = dir.path().join("a");
        let d2 = dir.path().join("b");
        fs::create_dir_all(&d1).unwrap();
        fs::create_dir_all(&d2).unwrap();
        let bad_zip = dir.path().join("broken.zip");
        fs::write(&bad_zip, b"not a zip archive").unwrap();

        let svc = InspectService::new();
        let res = svc.inspect_paths(&[
            d1.to_string_lossy().to_string(),
            d2.to_string_lossy().to_string(),
            bad_zip.to_string_lossy().to_string(),
        ]);
        assert!(res.suggested_output.is_none());
        assert_eq!(res.files.len(), 1);
        assert_eq!(res.files[0].error.as_ref().unwrap().code, ErrorCode::ZipOpenFailed);
    }
}
