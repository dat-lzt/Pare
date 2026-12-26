use std::sync::Arc;

use tauri::Manager;

use crate::domain::error::PareError;
use crate::domain::types::{BatchRequest, JobRequest};
use crate::services::batch_service::BatchService;

#[tauri::command]
pub fn start_batch(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<BatchService>>,
    request: BatchRequest,
) -> Result<u64, PareError> {
    let log_path = if request.settings.debug_log {
        Some(
            app.path()
                .app_data_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."))
                .join("pare.log"),
        )
    } else {
        None
    };
    state.start_batch(app, request, log_path)
}

#[tauri::command]
pub fn enqueue_jobs(
    state: tauri::State<'_, Arc<BatchService>>,
    batch_id: u64,
    jobs: Vec<JobRequest>,
) -> Result<(), PareError> {
    state.enqueue(batch_id, jobs)
}

#[tauri::command]
pub fn retry_jobs(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<BatchService>>,
    request: BatchRequest,
) -> Result<u64, PareError> {
    start_batch(app, state, request)
}

#[tauri::command]
pub fn cancel_batch(state: tauri::State<'_, Arc<BatchService>>, batch_id: Option<u64>) {
    state.cancel(batch_id);
}

#[tauri::command]
pub fn remove_waiting(state: tauri::State<'_, Arc<BatchService>>, batch_id: u64, id: String) {
    state.remove_waiting(batch_id, &id);
}
