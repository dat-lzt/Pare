use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::path_rules::{safe_join, unique_candidate_path};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new(prefix: &str) -> Result<Self, PareError> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "pare-{prefix}-{}-{nanos}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&path).map_err(|err| map_io_error(err, ErrorCode::TempDirFailed))?;
        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn map_io_error(err: std::io::Error, fallback: ErrorCode) -> PareError {
    let code = match err.raw_os_error() {
        Some(28) | Some(112) => ErrorCode::DiskFull,
        Some(13) | Some(1) | Some(5) => ErrorCode::PermissionDenied,
        _ if err.kind() == std::io::ErrorKind::PermissionDenied => ErrorCode::PermissionDenied,
        _ if err.kind() == std::io::ErrorKind::NotFound => ErrorCode::FileNotFound,
        _ => fallback,
    };
    PareError::new(code).with_detail(err.to_string())
}

pub fn ensure_within_output_root(output_root: &Path, candidate: &Path) -> Result<(), PareError> {
    if !output_root.exists() {
        return Ok(());
    }
    let root_canon = fs::canonicalize(output_root)
        .map_err(|err| map_io_error(err, ErrorCode::OutputPathEscape))?;

    let mut existing = candidate.to_path_buf();
    while !existing.exists() {
        if let Some(parent) = existing.parent() {
            if parent.as_os_str().is_empty() {
                break;
            }
            existing = parent.to_path_buf();
        } else {
            break;
        }
    }
    if existing.exists() {
        let resolved = fs::canonicalize(&existing)
            .map_err(|err| map_io_error(err, ErrorCode::OutputPathEscape))?;
        if !resolved.starts_with(&root_canon) {
            return Err(PareError::new(ErrorCode::OutputPathEscape));
        }
    }
    Ok(())
}

pub fn check_symlink_escape(output_root: &Path, relative: &str) -> Result<PathBuf, PareError> {
    let joined = safe_join(output_root, relative)?;
    let mut cursor = output_root.to_path_buf();
    for component in Path::new(relative).components() {
        if let std::path::Component::Normal(part) = component {
            cursor.push(part);
            if let Ok(meta) = fs::symlink_metadata(&cursor) {
                if meta.file_type().is_symlink() {
                    return Err(PareError::new(ErrorCode::OutputPathEscape));
                }
            }
        }
    }
    ensure_within_output_root(output_root, &joined)?;
    Ok(joined)
}

pub fn atomic_write_from_file(source: &Path, dest: &Path) -> Result<(), PareError> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|err| map_io_error(err, ErrorCode::IoError))?;
    }
    let tmp = paretmp_path(dest);
    let result = (|| -> std::io::Result<()> {
        let mut reader = File::open(source)?;
        let mut writer = File::create(&tmp)?;
        std::io::copy(&mut reader, &mut writer)?;
        writer.sync_all()?;
        drop(writer);
        fs::rename(&tmp, dest)?;
        Ok(())
    })();
    if let Err(err) = result {
        let _ = fs::remove_file(&tmp);
        return Err(map_io_error(err, ErrorCode::IoError));
    }
    Ok(())
}

pub fn atomic_write_bytes(bytes: &[u8], dest: &Path) -> Result<(), PareError> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|err| map_io_error(err, ErrorCode::IoError))?;
    }
    let tmp = paretmp_path(dest);
    let result = (|| -> std::io::Result<()> {
        let mut writer = File::create(&tmp)?;
        writer.write_all(bytes)?;
        writer.sync_all()?;
        drop(writer);
        fs::rename(&tmp, dest)?;
        Ok(())
    })();
    if let Err(err) = result {
        let _ = fs::remove_file(&tmp);
        return Err(map_io_error(err, ErrorCode::IoError));
    }
    Ok(())
}

pub fn publish_atomic(
    source: &Path,
    output_root: &Path,
    relative_with_ext: &str,
) -> Result<PathBuf, PareError> {
    fs::create_dir_all(output_root).map_err(|err| map_io_error(err, ErrorCode::PermissionDenied))?;
    let initial = check_symlink_escape(output_root, relative_with_ext)?;
    if let Some(parent) = initial.parent() {
        ensure_within_output_root(output_root, parent)?;
        fs::create_dir_all(parent).map_err(|err| map_io_error(err, ErrorCode::PermissionDenied))?;
        ensure_within_output_root(output_root, parent)?;
    }
    let dest = unique_candidate_path(initial, |p| p.exists());
    ensure_within_output_root(output_root, &dest)?;
    atomic_write_from_file(source, &dest)?;
    Ok(dest)
}

pub fn paretmp_path(dest: &Path) -> PathBuf {
    let ext = dest
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bin");
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    dest.with_extension(format!("{ext}.{seq}.paretmp"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn blocks_symlink_escape_outside_output_root() {
        let base = TempDir::new("symlink-test").unwrap();
        let outside = base.path().join("outside");
        let out_root = base.path().join("out");
        fs::create_dir_all(&outside).unwrap();
        fs::create_dir_all(&out_root).unwrap();
        let link = out_root.join("escape");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        let res = check_symlink_escape(&out_root, "escape/file.webp");
        assert_eq!(res.unwrap_err().code, ErrorCode::OutputPathEscape);
    }

    #[test]
    fn unique_publish_never_overwrites() {
        let base = TempDir::new("publish-test").unwrap();
        let src = base.path().join("src.bin");
        fs::write(&src, b"hello").unwrap();
        let out = base.path().join("out");
        let p1 = publish_atomic(&src, &out, "cover.webp").unwrap();
        let p2 = publish_atomic(&src, &out, "cover.webp").unwrap();
        assert_ne!(p1, p2);
        assert!(p2.ends_with("cover-2.webp"));
    }
}
