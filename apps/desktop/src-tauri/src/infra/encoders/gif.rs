use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::quality::gifsicle_lossy_level;
use crate::domain::settings::FlipConfig;
use crate::infra::engines::EngineSet;
use crate::infra::process::{run_tool, ToolRun};

#[allow(clippy::too_many_arguments)]
pub fn run_gifsicle(
    engines: &EngineSet,
    src: &Path,
    dest: &Path,
    lossy_quality: Option<u8>,
    target_size: Option<(u32, u32)>,
    flip: FlipConfig,
    cancel: &AtomicBool,
    timeout: Duration,
) -> ToolRun {
    let bin = match engines.require("gifsicle") {
        Ok(b) => b,
        Err(err) => return ToolRun::Failed(err),
    };
    let mut args = vec!["-O3".into()];
    if flip.horizontal {
        args.push("--flip-horizontal".into());
    }
    if flip.vertical {
        args.push("--flip-vertical".into());
    }
    if let Some((w, h)) = target_size {
        args.push("--resize-fit".into());
        args.push(format!("{w}x{h}"));
    }
    if let Some(q) = lossy_quality {
        let level = gifsicle_lossy_level(q);
        if level > 0 {
            args.push(format!("--lossy={level}"));
        }
    }
    args.push(src.to_string_lossy().to_string());
    args.push("-o".into());
    args.push(dest.to_string_lossy().to_string());
    let res = run_tool("gifsicle", &bin, &args, cancel, timeout, false);
    if matches!(res, ToolRun::Ok { .. }) && !dest.is_file() {
        return ToolRun::Failed(
            PareError::new(ErrorCode::EncodeInvalidOutput).with_engine("gifsicle"),
        );
    }
    res
}
