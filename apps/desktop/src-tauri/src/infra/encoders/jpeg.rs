use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::settings::FlipConfig;
use crate::infra::engines::EngineSet;
use crate::infra::fs_safe::map_io_error;
use crate::infra::process::{run_tool, ToolRun};

pub fn run_jpegtran(
    engines: &EngineSet,
    src: &Path,
    dest: &Path,
    cancel: &AtomicBool,
    timeout: Duration,
) -> ToolRun {
    run_jpegtran_with_flip(engines, src, dest, FlipConfig::default(), cancel, timeout)
}

pub fn run_jpegtran_with_flip(
    engines: &EngineSet,
    src: &Path,
    dest: &Path,
    flip: FlipConfig,
    cancel: &AtomicBool,
    timeout: Duration,
) -> ToolRun {
    let bin = match engines.require("jpegtran") {
        Ok(b) => b,
        Err(err) => return ToolRun::Failed(err),
    };
    let mut args = vec![
        "-copy".into(),
        "none".into(),
        "-optimize".into(),
        "-progressive".into(),
    ];
    if flip.horizontal && flip.vertical {
        args.extend(["-rotate".into(), "180".into()]);
    } else if flip.horizontal {
        args.extend(["-flip".into(), "horizontal".into()]);
    } else if flip.vertical {
        args.extend(["-flip".into(), "vertical".into()]);
    }
    args.extend([
        "-outfile".into(),
        dest.to_string_lossy().to_string(),
        src.to_string_lossy().to_string(),
    ]);
    let res = run_tool("jpegtran", &bin, &args, cancel, timeout, false);
    if matches!(res, ToolRun::Ok { .. }) && !dest.is_file() {
        return ToolRun::Failed(
            PareError::new(ErrorCode::EncodeInvalidOutput).with_engine("jpegtran"),
        );
    }
    res
}

pub fn run_jpegoptim(
    engines: &EngineSet,
    src: &Path,
    dest: &Path,
    max_quality: u8,
    cancel: &AtomicBool,
    timeout: Duration,
) -> ToolRun {
    let bin = match engines.require("jpegoptim") {
        Ok(b) => b,
        Err(err) => return ToolRun::Failed(err),
    };
    if let Err(err) = fs::copy(src, dest) {
        return ToolRun::Failed(map_io_error(err, ErrorCode::TempDirFailed));
    }
    let args = vec![
        "--strip-all".into(),
        format!("--max={}", max_quality.clamp(1, 100)),
        dest.to_string_lossy().to_string(),
    ];
    let res = run_tool("jpegoptim", &bin, &args, cancel, timeout, false);
    if matches!(res, ToolRun::Ok { .. }) && !dest.is_file() {
        return ToolRun::Failed(
            PareError::new(ErrorCode::EncodeInvalidOutput).with_engine("jpegoptim"),
        );
    }
    res
}

pub fn encode_with_cjpeg(
    engines: &EngineSet,
    ppm_path: &Path,
    dest: &Path,
    quality: u8,
    cancel: &AtomicBool,
    timeout: Duration,
) -> ToolRun {
    let bin = match engines.require("cjpeg") {
        Ok(b) => b,
        Err(err) => return ToolRun::Failed(err),
    };
    let args = vec![
        "-quality".into(),
        quality.clamp(1, 100).to_string(),
        "-progressive".into(),
        "-optimize".into(),
        ppm_path.to_string_lossy().to_string(),
    ];
    match run_tool("cjpeg", &bin, &args, cancel, timeout, true) {
        ToolRun::Ok { stdout } => {
            if stdout.len() < 2 || stdout[0] != 0xFF || stdout[1] != 0xD8 {
                return ToolRun::Failed(
                    PareError::new(ErrorCode::EncodeInvalidOutput).with_engine("cjpeg"),
                );
            }
            if let Err(err) = fs::write(dest, stdout) {
                return ToolRun::Failed(map_io_error(err, ErrorCode::IoError));
            }
            ToolRun::Ok { stdout: Vec::new() }
        }
        other => other,
    }
}
