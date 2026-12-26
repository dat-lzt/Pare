use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::types::Preset;
use crate::infra::engines::EngineSet;
use crate::infra::process::{run_tool, ToolRun};

pub fn encode_static_webp(
    engines: &EngineSet,
    src: &Path,
    dest: &Path,
    preset: Preset,
    quality_override: Option<u8>,
    cancel: &AtomicBool,
    timeout: Duration,
) -> ToolRun {
    let bin = match engines.require("cwebp") {
        Ok(b) => b,
        Err(err) => return ToolRun::Failed(err),
    };
    let mut args = if preset == Preset::Lossless {
        vec!["-lossless".into(), "-z".into(), "9".into()]
    } else if let Some(q) = quality_override {
        vec![
            "-q".into(),
            q.clamp(1, 100).to_string(),
            "-m".into(),
            "6".into(),
            "-sharp_yuv".into(),
        ]
    } else {
        match preset {
            Preset::Photo => vec![
                "-q".into(),
                "85".into(),
                "-m".into(),
                "6".into(),
                "-sharp_yuv".into(),
            ],
            Preset::Ui => vec!["-near_lossless".into(), "60".into(), "-m".into(), "6".into()],
            Preset::Lossless => vec!["-lossless".into(), "-z".into(), "9".into()],
        }
    };
    args.extend([
        "-metadata".into(),
        "icc".into(),
        "-alpha_q".into(),
        "100".into(),
        src.to_string_lossy().to_string(),
        "-o".into(),
        dest.to_string_lossy().to_string(),
    ]);
    let res = run_tool("cwebp", &bin, &args, cancel, timeout, false);
    if matches!(res, ToolRun::Ok { .. }) && !dest.is_file() {
        return ToolRun::Failed(
            PareError::new(ErrorCode::EncodeInvalidOutput).with_engine("cwebp"),
        );
    }
    res
}

pub fn encode_gif_to_webp(
    engines: &EngineSet,
    src: &Path,
    dest: &Path,
    preset: Preset,
    quality_override: Option<u8>,
    cancel: &AtomicBool,
    timeout: Duration,
) -> ToolRun {
    let bin = match engines.require("gif2webp") {
        Ok(b) => b,
        Err(err) => return ToolRun::Failed(err),
    };
    let mut args = Vec::new();
    if preset == Preset::Lossless {
        args.push("-lossless".into());
    } else if let Some(q) = quality_override {
        args.extend([
            "-lossy".into(),
            "-q".into(),
            q.clamp(1, 100).to_string(),
            "-m".into(),
            "6".into(),
        ]);
    } else {
        match preset {
            Preset::Photo => args.extend([
                "-lossy".into(),
                "-q".into(),
                "85".into(),
                "-m".into(),
                "6".into(),
            ]),
            Preset::Ui | Preset::Lossless => args.push("-lossless".into()),
        }
    }
    args.extend([
        "-metadata".into(),
        "icc".into(),
        src.to_string_lossy().to_string(),
        "-o".into(),
        dest.to_string_lossy().to_string(),
    ]);
    let res = run_tool("gif2webp", &bin, &args, cancel, timeout, false);
    if matches!(res, ToolRun::Ok { .. }) && !dest.is_file() {
        return ToolRun::Failed(
            PareError::new(ErrorCode::EncodeInvalidOutput).with_engine("gif2webp"),
        );
    }
    res
}
