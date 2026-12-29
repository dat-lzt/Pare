use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::types::{TrashFailure, TrashResult, ZipEntry};
use crate::infra::fs_safe::{atomic_write_from_file, map_io_error};
use crate::infra::trash::move_to_trash;
use crate::infra::zip_io::create_zip;

pub fn save_copy(source: &Path, dest: &Path) -> Result<(), PareError> {
    if !source.is_file() {
        return Err(PareError::new(ErrorCode::FileNotFound));
    }
    atomic_write_from_file(source, dest)
}

pub fn export_zip(dest: &Path, files: &[ZipEntry]) -> Result<(), PareError> {
    create_zip(dest, files)
}

enum TrashTarget {
    Valid(PathBuf),
    Missing,
}

fn validate_trash_target(root_canon: &Path, raw_target: &Path) -> Result<TrashTarget, PareError> {
    let meta = match fs::symlink_metadata(raw_target) {
        Ok(m) => m,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(TrashTarget::Missing),
        Err(err) => return Err(map_io_error(err, ErrorCode::TrashFailed)),
    };
    if meta.file_type().is_symlink() {
        return Err(PareError::new(ErrorCode::OutputPathEscape));
    }
    if !meta.is_file() {
        return Err(PareError::new(ErrorCode::InvalidPath));
    }
    let target_canon = fs::canonicalize(raw_target)
        .map_err(|err| map_io_error(err, ErrorCode::OutputPathEscape))?;
    let rel = target_canon
        .strip_prefix(root_canon)
        .map_err(|_| PareError::new(ErrorCode::OutputPathEscape))?;
    if rel.as_os_str().is_empty() {
        return Err(PareError::new(ErrorCode::InvalidPath));
    }
    let mut cursor = root_canon.to_path_buf();
    for component in rel.components() {
        if let Component::Normal(part) = component {
            cursor.push(part);
            let step_meta = fs::symlink_metadata(&cursor)
                .map_err(|err| map_io_error(err, ErrorCode::OutputPathEscape))?;
            if step_meta.file_type().is_symlink() {
                return Err(PareError::new(ErrorCode::OutputPathEscape));
            }
        }
    }
    Ok(TrashTarget::Valid(target_canon))
}

pub fn trash_outputs(output_root: &Path, paths: &[String]) -> Result<TrashResult, PareError> {
    trash_outputs_with(output_root, paths, move_to_trash)
}

fn trash_outputs_with<F>(
    output_root: &Path,
    paths: &[String],
    mut trash_fn: F,
) -> Result<TrashResult, PareError>
where
    F: FnMut(&Path) -> Result<(), PareError>,
{
    if output_root.as_os_str().is_empty() {
        return Err(PareError::new(ErrorCode::OutputDirEmpty));
    }
    let root_canon = fs::canonicalize(output_root)
        .map_err(|err| map_io_error(err, ErrorCode::InvalidPath))?;
    if !root_canon.is_dir() {
        return Err(PareError::new(ErrorCode::InvalidPath));
    }

    let mut result = TrashResult {
        trashed: Vec::new(),
        missing: Vec::new(),
        failed: Vec::new(),
    };
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            result.failed.push(TrashFailure {
                path: raw.clone(),
                error: PareError::new(ErrorCode::InvalidPath),
            });
            continue;
        }
        let target = Path::new(trimmed);
        match validate_trash_target(&root_canon, target) {
            Ok(TrashTarget::Missing) => result.missing.push(trimmed.to_string()),
            Ok(TrashTarget::Valid(canon)) => match trash_fn(&canon) {
                Ok(()) => result.trashed.push(trimmed.to_string()),
                Err(error) => result.failed.push(TrashFailure {
                    path: trimmed.to_string(),
                    error,
                }),
            },
            Err(error) => result.failed.push(TrashFailure {
                path: trimmed.to_string(),
                error,
            }),
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::fs_safe::TempDir;

    #[test]
    fn trash_outputs_guards_root_symlinks_and_missing() {
        let base = TempDir::new("trash-guard").unwrap();
        let out = base.path().join("out");
        let outside = base.path().join("outside");
        fs::create_dir_all(&out).unwrap();
        fs::create_dir_all(&outside).unwrap();

        let inside_file = out.join("ok.webp");
        let outside_file = outside.join("orig.png");
        let missing_file = out.join("gone.webp");
        fs::write(&inside_file, b"ok").unwrap();
        fs::write(&outside_file, b"orig").unwrap();

        let mut called = Vec::new();
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut inputs = vec![
            inside_file.to_string_lossy().to_string(),
            outside_file.to_string_lossy().to_string(),
            missing_file.to_string_lossy().to_string(),
            out.to_string_lossy().to_string(),
        ];

        #[cfg(unix)]
        let link = {
            let l = out.join("link.webp");
            std::os::unix::fs::symlink(&outside_file, &l).unwrap();
            inputs.push(l.to_string_lossy().to_string());
            l
        };

        let res = trash_outputs_with(&out, &inputs, |p| {
            called.push(p.to_path_buf());
            Ok(())
        })
        .unwrap();

        assert_eq!(res.trashed.len(), 1);
        assert_eq!(res.missing.len(), 1);
        assert!(res.failed.iter().any(|f| f.path == outside_file.to_string_lossy() && f.error.code == ErrorCode::OutputPathEscape));
        assert!(res.failed.iter().any(|f| f.path == out.to_string_lossy() && f.error.code == ErrorCode::InvalidPath));
        #[cfg(unix)]
        assert!(res.failed.iter().any(|f| f.path == link.to_string_lossy() && f.error.code == ErrorCode::OutputPathEscape));
        assert_eq!(called.len(), 1);
        assert!(outside_file.is_file());
    }

    #[test]
    fn save_copy_and_export_zip_deduplicate_entries() {
        let base = TempDir::new("export-it").unwrap();
        let src1 = base.path().join("a.png");
        let src2 = base.path().join("b.png");
        fs::write(&src1, b"alpha").unwrap();
        fs::write(&src2, b"beta").unwrap();

        let missing = base.path().join("missing.png");
        assert_eq!(save_copy(&missing, &base.path().join("out.png")).unwrap_err().code, ErrorCode::FileNotFound);

        let copied = base.path().join("sub/copy.png");
        save_copy(&src1, &copied).unwrap();
        assert_eq!(fs::read(&copied).unwrap(), b"alpha");

        let zip_dest = base.path().join("Pare.zip");
        export_zip(
            &zip_dest,
            &[
                ZipEntry { path: src1.to_string_lossy().to_string(), name: "dir/dup.png".to_string() },
                ZipEntry { path: src2.to_string_lossy().to_string(), name: "dir/dup.png".to_string() },
            ],
        )
        .unwrap();

        let f = fs::File::open(&zip_dest).unwrap();
        let mut archive = zip::ZipArchive::new(f).unwrap();
        assert_eq!(archive.len(), 2);
        let mut names = Vec::new();
        for i in 0..archive.len() {
            names.push(archive.by_index(i).unwrap().name().to_string());
        }
        names.sort();
        assert_eq!(names, vec!["dir/dup-2.png", "dir/dup.png"]);
    }
}
