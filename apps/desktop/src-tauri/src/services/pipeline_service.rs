use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::path_rules::delta_ratio;
use crate::domain::planner::{decide, Plan};
use crate::domain::quality::{
    effective_jpeg_quality, effective_lossy_quality, effective_webp_quality,
};
use crate::domain::settings::SettingsV2;
use crate::domain::smart::resolve_settings;
use crate::domain::types::{FileStatus, JobRequest, Kind, OutputFormat, Preset, WarningCode};
use crate::infra::encoders::{gif, jpeg, png, svg, webp};
use crate::infra::engines::EngineSet;
use crate::infra::fs_safe::{publish_atomic, TempDir};
use crate::infra::probe::probe_file;
use crate::infra::process::ToolRun;
use crate::infra::raster::{
    apply_flip, flip_svg_vector, open_bitmap, orientation_to_jpegtran_args, rasterize_svg,
    read_orientation, resize_if_needed, write_ppm,
};

pub struct ProcessOutcome {
    pub status: FileStatus,
    pub output_bytes: Option<u64>,
    pub output_width: Option<u32>,
    pub output_height: Option<u32>,
    pub delta_ratio: Option<f64>,
    pub engine: Option<String>,
    pub warning_code: Option<WarningCode>,
    pub error: Option<PareError>,
    pub output_path: Option<String>,
    pub elapsed_ms: u64,
}

