use std::fs;
use std::path::Path;

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::settings::SettingsV2;
use crate::infra::fs_safe::atomic_write_bytes;

pub fn load(path: &Path) -> SettingsV2 {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<SettingsV2>(&text).ok())
        .unwrap_or_default()
        .normalized()
}

pub fn save(path: &Path, settings: &SettingsV2) -> Result<(), PareError> {
    let normalized = settings.clone().normalized();
    let json = serde_json::to_vec_pretty(&normalized)
        .map_err(|err| PareError::new(ErrorCode::IoError).with_detail(err.to_string()))?;
    atomic_write_bytes(&json, path)
}
