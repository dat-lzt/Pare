use std::path::PathBuf;
use std::sync::Arc;

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::path_rules::output_nested_in_input;
use crate::domain::types::{InspectResult, TrashResult, ZipEntry};
use crate::infra::fs_safe::ensure_within_output_root;
use crate::services::export_service;
use crate::services::inspect_service::{default_output_dir, InspectService};

#[tauri::command]
pub fn default_output() -> String {
    default_output_dir().to_string_lossy().to_string()
}

#[tauri::command]
pub fn inspect(
    state: tauri::State<'_, Arc<InspectService>>,
    paths: Vec<String>,
) -> InspectResult {
    state.inspect_paths(&paths)
}

#[tauri::command]
pub fn validate_output(output: String, roots: Vec<String>) -> Result<(), PareError> {
    let trimmed = output.trim();
    if trimmed.is_empty() {
        return Err(PareError::new(ErrorCode::OutputDirEmpty));
    }
    let path = PathBuf::from(trimmed);
    if output_nested_in_input(&path, &roots) {
        return Err(PareError::new(ErrorCode::OutputNestedInInput));
    }
    if path.exists() {
        ensure_within_output_root(&path, &path)?;
    }
    Ok(())
}

#[tauri::command]
pub fn open_output(path: String) -> Result<(), PareError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(PareError::new(ErrorCode::OutputDirEmpty));
    }
    let dir = PathBuf::from(trimmed);
    std::fs::create_dir_all(&dir).map_err(|_| PareError::new(ErrorCode::PermissionDenied))?;
    tauri_plugin_opener::open_path(dir, None::<&str>)
        .map_err(|err| PareError::new(ErrorCode::OpenPathFailed).with_detail(err.to_string()))
}

#[tauri::command]
pub fn reveal_path(path: String) -> Result<(), PareError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(PareError::new(ErrorCode::InvalidPath));
    }
    let target = PathBuf::from(trimmed);
    if !target.exists() {
        return Err(PareError::new(ErrorCode::FileNotFound));
    }
    tauri_plugin_opener::reveal_item_in_dir(target)
        .map_err(|err| PareError::new(ErrorCode::OpenPathFailed).with_detail(err.to_string()))
}

#[tauri::command]
pub fn save_copy(source: String, dest: String) -> Result<(), PareError> {
    let src = PathBuf::from(source.trim());
    let dst = PathBuf::from(dest.trim());
    export_service::save_copy(&src, &dst)
}

#[tauri::command]
pub fn export_zip(dest: String, files: Vec<ZipEntry>) -> Result<(), PareError> {
    let dst = PathBuf::from(dest.trim());
    export_service::export_zip(&dst, &files)
}

#[tauri::command]
pub fn cleanup_zip_sessions(
    state: tauri::State<'_, Arc<InspectService>>,
    session_ids: Vec<String>,
) {
    state.cleanup_sessions(&session_ids);
}

#[tauri::command]
pub fn trash_outputs(output_dir: String, paths: Vec<String>) -> Result<TrashResult, PareError> {
    let trimmed = output_dir.trim();
    if trimmed.is_empty() {
        return Err(PareError::new(ErrorCode::OutputDirEmpty));
    }
    export_service::trash_outputs(&PathBuf::from(trimmed), &paths)
}
