use std::collections::HashSet;
use std::fs::{self, File};
use std::path::Path;

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::path_rules::{safe_join, unique_zip_name};
use crate::domain::types::{Kind, ZipEntry};
use crate::infra::fs_safe::{map_io_error, paretmp_path, TempDir};

const MAX_FILES: usize = 500;
const MAX_BYTES: u64 = 200 * 1024 * 1024;

pub fn expand_zip(path: &Path) -> Result<TempDir, PareError> {
    let file = File::open(path).map_err(|_| PareError::new(ErrorCode::ZipOpenFailed))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|_| PareError::new(ErrorCode::ZipOpenFailed))?;
    if archive.len() > MAX_FILES {
        return Err(PareError::new(ErrorCode::ZipTooLarge));
    }
    let dest = TempDir::new("zip")?;
    let mut written = 0u64;
    let mut images = 0usize;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|_| PareError::new(ErrorCode::ZipOpenFailed))?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = entry.enclosed_name().map(|item| item.to_path_buf()) else {
            return Err(PareError::new(ErrorCode::ZipPathUnsafe));
        };
        if rel.components().any(|part| part.as_os_str() == "__MACOSX") {
            continue;
        }
        let ext = rel.extension().and_then(|item| item.to_str()).unwrap_or("");
        if Kind::from_extension(ext) == Kind::Other {
            continue;
        }
        let target = safe_join(dest.path(), &rel.to_string_lossy())?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| map_io_error(err, ErrorCode::TempDirFailed))?;
        }
        let mut output =
            File::create(&target).map_err(|_| PareError::new(ErrorCode::ZipOpenFailed))?;
        let copied = std::io::copy(&mut entry, &mut output)
            .map_err(|_| PareError::new(ErrorCode::ZipOpenFailed))?;
        written = written.saturating_add(copied);
        if written > MAX_BYTES {
            return Err(PareError::new(ErrorCode::ZipTooLarge));
        }
        images += 1;
    }

    if images == 0 {
        return Err(PareError::new(ErrorCode::ZipEmpty));
    }
    Ok(dest)
}

pub fn create_zip(dest: &Path, entries: &[ZipEntry]) -> Result<(), PareError> {
    if entries.is_empty() {
        return Err(PareError::new(ErrorCode::NoProcessableJobs));
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| map_io_error(err, ErrorCode::PermissionDenied))?;
    }
    let tmp = paretmp_path(dest);
    let result = (|| -> Result<(), PareError> {
        let file = File::create(&tmp)
            .map_err(|err| map_io_error(err, ErrorCode::PermissionDenied))?;
        let mut archive = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        let mut used = HashSet::new();
        for entry in entries {
            let source = Path::new(entry.path.trim());
            if !source.is_file() {
                return Err(PareError::new(ErrorCode::FileNotFound));
            }
            let name = unique_zip_name(&mut used, &entry.name);
            archive
                .start_file(name, options)
                .map_err(|_| PareError::new(ErrorCode::ZipCreateFailed))?;
            let mut input =
                File::open(source).map_err(|_| PareError::new(ErrorCode::FileNotFound))?;
            std::io::copy(&mut input, &mut archive)
                .map_err(|_| PareError::new(ErrorCode::ZipCreateFailed))?;
        }
        let mut finished = archive
            .finish()
            .map_err(|_| PareError::new(ErrorCode::ZipCreateFailed))?;
        use std::io::Write;
        finished
            .flush()
            .map_err(|_| PareError::new(ErrorCode::ZipCreateFailed))?;
        finished
            .sync_all()
            .map_err(|_| PareError::new(ErrorCode::ZipCreateFailed))?;
        drop(finished);
        fs::rename(&tmp, dest)
            .map_err(|err| map_io_error(err, ErrorCode::PermissionDenied))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn expands_valid_zip_and_rejects_slip() {
        let dir = TempDir::new("zip-unit").unwrap();
        let good = dir.path().join("good.zip");
        let file = File::create(&good).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        writer.start_file("sub/pic.webp", opts).unwrap();
        writer.write_all(b"webp").unwrap();
        writer.finish().unwrap();
        let extracted = expand_zip(&good).unwrap();
        assert!(extracted.path().join("sub/pic.webp").is_file());

        let bad = dir.path().join("bad.zip");
        let file = File::create(&bad).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        writer.start_file("../evil.png", opts).unwrap();
        writer.write_all(b"evil").unwrap();
        writer.finish().unwrap();
        assert_eq!(expand_zip(&bad).unwrap_err().code, ErrorCode::ZipPathUnsafe);
    }
}
