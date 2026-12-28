use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::quality::pngquant_range;
use crate::infra::engines::EngineSet;
use crate::infra::process::{run_tool, run_tool_outcome, ToolOutcome, ToolRun};

pub fn run_oxipng(
    engines: &EngineSet,
    src: &Path,
    dest: &Path,
    cancel: &AtomicBool,
    timeout: Duration,
) -> ToolRun {
    let bin = match engines.require("oxipng") {
        Ok(b) => b,
        Err(err) => return ToolRun::Failed(err),
    };
    let args = vec![
        "-o".into(),
        "4".into(),
        "--strip".into(),
        "safe".into(),
        "--out".into(),
        dest.to_string_lossy().to_string(),
        src.to_string_lossy().to_string(),
    ];
    let res = run_tool("oxipng", &bin, &args, cancel, timeout, false);
    if matches!(res, ToolRun::Ok { .. }) && !dest.is_file() {
        return ToolRun::Failed(
            PareError::new(ErrorCode::EncodeInvalidOutput).with_engine("oxipng"),
        );
    }
    res
}

pub fn run_pngquant(
    engines: &EngineSet,
    src: &Path,
    dest: &Path,
    quality: u8,
    cancel: &AtomicBool,
    timeout: Duration,
) -> ToolRun {
    let bin = match engines.require("pngquant") {
        Ok(b) => b,
        Err(err) => return ToolRun::Failed(err),
    };
    let (min_q, max_q) = pngquant_range(quality);
    let args = vec![
        format!("--quality={min_q}-{max_q}"),
        "--skip-if-larger".into(),
        "--force".into(),
        "--output".into(),
        dest.to_string_lossy().to_string(),
        src.to_string_lossy().to_string(),
    ];
    match run_tool_outcome("pngquant", &bin, &args, cancel, timeout, false) {
        ToolOutcome::Exited {
            code,
            success,
            stderr,
            ..
        } => {
            if success {
                if dest.is_file() {
                    ToolRun::Ok { stdout: Vec::new() }
                } else {
                    ToolRun::Skipped
                }
            } else if matches!(code, Some(98) | Some(99)) {
                ToolRun::Skipped
            } else {
                let detail = if stderr.is_empty() {
                    format!("exit code {}", code.unwrap_or(-1))
                } else {
                    stderr
                };
                ToolRun::Failed(
                    PareError::new(ErrorCode::EngineFailed)
                        .with_engine("pngquant")
                        .with_detail(detail),
                )
            }
        }
        ToolOutcome::Failed(err) => ToolRun::Failed(err),
        ToolOutcome::TimedOut(err) => ToolRun::TimedOut(err),
        ToolOutcome::Cancelled => ToolRun::Cancelled,
    }
}

pub fn run_zopflipng(
    engines: &EngineSet,
    src: &Path,
    dest: &Path,
    cancel: &AtomicBool,
    timeout: Duration,
) -> ToolRun {
    let bin = match engines.require("zopflipng") {
        Ok(b) => b,
        Err(err) => return ToolRun::Failed(err),
    };
    let args = vec![
        "-y".into(),
        src.to_string_lossy().to_string(),
        dest.to_string_lossy().to_string(),
    ];
    let res = run_tool("zopflipng", &bin, &args, cancel, timeout, false);
    if matches!(res, ToolRun::Ok { .. }) && !dest.is_file() {
        return ToolRun::Failed(
            PareError::new(ErrorCode::EncodeInvalidOutput).with_engine("zopflipng"),
        );
    }
    res
}
