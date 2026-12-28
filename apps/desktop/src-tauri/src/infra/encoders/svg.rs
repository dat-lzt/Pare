use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::domain::error::{ErrorCode, PareError};
use crate::infra::engines::EngineSet;
use crate::infra::process::{run_tool_outcome, ToolOutcome, ToolRun};

pub fn run_svgcleaner(
    engines: &EngineSet,
    src: &Path,
    dest: &Path,
    cancel: &AtomicBool,
    timeout: Duration,
) -> ToolRun {
    let bin = match engines.require("svgcleaner") {
        Ok(b) => b,
        Err(err) => return ToolRun::Failed(err),
    };
    let args = vec![
        src.to_string_lossy().to_string(),
        dest.to_string_lossy().to_string(),
    ];
    match run_tool_outcome("svgcleaner", &bin, &args, cancel, timeout, false) {
        ToolOutcome::Exited {
            code,
            success,
            stderr,
            ..
        } => {
            if success {
                if dest.is_file() {
                    ToolRun::Ok { stdout: Vec::new() }
                } else if stderr.to_ascii_lowercase().contains("bigger than original") {
                    ToolRun::Skipped
                } else {
                    ToolRun::Failed(
                        PareError::new(ErrorCode::EncodeInvalidOutput).with_engine("svgcleaner"),
                    )
                }
            } else {
                let detail = if stderr.is_empty() {
                    format!("exit code {}", code.unwrap_or(-1))
                } else {
                    stderr
                };
                ToolRun::Failed(
                    PareError::new(ErrorCode::EngineFailed)
                        .with_engine("svgcleaner")
                        .with_detail(detail),
                )
            }
        }
        ToolOutcome::Failed(err) => ToolRun::Failed(err),
        ToolOutcome::TimedOut(err) => ToolRun::TimedOut(err),
        ToolOutcome::Cancelled => ToolRun::Cancelled,
    }
}
