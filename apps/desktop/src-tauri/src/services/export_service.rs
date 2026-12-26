use std::path::Path;

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::types::ZipEntry;
use crate::infra::fs_safe::atomic_write_from_file;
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
