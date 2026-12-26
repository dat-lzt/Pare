use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::domain::error::{ErrorCode, PareError};
use crate::infra::engines::EngineSet;
use crate::infra::process::{run_tool, ToolRun};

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
    let res = run_tool("svgcleaner", &bin, &args, cancel, timeout, false);
    if matches!(res, ToolRun::Ok { .. }) && !dest.is_file() {
        return ToolRun::Failed(
            PareError::new(ErrorCode::EncodeInvalidOutput).with_engine("svgcleaner"),
        );
    }
    res
}
