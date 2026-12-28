use std::sync::Arc;

use tauri::RunEvent;

use crate::services::batch_service::BatchService;
use crate::services::inspect_service::InspectService;

mod commands;
mod domain;
mod infra;
mod services;

#[cfg(target_os = "macos")]
fn set_dock_icon() {
    let path = std::env::temp_dir().join("pare-dock-icon.png");
    if std::fs::write(&path, include_bytes!("../icons/icon.png")).is_err() {
        return;
    }
    let Some(marker) = objc2::MainThreadMarker::new() else {
        return;
    };
    use objc2::AnyThread;
    let ns_path = objc2_foundation::NSString::from_str(&path.to_string_lossy());
    let Some(image) = objc2_app_kit::NSImage::initWithContentsOfFile(
        objc2_app_kit::NSImage::alloc(),
        &ns_path,
    ) else {
        return;
    };
    // Ensure dev binary displays the app icon in the Dock.
    unsafe {
        objc2_app_kit::NSApplication::sharedApplication(marker).setApplicationIconImage(Some(&image));
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let batch_service = Arc::new(BatchService::new());
    let inspect_service = Arc::new(InspectService::new());
    let inspect_for_exit = inspect_service.clone();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(batch_service)
        .manage(inspect_service)
        .setup(|_app| {
            #[cfg(target_os = "macos")]
            set_dock_icon();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::files::default_output,
            commands::files::inspect,
            commands::files::validate_output,
            commands::system::load_settings,
            commands::system::save_settings,
            commands::system::engine_status,
            commands::batch::start_batch,
            commands::batch::enqueue_jobs,
            commands::batch::retry_jobs,
            commands::batch::cancel_batch,
            commands::batch::remove_waiting,
            commands::files::open_output,
            commands::files::reveal_path,
            commands::files::save_copy,
            commands::files::export_zip,
            commands::media::read_preview,
            commands::media::read_thumbnail,
            commands::files::cleanup_zip_sessions,
            commands::files::trash_outputs,
        ])
        .build(tauri::generate_context!())
        .expect("Failed to build Pare application");

    app.run(move |_app_handle, event| {
        if matches!(event, RunEvent::Exit) {
            inspect_for_exit.cleanup_all();
        }
    });
}
