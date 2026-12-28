use std::path::Path;

use crate::domain::error::{ErrorCode, PareError};

pub fn move_to_trash(path: &Path) -> Result<(), PareError> {
    move_to_trash_impl(path)
}

#[cfg(target_os = "macos")]
fn move_to_trash_impl(path: &Path) -> Result<(), PareError> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};

    let ns_path = NSString::from_str(&path.to_string_lossy());
    let url = NSURL::fileURLWithPath(&ns_path);
    let manager = NSFileManager::defaultManager();
    manager
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|err| {
            PareError::new(ErrorCode::TrashFailed)
                .with_detail(err.localizedDescription().to_string())
        })
}

#[cfg(windows)]
fn move_to_trash_impl(path: &Path) -> Result<(), PareError> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[repr(C)]
    struct ShFileOpStructW {
        hwnd: *mut c_void,
        w_func: u32,
        p_from: *const u16,
        p_to: *const u16,
        f_flags: u16,
        f_any_operations_aborted: i32,
        h_name_mappings: *mut c_void,
        lpsz_progress_title: *const u16,
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHFileOperationW(lp_file_op: *mut ShFileOpStructW) -> i32;
    }

    const FO_DELETE: u32 = 3;
    const FOF_SILENT: u16 = 0x0004;
    const FOF_NOCONFIRMATION: u16 = 0x0010;
    const FOF_ALLOWUNDO: u16 = 0x0040;
    const FOF_NOERRORUI: u16 = 0x0400;

    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    wide.push(0);

    let mut op = ShFileOpStructW {
        hwnd: std::ptr::null_mut(),
        w_func: FO_DELETE,
        p_from: wide.as_ptr(),
        p_to: std::ptr::null(),
        f_flags: FOF_SILENT | FOF_NOCONFIRMATION | FOF_ALLOWUNDO | FOF_NOERRORUI,
        f_any_operations_aborted: 0,
        h_name_mappings: std::ptr::null_mut(),
        lpsz_progress_title: std::ptr::null(),
    };
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc != 0 || op.f_any_operations_aborted != 0 {
        return Err(
            PareError::new(ErrorCode::TrashFailed).with_detail(format!("SHFileOperationW={rc}"))
        );
    }
    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn move_to_trash_impl(path: &Path) -> Result<(), PareError> {
    use std::process::Command;

    for (cmd, args) in [
        ("gio", vec!["trash".to_string(), "--".to_string(), path.to_string_lossy().to_string()]),
        ("trash-put", vec!["--".to_string(), path.to_string_lossy().to_string()]),
    ] {
        if let Ok(output) = Command::new(cmd).args(&args).output() {
            if output.status.success() {
                return Ok(());
            }
        }
    }
    Err(PareError::new(ErrorCode::TrashFailed).with_detail("no system trash command available"))
}
