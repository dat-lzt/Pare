use std::path::PathBuf;

use tauri::Manager;

use crate::domain::error::PareError;
use crate::domain::settings::SettingsV2;
use crate::domain::types::EngineInfo;
use crate::infra::engines::EngineSet;
use crate::infra::settings_store;

fn settings_path(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("settings.json")
}

#[tauri::command]
pub fn load_settings(app: tauri::AppHandle) -> SettingsV2 {
    settings_store::load(&settings_path(&app))
}

#[tauri::command]
pub fn save_settings(app: tauri::AppHandle, settings: SettingsV2) -> Result<(), PareError> {
    settings_store::save(&settings_path(&app), &settings)
}

#[tauri::command]
pub fn engine_status() -> Vec<EngineInfo> {
    EngineSet.status()
}
