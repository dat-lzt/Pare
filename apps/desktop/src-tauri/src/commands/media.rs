use std::path::PathBuf;

use crate::domain::error::PareError;
use crate::domain::types::PreviewImage;
use crate::services::preview_service;

#[tauri::command]
pub fn read_preview(path: String) -> Result<PreviewImage, PareError> {
    preview_service::read_preview(&PathBuf::from(path.trim()))
}

#[tauri::command]
pub fn read_thumbnail(path: String) -> Result<PreviewImage, PareError> {
    preview_service::read_thumbnail(&PathBuf::from(path.trim()))
}