pub fn process_job(
    engines: &EngineSet,
    job: &JobRequest,
    settings: &SettingsV2,
    output_dir: &Path,
    cancel: &AtomicBool,
) -> ProcessOutcome {
    let started = Instant::now();
    if cancel.load(Ordering::Relaxed) {
        return cancelled(started);
    }

    let input = PathBuf::from(&job.input_path);
    if !input.is_file() {
        return failed(PareError::new(ErrorCode::FileNotFound), started);
    }

    let probed = probe_file(&input, job.kind);
    let width = job.width.or(probed.width);
    let height = job.height.or(probed.height);
    let animated = job.animated || probed.animated;
    let has_alpha = job.has_alpha || probed.has_alpha;
    let settings = resolve_settings(settings, job.kind, has_alpha, animated);
    let timeout = Duration::from_secs(settings.timeout_secs);

    match decide(job.kind, animated, width, height, &settings) {
        Plan::Unsupported => {
            let ext = input
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| format!(".{e}"))
                .unwrap_or_default();
            let mut out = failed(
                PareError::new(ErrorCode::UnsupportedFormat).with_detail(ext),
                started,
            );
            out.status = FileStatus::Unsupported;
            out
        }
        Plan::Fail(code) => failed(PareError::new(code), started),
        Plan::Passthrough(warning) => copy_original(
            &input,
            &job.relative_path,
            job.kind,
            job.input_bytes,
            width,
            height,
            output_dir,
            Some(warning),
            started,
        ),
        Plan::Optimize { kind, warning } => optimize(
            engines,
            &input,
            &job.relative_path,
            kind,
            job.input_bytes,
            width,
            height,
            &settings,
            output_dir,
            cancel,
            timeout,
            warning,
            started,
        ),
        Plan::Transcode {
            to,
            first_frame,
            target_size,
            warning,
        } => transcode(
            engines,
            &input,
            &job.relative_path,
            job.kind,
            animated,
            job.input_bytes,
            &settings,
            output_dir,
            to,
            first_frame,
            target_size,
            warning,
            cancel,
            timeout,
            started,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn optimize(
    engines: &EngineSet,
    input: &Path,
    relative: &str,
    kind: Kind,
    input_bytes: u64,
    width: Option<u32>,
    height: Option<u32>,
    settings: &SettingsV2,
    output_dir: &Path,
    cancel: &AtomicBool,
    timeout: Duration,
    warning: Option<WarningCode>,
    started: Instant,
) -> ProcessOutcome {
    let temp = match TempDir::new("opt") {
        Ok(t) => t,
        Err(err) => return failed(err, started),
    };
    let ext = input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or(kind.extension());
    let current = temp.path().join(format!("current.{ext}"));
    if fs::copy(input, &current).is_err() {
        return failed(PareError::new(ErrorCode::ImageUnreadable), started);
    }

    let steps = optimize_steps(kind, settings);
    if steps.is_empty() {
        drop(temp);
        return copy_original(
            input,
            relative,
            kind,
            input_bytes,
            width,
            height,
            output_dir,
            warning,
            started,
        );
    }

    let mut ran_any = false;
    let mut winning_engine: Option<String> = None;
    let mut last_error: Option<PareError> = None;
    let lossy_q = effective_lossy_quality(settings);
    let input_orient = if kind == Kind::Jpeg {
        read_orientation(input)
    } else {
        image::metadata::Orientation::NoTransforms
    };
    let mut orientation_baked = input_orient == image::metadata::Orientation::NoTransforms;

    for step in steps {
        if cancel.load(Ordering::Relaxed) {
            return cancelled(started);
        }
        let candidate = temp.path().join(format!("{step}.{ext}"));
        if step == "jpegtran" && !orientation_baked {
            let run = jpeg::run_jpegtran_transform(
                engines,
                &current,
                &candidate,
                orientation_to_jpegtran_args(input_orient),
                true,
                cancel,
                timeout,
            );
            match run {
                ToolRun::Cancelled => return cancelled(started),
                ToolRun::Ok { .. } => {
                    ran_any = true;
                    orientation_baked = true;
                    let _ = fs::copy(&candidate, &current);
                    if is_strictly_smaller(&candidate, input) {
                        winning_engine = Some("jpegtran".to_string());
                    }
                }
                ToolRun::Skipped => {
                    ran_any = true;
                }
                ToolRun::TimedOut(err) | ToolRun::Failed(err) => {
                    last_error = Some(err);
                    // Preserve original EXIF orientation if lossless transform is not MCU-perfect.
                    ran_any = true;
                }
            }
            continue;
        }
        if step == "jpegoptim" && !orientation_baked {
            // Do not strip EXIF orientation before pixels are rotated/flipped upright.
            ran_any = true;
            continue;
        }
        let run = match step {
            "jpegtran" => jpeg::run_jpegtran(engines, &current, &candidate, cancel, timeout),
            "jpegoptim" => {
                jpeg::run_jpegoptim(engines, &current, &candidate, lossy_q, cancel, timeout)
            }
            "oxipng" => png::run_oxipng(engines, &current, &candidate, cancel, timeout),
            "pngquant" => {
                png::run_pngquant(engines, &current, &candidate, lossy_q, cancel, timeout)
            }
            "zopflipng" => png::run_zopflipng(engines, &current, &candidate, cancel, timeout),
            "gifsicle" => gif::run_gifsicle(
                engines,
                &current,
                &candidate,
                if settings.lossy { Some(lossy_q) } else { None },
                None,
                settings.flip,
                cancel,
                timeout,
            ),
            "svgcleaner" => svg::run_svgcleaner(engines, &current, &candidate, cancel, timeout),
            "cwebp" => {
                let (webp_preset, webp_q) = if settings.lossy && settings.preset != Preset::Lossless {
                    (Preset::Photo, Some(lossy_q))
                } else {
                    (Preset::Lossless, None)
                };
                webp::encode_static_webp(
                    engines,
                    &current,
                    &candidate,
                    webp_preset,
                    webp_q,
                    cancel,
                    timeout,
                )
            }
            _ => continue,
        };
        match run {
            ToolRun::Cancelled => return cancelled(started),
            ToolRun::Skipped => {
                ran_any = true;
            }
            ToolRun::Ok { .. } => {
                ran_any = true;
                if is_strictly_smaller(&candidate, &current) {
                    let _ = fs::copy(&candidate, &current);
                    winning_engine = Some(step.to_string());
                }
            }
            ToolRun::TimedOut(err) | ToolRun::Failed(err) => {
                last_error = Some(err);
            }
        }
    }

    if !ran_any {
        return failed(
            last_error.unwrap_or_else(|| PareError::new(ErrorCode::ImageUnreadable)),
            started,
        );
    }

    let current_bytes = fs::metadata(&current)
        .map(|m| m.len())
        .unwrap_or(input_bytes);
    if current_bytes < input_bytes {
        let rel = target_relative(relative, OutputFormat::Original, kind);
        match publish_atomic(&current, output_dir, &rel) {
            Ok(dest) => {
                let bytes = fs::metadata(&dest).map(|m| m.len()).unwrap_or(current_bytes);
                ProcessOutcome {
                    status: FileStatus::Done,
                    output_bytes: Some(bytes),
                    output_width: width,
                    output_height: height,
                    delta_ratio: delta_ratio(input_bytes, bytes),
                    engine: winning_engine,
                    warning_code: warning,
                    error: None,
                    output_path: Some(dest.to_string_lossy().to_string()),
                    elapsed_ms: started.elapsed().as_millis() as u64,
                }
            }
            Err(err) => failed(err, started),
        }
    } else {
        drop(temp);
        copy_original(
            input,
            relative,
            kind,
            input_bytes,
            width,
            height,
            output_dir,
            warning,
            started,
        )
    }
}

fn optimize_steps(kind: Kind, settings: &SettingsV2) -> Vec<&'static str> {
    let mut steps = Vec::new();
    match kind {
        Kind::Jpeg => {
            if settings.engines.jpegtran {
                steps.push("jpegtran");
            }
            if settings.lossy && settings.engines.jpegoptim {
                steps.push("jpegoptim");
            }
        }
        Kind::Png => {
            if settings.engines.oxipng {
                steps.push("oxipng");
            }
            if settings.lossy && settings.engines.pngquant {
                steps.push("pngquant");
            }
            if settings.engines.zopflipng {
                steps.push("zopflipng");
            }
        }
        Kind::Gif => {
            if settings.engines.gifsicle {
                steps.push("gifsicle");
            }
        }
        Kind::Svg => {
            if settings.engines.svgcleaner {
                steps.push("svgcleaner");
            }
        }
        Kind::Webp => {
            steps.push("cwebp");
        }
        Kind::Other => {}
    }
    steps
}

#[allow(clippy::too_many_arguments)]
fn transcode(
    engines: &EngineSet,
    input: &Path,
    relative: &str,
    kind: Kind,
    animated: bool,
    input_bytes: u64,
    settings: &SettingsV2,
    output_dir: &Path,
    to: OutputFormat,
    first_frame: bool,
    target_size: Option<(u32, u32)>,
    warning: Option<WarningCode>,
    cancel: &AtomicBool,
    timeout: Duration,
    started: Instant,
) -> ProcessOutcome {
    let temp = match TempDir::new("tx") {
        Ok(t) => t,
        Err(err) => return failed(err, started),
    };

    let flip = settings.flip;

    // Original SVG mirror flip keeps lossless vector geometry.
    if to == OutputFormat::Original && kind == Kind::Svg {
        let flipped_svg = temp.path().join("flipped.svg");
        if let Err(err) = flip_svg_vector(input, &flipped_svg, flip) {
            return failed(err, started);
        }
        let cleaned_svg = temp.path().join("clean.svg");
        let final_svg = if settings.engines.svgcleaner && engines.find("svgcleaner").is_some() {
            match svg::run_svgcleaner(engines, &flipped_svg, &cleaned_svg, cancel, timeout) {
                ToolRun::Ok { .. } if is_strictly_smaller(&cleaned_svg, &flipped_svg) => cleaned_svg,
                ToolRun::Cancelled => return cancelled(started),
                _ => flipped_svg,
            }
        } else {
            flipped_svg
        };
        let svg_dims = probe_dims(&final_svg, Kind::Svg).or_else(|| probe_dims(input, kind));
        return publish_transcode(
            &final_svg,
            if flip.is_any() { "svg transform" } else { "svgcleaner" },
            relative,
            OutputFormat::Original,
            kind,
            input_bytes,
            output_dir,
            false,
            svg_dims,
            warning,
            started,
        );
    }

    // Lossless original JPEG mirror flip via jpegtran ONLY when upright (no EXIF rotation)
    // and mathematically MCU-perfect (-perfect prevents silent edge block shifting).
    if kind == Kind::Jpeg
        && to == OutputFormat::Jpeg
        && settings.output_format == OutputFormat::Original
        && target_size.is_none()
        && flip.is_any()
        && !settings.lossy
        && read_orientation(input) == image::metadata::Orientation::NoTransforms
        && settings.engines.jpegtran
        && engines.find("jpegtran").is_some()
    {
        let dest_tmp = temp.path().join("flipped.jpg");
        match jpeg::run_jpegtran_with_flip(engines, input, &dest_tmp, flip, cancel, timeout) {
            ToolRun::Ok { .. } => {
                let dims = probe_dims(&dest_tmp, Kind::Jpeg).or_else(|| probe_dims(input, kind));
                return publish_transcode(
                    &dest_tmp,
                    "jpegtran",
                    relative,
                    OutputFormat::Jpeg,
                    kind,
                    input_bytes,
                    output_dir,
                    false,
                    dims,
                    warning,
                    started,
                );
            }
            ToolRun::Cancelled => return cancelled(started),
            ToolRun::Skipped | ToolRun::TimedOut(_) | ToolRun::Failed(_) => {
                // Fall back to clean pixel flip + cjpeg when -perfect rejects odd MCU dimensions.
            }
        }
    }

    // Animated GIF kept in original format with resize and/or flip uses gifsicle directly.
    if to == OutputFormat::Original && kind == Kind::Gif {
        let dest_tmp = temp.path().join("out.gif");
        let lossy_q = if settings.lossy && settings.preset != Preset::Lossless {
            Some(effective_lossy_quality(settings))
        } else {
            None
        };
        let res = gif::run_gifsicle(engines, input, &dest_tmp, lossy_q, target_size, flip, cancel, timeout);
        let dims = if matches!(res, ToolRun::Ok { .. }) {
            probe_dims(&dest_tmp, Kind::Gif).or(target_size)
        } else {
            target_size
        };
        return finish_transcode(
            res,
            "gifsicle",
            &dest_tmp,
            relative,
            OutputFormat::Original,
            kind,
            input_bytes,
            output_dir,
            false,
            dims,
            warning,
            started,
        );
    }

    // Animated GIF -> animated WebP (optionally resized/flipped via lossless gifsicle first).
    if to == OutputFormat::Webp && kind == Kind::Gif && animated {
        let src_for_webp = if target_size.is_some() || flip.is_any() {
            let resized_gif = temp.path().join("resized.gif");
            match gif::run_gifsicle(
                engines,
                input,
                &resized_gif,
                None,
                target_size,
                flip,
                cancel,
                timeout,
            ) {
                ToolRun::Ok { .. } => resized_gif,
                ToolRun::Cancelled => return cancelled(started),
                ToolRun::Skipped | ToolRun::TimedOut(_) | ToolRun::Failed(_) => {
                    return failed(PareError::new(ErrorCode::EncodeInvalidOutput).with_engine("gifsicle"), started)
                }
            }
        } else {
            input.to_path_buf()
        };
        let dest_tmp = temp.path().join("out.webp");
        let res = webp::encode_gif_to_webp(
            engines,
            &src_for_webp,
            &dest_tmp,
            settings.preset,
            effective_webp_quality(settings),
            cancel,
            timeout,
        );
        let dims = if matches!(res, ToolRun::Ok { .. }) {
            probe_dims(&dest_tmp, Kind::Webp).or(target_size)
        } else {
            target_size
        };
        return finish_transcode(
            res,
            "gif2webp",
            &dest_tmp,
            relative,
            OutputFormat::Webp,
            kind,
            input_bytes,
            output_dir,
            false,
            dims,
            warning,
            started,
        );
    }

    // Prepare single raster source (for SVG rasterize directly at target_size+flip; for bitmaps decode, orient, resize & flip once).
    let needs_orient_decode = matches!(kind, Kind::Jpeg | Kind::Png | Kind::Webp)
        && read_orientation(input) != image::metadata::Orientation::NoTransforms;
    let (prepared_png, out_dims): (PathBuf, Option<(u32, u32)>) = if kind == Kind::Svg {
        let png_path = temp.path().join("svg.png");
        match rasterize_svg(input, &png_path, target_size, flip) {
            Ok(dims) => (png_path, Some(dims)),
            Err(err) => return failed(err, started),
        }
    } else if first_frame
        || target_size.is_some()
        || flip.is_any()
        || kind == Kind::Gif
        || needs_orient_decode
        || to == OutputFormat::Jpeg
        || to == OutputFormat::Png
    {
        let img = match open_bitmap(input) {
            Ok(i) => i,
            Err(err) => return failed(err, started),
        };
        let img = apply_flip(resize_if_needed(img, target_size), flip);
        let dims = (img.width(), img.height());
        let png_path = temp.path().join("prepared.png");
        if to == OutputFormat::Jpeg {
            let ppm_path = temp.path().join("prepared.ppm");
            if let Err(err) = write_ppm(&ppm_path, &img.to_rgba8(), true) {
                return failed(err, started);
            }
            let dest_tmp = temp.path().join("out.jpg");
            let q = effective_jpeg_quality(settings);
            let engine_label = if settings.preset == Preset::Lossless {
                "cjpeg Q100"
            } else {
                "cjpeg"
            };
            let res = jpeg::encode_with_cjpeg(engines, &ppm_path, &dest_tmp, q, cancel, timeout);
            return finish_transcode(
                res,
                engine_label,
                &dest_tmp,
                relative,
                OutputFormat::Jpeg,
                kind,
                input_bytes,
                output_dir,
                first_frame,
                Some(dims),
                warning,
                started,
            );
        }
        if img.save(&png_path).is_err() {
            return failed(PareError::new(ErrorCode::EncodeInvalidOutput), started);
        }
        (png_path, Some(dims))
    } else {
        let dims = probe_file(input, kind);
        (input.to_path_buf(), dims.width.zip(dims.height))
    };

    match to {
        OutputFormat::Webp => {
            let dest_tmp = temp.path().join("out.webp");
            let (webp_preset, webp_q) = if settings.output_format == OutputFormat::Original
                && !settings.lossy
            {
                (Preset::Lossless, None)
            } else {
                (settings.preset, effective_webp_quality(settings))
            };
            let res = webp::encode_static_webp(
                engines,
                &prepared_png,
                &dest_tmp,
                webp_preset,
                webp_q,
                cancel,
                timeout,
            );
            finish_transcode(
                res,
                "cwebp",
                &dest_tmp,
                relative,
                OutputFormat::Webp,
                kind,
                input_bytes,
                output_dir,
                first_frame,
                out_dims,
                warning,
                started,
            )
        }
        OutputFormat::Jpeg => {
            let img = match open_bitmap(&prepared_png) {
                Ok(i) => i,
                Err(err) => return failed(err, started),
            };
            let ppm_path = temp.path().join("prepared.ppm");
            if let Err(err) = write_ppm(&ppm_path, &img.to_rgba8(), true) {
                return failed(err, started);
            }
            let dest_tmp = temp.path().join("out.jpg");
            let q = effective_jpeg_quality(settings);
            let engine_label = if settings.preset == Preset::Lossless {
                "cjpeg Q100"
            } else {
                "cjpeg"
            };
            let res = jpeg::encode_with_cjpeg(engines, &ppm_path, &dest_tmp, q, cancel, timeout);
            finish_transcode(
                res,
                engine_label,
                &dest_tmp,
                relative,
                OutputFormat::Jpeg,
                kind,
                input_bytes,
                output_dir,
                first_frame,
                out_dims,
                warning,
                started,
            )
        }
        OutputFormat::Png => {
            let current = temp.path().join("out.png");
            if fs::copy(&prepared_png, &current).is_err() {
                return failed(PareError::new(ErrorCode::IoError), started);
            }
            let mut engine_label = "png";
            if settings.engines.oxipng && engines.find("oxipng").is_some() {
                let oxi_tmp = temp.path().join("oxipng.png");
                match png::run_oxipng(engines, &current, &oxi_tmp, cancel, timeout) {
                    ToolRun::Ok { .. } if is_strictly_smaller(&oxi_tmp, &current) => {
                        let _ = fs::copy(&oxi_tmp, &current);
                        engine_label = "oxipng";
                    }
                    ToolRun::Cancelled => return cancelled(started),
                    _ => {}
                }
            }
            if settings.output_format == OutputFormat::Original
                && settings.lossy
                && settings.preset != Preset::Lossless
                && settings.engines.pngquant
                && engines.find("pngquant").is_some()
            {
                let pq_tmp = temp.path().join("pngquant.png");
                match png::run_pngquant(
                    engines,
                    &current,
                    &pq_tmp,
                    effective_lossy_quality(settings),
                    cancel,
                    timeout,
                ) {
                    ToolRun::Ok { .. } if is_strictly_smaller(&pq_tmp, &current) => {
                        let _ = fs::copy(&pq_tmp, &current);
                        engine_label = "pngquant";
                    }
                    ToolRun::Cancelled => return cancelled(started),
                    _ => {}
                }
            }
            publish_transcode(
                &current,
                engine_label,
                relative,
                OutputFormat::Png,
                kind,
                input_bytes,
                output_dir,
                first_frame,
                out_dims,
                warning,
                started,
            )
        }
        OutputFormat::Original => failed(PareError::new(ErrorCode::EncodeInvalidOutput), started),
    }
}

#[allow(clippy::too_many_arguments)]
fn finish_transcode(
    run: ToolRun,
    engine: &str,
    dest_tmp: &Path,
    relative: &str,
    format: OutputFormat,
    kind: Kind,
    input_bytes: u64,
    output_dir: &Path,
    first_frame: bool,
    dims: Option<(u32, u32)>,
    warning: Option<WarningCode>,
    started: Instant,
) -> ProcessOutcome {
    match run {
        ToolRun::Ok { .. } => publish_transcode(
            dest_tmp,
            engine,
            relative,
            format,
            kind,
            input_bytes,
            output_dir,
            first_frame,
            dims,
            warning,
            started,
        ),
        ToolRun::Cancelled => cancelled(started),
        ToolRun::Skipped => failed(PareError::new(ErrorCode::EncodeInvalidOutput).with_engine(engine), started),
        ToolRun::TimedOut(err) | ToolRun::Failed(err) => failed(err, started),
    }
}

#[allow(clippy::too_many_arguments)]
fn publish_transcode(
    dest_tmp: &Path,
    engine: &str,
    relative: &str,
    format: OutputFormat,
    kind: Kind,
    input_bytes: u64,
    output_dir: &Path,
    first_frame: bool,
    dims: Option<(u32, u32)>,
    warning: Option<WarningCode>,
    started: Instant,
) -> ProcessOutcome {
    let rel = target_relative(relative, format, kind);
    match publish_atomic(dest_tmp, output_dir, &rel) {
        Ok(dest) => {
            let bytes = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
            ProcessOutcome {
                status: if first_frame {
                    FileStatus::FirstFrame
                } else {
                    FileStatus::Done
                },
                output_bytes: Some(bytes),
                output_width: dims.map(|d| d.0),
                output_height: dims.map(|d| d.1),
                delta_ratio: delta_ratio(input_bytes, bytes),
                engine: Some(engine.to_string()),
                warning_code: warning,
                error: None,
                output_path: Some(dest.to_string_lossy().to_string()),
                elapsed_ms: started.elapsed().as_millis() as u64,
            }
        }
        Err(err) => failed(err, started),
    }
}

#[allow(clippy::too_many_arguments)]
fn copy_original(
    input: &Path,
    relative: &str,
    kind: Kind,
    input_bytes: u64,
    width: Option<u32>,
    height: Option<u32>,
    output_dir: &Path,
    warning: Option<WarningCode>,
    started: Instant,
) -> ProcessOutcome {
    let rel = target_relative(relative, OutputFormat::Original, kind);
    match publish_atomic(input, output_dir, &rel) {
        Ok(dest) => {
            let bytes = fs::metadata(&dest).map(|m| m.len()).unwrap_or(input_bytes);
            ProcessOutcome {
                status: FileStatus::Unchanged,
                output_bytes: Some(bytes),
                output_width: width,
                output_height: height,
                delta_ratio: Some(0.0),
                engine: None,
                warning_code: warning,
                error: None,
                output_path: Some(dest.to_string_lossy().to_string()),
                elapsed_ms: started.elapsed().as_millis() as u64,
            }
        }
        Err(err) => failed(err, started),
    }
}

fn target_relative(relative: &str, format: OutputFormat, kind: Kind) -> String {
    let mut path = PathBuf::from(relative);
    match format {
        OutputFormat::Original => {
            if path.extension().is_none() {
                path.set_extension(kind.extension());
            }
        }
        OutputFormat::Webp => {
            path.set_extension("webp");
        }
        OutputFormat::Jpeg => {
            path.set_extension("jpg");
        }
        OutputFormat::Png => {
            path.set_extension("png");
        }
    }
    path.to_string_lossy().replace('\\', "/")
}

fn probe_dims(path: &Path, kind: Kind) -> Option<(u32, u32)> {
    let meta = probe_file(path, kind);
    meta.width.zip(meta.height)
}

fn is_strictly_smaller(candidate: &Path, current: &Path) -> bool {
    match (fs::metadata(candidate), fs::metadata(current)) {
        (Ok(a), Ok(b)) => a.len() > 0 && a.len() < b.len(),
        _ => false,
    }
}

fn failed(error: PareError, started: Instant) -> ProcessOutcome {
    ProcessOutcome {
        status: FileStatus::Failed,
        output_bytes: None,
        output_width: None,
        output_height: None,
        delta_ratio: None,
        engine: error.engine.clone(),
        warning_code: None,
        error: Some(error),
        output_path: None,
        elapsed_ms: started.elapsed().as_millis() as u64,
    }
}

fn cancelled(started: Instant) -> ProcessOutcome {
    ProcessOutcome {
        status: FileStatus::Cancelled,
        output_bytes: None,
        output_width: None,
        output_height: None,
        delta_ratio: None,
        engine: None,
        warning_code: None,
        error: None,
        output_path: None,
        elapsed_ms: started.elapsed().as_millis() as u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::settings::{ControlMode, FlipConfig, ResizeConfig, ResizeMode};

    #[allow(clippy::too_many_arguments)]
    fn make_job(id: &str, path: &Path, rel: &str, kind: Kind, width: u32, height: u32, animated: bool, has_alpha: bool) -> JobRequest {
        JobRequest {
            id: id.into(),
            input_path: path.to_string_lossy().to_string(),
            relative_path: rel.into(),
            kind,
            animated,
            has_alpha,
            width: Some(width),
            height: Some(height),
            input_bytes: fs::metadata(path).unwrap().len(),
        }
    }

    #[test]
    fn real_engines_cover_presets_resize_and_tiny_png() {
        let engines = EngineSet;
        if engines.find("cwebp").is_none() || engines.find("oxipng").is_none() || engines.find("cjpeg").is_none() {
            return;
        }
        let work = TempDir::new("pipeline-presets").unwrap();
        let out_dir = work.path().join("out");

        // 64x32 noisy JPEG
        let jpg_path = work.path().join("photo.jpg");
        image::RgbImage::from_fn(64, 32, |x, y| {
            image::Rgb([(x * 4) as u8, (y * 8) as u8, ((x + y) * 3) as u8])
        })
        .save(&jpg_path)
        .unwrap();
        let jpg_job = make_job("1", &jpg_path, "photo.jpg", Kind::Jpeg, 64, 32, false, false);

        for preset in [Preset::Photo, Preset::Ui, Preset::Lossless] {
            let s = SettingsV2 {
                control_mode: ControlMode::Pro,
                output_format: OutputFormat::Webp,
                preset,
                ..Default::default()
            };
            let res = process_job(&engines, &jpg_job, &s, &out_dir, &AtomicBool::new(false));
            assert_eq!(res.status, FileStatus::Done, "webp preset={preset:?}");
            assert!(res.output_path.as_deref().map(|p| Path::new(p).is_file()).unwrap_or(false));
        }

        // Lossless JPEG transcode (Q100) + resize maxWidth 32 -> 32x16
        let resize_s = SettingsV2 {
            control_mode: ControlMode::Pro,
            output_format: OutputFormat::Jpeg,
            preset: Preset::Lossless,
            resize: ResizeConfig { mode: ResizeMode::MaxWidth, value: 32 },
            ..Default::default()
        };
        let resized = process_job(&engines, &jpg_job, &resize_s, &out_dir, &AtomicBool::new(false));
        assert_eq!(resized.status, FileStatus::Done);
        assert_eq!((resized.output_width, resized.output_height), (Some(32), Some(16)));

        // Smart mode alpha PNG -> WebP
        let png_path = work.path().join("ui.png");
        image::RgbaImage::from_fn(32, 32, |x, _| {
            if x < 16 { image::Rgba([255, 0, 0, 128]) } else { image::Rgba([0, 0, 255, 255]) }
        })
        .save(&png_path)
        .unwrap();
        let png_job = make_job("2", &png_path, "ui.png", Kind::Png, 32, 32, false, true);
        let smart_res = process_job(&engines, &png_job, &SettingsV2::default(), &out_dir, &AtomicBool::new(false));
        assert_eq!(smart_res.status, FileStatus::Done);
        assert_eq!(smart_res.engine.as_deref(), Some("cwebp"));
    }

    #[test]
    fn mirror_flip_transforms_pixels_vectors_and_guards_animated_webp() {
        let engines = EngineSet;
        if engines.find("jpegtran").is_none() || engines.find("oxipng").is_none() || engines.find("gifsicle").is_none() {
            return;
        }
        let work = TempDir::new("pipeline-flip").unwrap();
        let out_dir = work.path().join("out");

        // Asymmetric PNG: left RED, right BLUE; top bright, bottom dark
        let png_path = work.path().join("asym.png");
        image::RgbImage::from_fn(32, 32, |x, y| {
            let v = if y < 16 { 255 } else { 80 };
            if x < 16 { image::Rgb([v, 0, 0]) } else { image::Rgb([0, 0, v]) }
        })
        .save(&png_path)
        .unwrap();
        let png_job = make_job("p", &png_path, "asym.png", Kind::Png, 32, 32, false, false);

        let flip_h = SettingsV2 {
            control_mode: ControlMode::Pro,
            output_format: OutputFormat::Original,
            flip: FlipConfig { horizontal: true, vertical: false },
            ..Default::default()
        };
        let out_png = process_job(&engines, &png_job, &flip_h, &out_dir, &AtomicBool::new(false));
        assert_eq!(out_png.status, FileStatus::Done);
        let decoded = image::open(out_png.output_path.unwrap()).unwrap().to_rgb8();
        assert!(decoded.get_pixel(4, 4)[2] > 200, "left side should now be blue");
        assert!(decoded.get_pixel(28, 4)[0] > 200, "right side should now be red");

        let flip_v = SettingsV2 {
            control_mode: ControlMode::Pro,
            output_format: OutputFormat::Original,
            flip: FlipConfig { horizontal: false, vertical: true },
            ..Default::default()
        };
        let out_png_v = process_job(&engines, &png_job, &flip_v, &out_dir, &AtomicBool::new(false));
        assert_eq!(out_png_v.status, FileStatus::Done);
        let decoded_v = image::open(out_png_v.output_path.unwrap()).unwrap().to_rgb8();
        assert!(decoded_v.get_pixel(4, 4)[0] < 120, "top-left should now be dark red");
        assert!(decoded_v.get_pixel(4, 28)[0] > 200, "bottom-left should now be bright red");

        // Lossless JPEG flip via jpegtran
        let jpg_path = work.path().join("asym.jpg");
        image::RgbImage::from_fn(32, 32, |x, _| {
            if x < 16 { image::Rgb([240, 20, 20]) } else { image::Rgb([20, 20, 240]) }
        })
        .save(&jpg_path)
        .unwrap();
        let jpg_job = make_job("j", &jpg_path, "asym.jpg", Kind::Jpeg, 32, 32, false, false);
        let out_jpg = process_job(&engines, &jpg_job, &flip_h, &out_dir, &AtomicBool::new(false));
        assert_eq!(out_jpg.status, FileStatus::Done);
        assert_eq!(out_jpg.engine.as_deref(), Some("jpegtran"));
        let decoded_j = image::open(out_jpg.output_path.unwrap()).unwrap().to_rgb8();
        assert!(decoded_j.get_pixel(4, 16)[2] > 180, "JPEG left side should now be blue");

        // Vector SVG flip renders mirrored geometry regardless of svgcleaner matrix rewriting
        let svg_path = work.path().join("arrow.svg");
        fs::write(&svg_path, r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect x="0" y="0" width="20" height="20" fill="red"/></svg>"#).unwrap();
        let svg_job = make_job("s", &svg_path, "arrow.svg", Kind::Svg, 100, 50, false, true);
        let out_svg = process_job(&engines, &svg_job, &flip_h, &out_dir, &AtomicBool::new(false));
        assert_eq!(out_svg.status, FileStatus::Done);
        let svg_out_path = out_svg.output_path.unwrap();
        let check_png = work.path().join("svg_check.png");
        rasterize_svg(Path::new(&svg_out_path), &check_png, None, FlipConfig::default()).unwrap();
        let decoded_s = image::open(&check_png).unwrap().to_rgba8();
        assert!(decoded_s.get_pixel(90, 10)[0] > 200, "flipped SVG rect should be on the right");
        assert!(decoded_s.get_pixel(10, 10)[3] < 20, "flipped SVG left side should now be transparent");

        // Vector SVG with non-zero & scaled viewBox flips accurately in user space
        let vb_svg = work.path().join("viewbox.svg");
        fs::write(&vb_svg, r#"<!-- <svg> comment --><svg xmlns="http://www.w3.org/2000/svg" width="200" height="100" viewBox="10 20 100 50"><rect x="10" y="20" width="20" height="50" fill="red"/></svg>"#).unwrap();
        let vb_job = make_job("vb", &vb_svg, "viewbox.svg", Kind::Svg, 200, 100, false, true);
        let out_vb = process_job(&engines, &vb_job, &flip_h, &out_dir, &AtomicBool::new(false));
        assert_eq!(out_vb.status, FileStatus::Done);
        let vb_png = work.path().join("vb_check.png");
        rasterize_svg(Path::new(&out_vb.output_path.unwrap()), &vb_png, None, FlipConfig::default()).unwrap();
        let decoded_vb = image::open(&vb_png).unwrap().to_rgba8();
        assert!(decoded_vb.get_pixel(180, 50)[0] > 200, "scaled viewBox flipped rect should be on right edge");
        assert!(decoded_vb.get_pixel(20, 50)[3] < 20, "scaled viewBox left edge should be transparent");

        // Odd-sized JPEG (not multiple of 16) falls back to clean pixel flip instead of MCU-shifting jpegtran
        let odd_jpg = work.path().join("odd.jpg");
        image::RgbImage::from_fn(30, 30, |x, _| {
            if x < 15 { image::Rgb([240, 20, 20]) } else { image::Rgb([20, 20, 240]) }
        })
        .save(&odd_jpg)
        .unwrap();
        let odd_job = make_job("oj", &odd_jpg, "odd.jpg", Kind::Jpeg, 30, 30, false, false);
        let out_odd = process_job(&engines, &odd_job, &flip_h, &out_dir, &AtomicBool::new(false));
        assert_eq!(out_odd.status, FileStatus::Done);
        assert_eq!(out_odd.engine.as_deref(), Some("cjpeg"));
        let decoded_odd = image::open(out_odd.output_path.unwrap()).unwrap().to_rgb8();
        assert!(decoded_odd.get_pixel(4, 15)[2] > 180, "odd JPEG left side should be blue");

        // Animated GIF flip preserves 2 frames
        let gif_path = work.path().join("anim.gif");
        let mut enc = ::gif::Encoder::new(fs::File::create(&gif_path).unwrap(), 4, 4, &[0, 0, 0, 255, 255, 255]).unwrap();
        enc.write_frame(&::gif::Frame::from_rgb(4, 4, &[255; 48])).unwrap();
        enc.write_frame(&::gif::Frame::from_rgb(4, 4, &[0; 48])).unwrap();
        drop(enc);
        let gif_job = make_job("g", &gif_path, "anim.gif", Kind::Gif, 4, 4, true, false);
        let out_gif = process_job(&engines, &gif_job, &flip_h, &out_dir, &AtomicBool::new(false));
        assert_eq!(out_gif.status, FileStatus::Done);
        assert!(probe_file(Path::new(&out_gif.output_path.unwrap()), Kind::Gif).animated);

        // Animated WebP flip is safely rejected
        let webp_path = work.path().join("anim.webp");
        fs::write(&webp_path, b"RIFF\x16\x00\x00\x00WEBPVP8X\x0a\x00\x00\x00\x02\x00\x00\x00\x01\x00\x00\x01\x00\x00").unwrap();
        let webp_job = make_job("w", &webp_path, "anim.webp", Kind::Webp, 2, 2, true, false);
        let out_webp = process_job(&engines, &webp_job, &flip_h, &out_dir, &AtomicBool::new(false));
        assert_eq!(out_webp.status, FileStatus::Failed);
        assert_eq!(out_webp.error.unwrap().code, ErrorCode::AnimatedWebpUnsupported);

        // Flip-only GIF, GIF->WebP, and SVG report concrete output dimensions
        assert_eq!((out_gif.output_width, out_gif.output_height), (Some(4), Some(4)));
        assert_eq!((out_svg.output_width, out_svg.output_height), (Some(100), Some(50)));
        if engines.find("gif2webp").is_some() {
            let gif_to_webp = SettingsV2 {
                control_mode: ControlMode::Pro,
                output_format: OutputFormat::Webp,
                flip: FlipConfig { horizontal: true, vertical: false },
                ..Default::default()
            };
            let out_gw = process_job(&engines, &gif_job, &gif_to_webp, &out_dir, &AtomicBool::new(false));
            assert_eq!(out_gw.status, FileStatus::Done);
            assert_eq!((out_gw.output_width, out_gw.output_height), (Some(4), Some(4)));
        }
    }

    fn write_exif_oriented_jpeg(path: &Path, width: u32, height: u32, orientation: u16) {
        let mut raw = Vec::new();
        let img = image::RgbImage::from_fn(width, height, |x, y| {
            let r = if x < width / 2 { 240 } else { 20 };
            let b = if x >= width / 2 { 240 } else { 20 };
            let g = if y < height / 2 { 220 } else { 20 };
            image::Rgb([r, g, b])
        });
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut std::io::Cursor::new(&mut raw), image::ImageFormat::Jpeg)
            .unwrap();
        // Inject APP1 EXIF segment right after SOI (FF D8).
        let mut tiff = Vec::new();
        tiff.extend_from_slice(b"Exif\x00\x00MM\x00\x2a\x00\x00\x00\x08\x00\x01");
        tiff.extend_from_slice(&[0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01]);
        tiff.extend_from_slice(&orientation.to_be_bytes());
        tiff.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
        let mut out = Vec::with_capacity(raw.len() + tiff.len() + 4);
        out.extend_from_slice(&raw[..2]);
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&((tiff.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(&tiff);
        out.extend_from_slice(&raw[2..]);
        fs::write(path, out).unwrap();
    }

    #[test]
    fn real_engines_handle_static_gif_exif_and_skip_codes() {
        let engines = EngineSet;
        if engines.find("cwebp").is_none()
            || engines.find("jpegtran").is_none()
            || engines.find("pngquant").is_none()
            || engines.find("svgcleaner").is_none()
        {
            return;
        }
        let work = TempDir::new("pipeline-audit-regressions").unwrap();
        let out_dir = work.path().join("out");

        // 1. Static GIF -> WebP (default Smart mode)
        let static_gif = work.path().join("static.gif");
        let mut enc = ::gif::Encoder::new(fs::File::create(&static_gif).unwrap(), 8, 6, &[255, 0, 0, 0, 0, 255]).unwrap();
        let mut pixels = Vec::with_capacity(8 * 6);
        for _y in 0..6 {
            for x in 0..8 {
                pixels.push(if x < 4 { 0 } else { 1 });
            }
        }
        enc.write_frame(&::gif::Frame::from_indexed_pixels(8, 6, pixels, None)).unwrap();
        drop(enc);
        let gif_job = make_job("sg", &static_gif, "static.gif", Kind::Gif, 8, 6, false, false);
        let gw = process_job(&engines, &gif_job, &SettingsV2::default(), &out_dir, &AtomicBool::new(false));
        assert_eq!(gw.status, FileStatus::Done, "static GIF->WebP failed: {:?}", gw.error);
        assert_eq!((gw.output_width, gw.output_height), (Some(8), Some(6)));

        // 2. EXIF Orientation=6 (Rotate 90 CW) probe dims, WebP transcode, resize, and optimize
        let orient6 = work.path().join("orient6.jpg");
        write_exif_oriented_jpeg(&orient6, 32, 16, 6);
        let meta = probe_file(&orient6, Kind::Jpeg);
        assert_eq!((meta.width, meta.height), (Some(16), Some(32)));
        let o6_job = JobRequest {
            id: "o6".into(),
            input_path: orient6.to_string_lossy().to_string(),
            relative_path: "orient6.jpg".into(),
            kind: Kind::Jpeg,
            animated: false,
            has_alpha: false,
            width: meta.width,
            height: meta.height,
            input_bytes: fs::metadata(&orient6).unwrap().len(),
        };
        let o6_webp = process_job(&engines, &o6_job, &SettingsV2::default(), &out_dir, &AtomicBool::new(false));
        assert_eq!(o6_webp.status, FileStatus::Done);
        assert_eq!((o6_webp.output_width, o6_webp.output_height), (Some(16), Some(32)));
        let o6_resize = SettingsV2 {
            control_mode: ControlMode::Pro,
            output_format: OutputFormat::Webp,
            resize: ResizeConfig { mode: ResizeMode::MaxWidth, value: 8 },
            ..Default::default()
        };
        let o6_rs = process_job(&engines, &o6_job, &o6_resize, &out_dir, &AtomicBool::new(false));
        assert_eq!((o6_rs.output_width, o6_rs.output_height), (Some(8), Some(16)));

        // Check jpegtran Orientation mapping for 2, 5, 6, 7 matches open_bitmap
        for orient in [2u16, 5, 6, 7] {
            let p = work.path().join(format!("o{orient}.jpg"));
            write_exif_oriented_jpeg(&p, 32, 16, orient);
            let expected = open_bitmap(&p).unwrap().to_rgb8();
            let jt_out = work.path().join(format!("o{orient}_jt.jpg"));
            let run = jpeg::run_jpegtran_transform(
                &engines,
                &p,
                &jt_out,
                orientation_to_jpegtran_args(read_orientation(&p)),
                true,
                &AtomicBool::new(false),
                Duration::from_secs(10),
            );
            assert!(matches!(run, ToolRun::Ok { .. }), "orient={orient}");
            let actual = open_bitmap(&jt_out).unwrap().to_rgb8();
            assert_eq!(actual.dimensions(), expected.dimensions(), "dims orient={orient}");
            for (px, py) in [(2, 2), (expected.width() - 3, 2), (2, expected.height() - 3), (expected.width() - 3, expected.height() - 3)] {
                let a = actual.get_pixel(px, py);
                let e = expected.get_pixel(px, py);
                for c in 0..3 {
                    assert!(a[c].abs_diff(e[c]) < 40, "orient={orient} at ({px},{py}) ch={c}: {a:?} vs {e:?}");
                }
            }
        }

        // Odd-sized EXIF-6 JPEG keeps its EXIF orientation intact in Original optimize mode
        let odd_o6 = work.path().join("odd_o6.jpg");
        write_exif_oriented_jpeg(&odd_o6, 30, 20, 6);
        let odd_meta = probe_file(&odd_o6, Kind::Jpeg);
        assert_eq!((odd_meta.width, odd_meta.height), (Some(20), Some(30)));
        let odd_job = JobRequest {
            id: "oo6".into(),
            input_path: odd_o6.to_string_lossy().to_string(),
            relative_path: "odd_o6.jpg".into(),
            kind: Kind::Jpeg,
            animated: false,
            has_alpha: false,
            width: odd_meta.width,
            height: odd_meta.height,
            input_bytes: fs::metadata(&odd_o6).unwrap().len(),
        };
        let orig_lossy = SettingsV2 {
            control_mode: ControlMode::Pro,
            output_format: OutputFormat::Original,
            lossy: true,
            ..Default::default()
        };
        let odd_res = process_job(&engines, &odd_job, &orig_lossy, &out_dir, &AtomicBool::new(false));
        assert_eq!(odd_res.status, FileStatus::Unchanged);
        assert_eq!(read_orientation(Path::new(&odd_res.output_path.unwrap())), image::metadata::Orientation::Rotate90);

        // 3. pngquant-only returning exit 98/99 finishes Unchanged (not Failed)
        let tiny_png = work.path().join("tiny.png");
        image::RgbImage::from_fn(2, 2, |x, _| if x == 0 { image::Rgb([255, 0, 0]) } else { image::Rgb([0, 0, 255]) })
            .save(&tiny_png)
            .unwrap();
        let tiny_job = make_job("tp", &tiny_png, "tiny.png", Kind::Png, 2, 2, false, false);
        let mut pq_only = SettingsV2 {
            control_mode: ControlMode::Pro,
            output_format: OutputFormat::Original,
            lossy: true,
            ..Default::default()
        };
        pq_only.engines.oxipng = false;
        pq_only.engines.zopflipng = false;
        pq_only.engines.pngquant = true;
        pq_only.quality.enabled = true;
        pq_only.quality.value = 90;
        let pq_res = process_job(&engines, &tiny_job, &pq_only, &out_dir, &AtomicBool::new(false));
        assert_eq!(pq_res.status, FileStatus::Unchanged, "pngquant skip failed: {:?}", pq_res.error);

        // 4. svgcleaner reporting "bigger than original" finishes Unchanged (not Failed)
        let big_svg = work.path().join("defs.svg");
        fs::write(
            &big_svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><defs><clipPath id="c"><rect x="0" y="0" width="20" height="50"/></clipPath></defs><g transform="translate(100,0) scale(-1,1)"><rect width="100" height="50" fill="red" clip-path="url(#c)"/></g></svg>"#,
        )
        .unwrap();
        let big_svg_job = make_job("bs", &big_svg, "defs.svg", Kind::Svg, 100, 50, false, true);
        let orig_svg = SettingsV2 {
            control_mode: ControlMode::Pro,
            output_format: OutputFormat::Original,
            ..Default::default()
        };
        let svg_res = process_job(&engines, &big_svg_job, &orig_svg, &out_dir, &AtomicBool::new(false));
        assert_eq!(svg_res.status, FileStatus::Unchanged, "svgcleaner bigger-than-orig failed: {:?}", svg_res.error);
    }
}
