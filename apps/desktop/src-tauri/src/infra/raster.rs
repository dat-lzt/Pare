use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use image::imageops::FilterType;
use image::DynamicImage;

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::settings::FlipConfig;

pub fn rasterize_svg(
    input: &Path,
    output_png: &Path,
    target_size: Option<(u32, u32)>,
    flip: FlipConfig,
) -> Result<(u32, u32), PareError> {
    let data = fs::read(input).map_err(|_| PareError::new(ErrorCode::ImageUnreadable))?;
    let options = usvg::Options {
        default_size: usvg::Size::from_wh(1024.0, 1024.0).unwrap(),
        ..Default::default()
    };
    let tree =
        usvg::Tree::from_data(&data, &options).map_err(|_| PareError::new(ErrorCode::ImageUnreadable))?;
    let src_size = tree.size();
    let src_w = src_size.width().max(1.0);
    let src_h = src_size.height().max(1.0);
    let (width, height, sx, sy) = match target_size {
        Some((tw, th)) => (
            tw.max(1),
            th.max(1),
            tw.max(1) as f32 / src_w,
            th.max(1) as f32 / src_h,
        ),
        None => (
            src_w.round().max(1.0) as u32,
            src_h.round().max(1.0) as u32,
            1.0,
            1.0,
        ),
    };
    let mut pixmap = tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| PareError::new(ErrorCode::ImageUnreadable))?;
    let tx = if flip.horizontal { width as f32 } else { 0.0 };
    let ty = if flip.vertical { height as f32 } else { 0.0 };
    let fx = if flip.horizontal { -sx } else { sx };
    let fy = if flip.vertical { -sy } else { sy };
    let transform = tiny_skia::Transform::from_row(fx, 0.0, 0.0, fy, tx, ty);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    pixmap
        .save_png(output_png)
        .map_err(|_| PareError::new(ErrorCode::IoError))?;
    Ok((width, height))
}

pub fn flip_svg_vector(input: &Path, output_svg: &Path, flip: FlipConfig) -> Result<(), PareError> {
    let text = fs::read_to_string(input).map_err(|_| PareError::new(ErrorCode::ImageUnreadable))?;
    if !flip.is_any() {
        fs::write(output_svg, text).map_err(|_| PareError::new(ErrorCode::IoError))?;
        return Ok(());
    }
    let options = usvg::Options {
        default_size: usvg::Size::from_wh(1024.0, 1024.0).unwrap(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_data(text.as_bytes(), &options)
        .map_err(|_| PareError::new(ErrorCode::ImageUnreadable))?;
    let size = tree.size();
    let open_start = find_svg_open_tag(&text)
        .ok_or_else(|| PareError::new(ErrorCode::ImageUnreadable))?;
    let rel_open_end = text[open_start..]
        .find('>')
        .ok_or_else(|| PareError::new(ErrorCode::ImageUnreadable))?;
    let open_end = open_start + rel_open_end + 1;
    let close_pos = text
        .rfind("</svg>")
        .ok_or_else(|| PareError::new(ErrorCode::ImageUnreadable))?;
    if close_pos < open_end {
        return Err(PareError::new(ErrorCode::ImageUnreadable));
    }

    let (min_x, min_y, vb_w, vb_h) = parse_svg_viewbox(&text[open_start..open_end])
        .unwrap_or((0.0, 0.0, size.width(), size.height()));
    let tx = 2.0 * min_x + vb_w;
    let ty = 2.0 * min_y + vb_h;
    let transform = match (flip.horizontal, flip.vertical) {
        (true, false) => format!("translate({tx},0) scale(-1,1)"),
        (false, true) => format!("translate(0,{ty}) scale(1,-1)"),
        (true, true) => format!("translate({tx},{ty}) scale(-1,-1)"),
        (false, false) => String::new(),
    };
    let wrapped = format!(
        "{}<g transform=\"{transform}\">{}</g>{}",
        &text[..open_end],
        &text[open_end..close_pos],
        &text[close_pos..]
    );
    fs::write(output_svg, wrapped).map_err(|_| PareError::new(ErrorCode::IoError))
}

fn find_svg_open_tag(text: &str) -> Option<usize> {
    let mut pos = 0usize;
    while pos < text.len() {
        let rest = &text[pos..];
        if let Some(comment_idx) = rest.find("<!--") {
            if let Some(svg_idx) = rest.find("<svg") {
                if svg_idx < comment_idx {
                    return Some(pos + svg_idx);
                }
            }
            let after_start = pos + comment_idx + 4;
            let end_rel = text[after_start..].find("-->")?;
            pos = after_start + end_rel + 3;
            continue;
        }
        return rest.find("<svg").map(|idx| pos + idx);
    }
    None
}

fn parse_svg_viewbox(open_tag: &str) -> Option<(f32, f32, f32, f32)> {
    let mut search_from = 0usize;
    let vb_idx = loop {
        let rel = open_tag[search_from..].find("viewBox")?;
        let idx = search_from + rel;
        let prev = open_tag[..idx].chars().next_back();
        if prev.is_some_and(char::is_whitespace) {
            break idx;
        }
        search_from = idx + "viewBox".len();
    };
    let after = open_tag[vb_idx + "viewBox".len()..].trim_start();
    let after = after.strip_prefix('=')?.trim_start();
    let quote = after.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let inner = &after[1..];
    let end = inner.find(quote)?;
    let vals: Vec<f32> = inner[..end]
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .collect();
    if vals.len() == 4 && vals[2] > 0.0 && vals[3] > 0.0 {
        Some((vals[0], vals[1], vals[2], vals[3]))
    } else {
        None
    }
}

pub fn thumbnail_svg(input: &Path) -> Result<(Vec<u8>, u32, u32), PareError> {
    let data = fs::read(input).map_err(|_| PareError::new(ErrorCode::PreviewUnsupported))?;
    let options = usvg::Options {
        default_size: usvg::Size::from_wh(96.0, 96.0).unwrap(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_data(&data, &options)
        .map_err(|_| PareError::new(ErrorCode::PreviewUnsupported))?;
    let size = tree.size();
    let longest = size.width().max(size.height()).max(1.0);
    let scale = (96.0 / longest).min(1.0);
    let width = (size.width() * scale).round().max(1.0) as u32;
    let height = (size.height() * scale).round().max(1.0) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| PareError::new(ErrorCode::PreviewUnsupported))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let png = pixmap
        .encode_png()
        .map_err(|_| PareError::new(ErrorCode::PreviewUnsupported))?;
    Ok((png, width, height))
}

pub fn orientation_swaps_axes(orientation: image::metadata::Orientation) -> bool {
    matches!(
        orientation,
        image::metadata::Orientation::Rotate90
            | image::metadata::Orientation::Rotate270
            | image::metadata::Orientation::Rotate90FlipH
            | image::metadata::Orientation::Rotate270FlipH
    )
}

pub fn orientation_to_jpegtran_args(
    orientation: image::metadata::Orientation,
) -> &'static [&'static str] {
    match orientation {
        image::metadata::Orientation::NoTransforms => &[],
        image::metadata::Orientation::FlipHorizontal => &["-flip", "horizontal"],
        image::metadata::Orientation::Rotate180 => &["-rotate", "180"],
        image::metadata::Orientation::FlipVertical => &["-flip", "vertical"],
        image::metadata::Orientation::Rotate90FlipH => &["-transpose"],
        image::metadata::Orientation::Rotate90 => &["-rotate", "90"],
        image::metadata::Orientation::Rotate270FlipH => &["-transverse"],
        image::metadata::Orientation::Rotate270 => &["-rotate", "270"],
    }
}

pub fn read_orientation(path: &Path) -> image::metadata::Orientation {
    let Ok(reader) = image::ImageReader::open(path) else {
        return image::metadata::Orientation::NoTransforms;
    };
    let Ok(reader) = reader.with_guessed_format() else {
        return image::metadata::Orientation::NoTransforms;
    };
    let Ok(mut decoder) = reader.into_decoder() else {
        return image::metadata::Orientation::NoTransforms;
    };
    use image::ImageDecoder;
    decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms)
}

pub fn open_bitmap(path: &Path) -> Result<DynamicImage, PareError> {
    let mut reader = image::ImageReader::open(path)
        .map_err(|_| PareError::new(ErrorCode::ImageUnreadable))?
        .with_guessed_format()
        .map_err(|_| PareError::new(ErrorCode::ImageUnreadable))?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader
        .into_decoder()
        .map_err(|_| PareError::new(ErrorCode::ImageUnreadable))?;
    use image::ImageDecoder;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder)
        .map_err(|_| PareError::new(ErrorCode::ImageUnreadable))?;
    img.apply_orientation(orientation);
    Ok(img)
}

pub fn resize_if_needed(img: DynamicImage, target: Option<(u32, u32)>) -> DynamicImage {
    match target {
        Some((w, h)) if w != img.width() || h != img.height() => {
            img.resize_exact(w.max(1), h.max(1), FilterType::Lanczos3)
        }
        _ => img,
    }
}

pub fn apply_flip(mut img: DynamicImage, flip: FlipConfig) -> DynamicImage {
    if flip.horizontal {
        img = img.fliph();
    }
    if flip.vertical {
        img = img.flipv();
    }
    img
}

pub fn write_ppm(path: &Path, image: &image::RgbaImage, flatten_white: bool) -> Result<(), PareError> {
    let (width, height) = image.dimensions();
    let mut file = File::create(path).map_err(|_| PareError::new(ErrorCode::TempDirFailed))?;
    write!(file, "P6\n{width} {height}\n255\n")
        .map_err(|_| PareError::new(ErrorCode::IoError))?;
    let mut row = Vec::with_capacity(width as usize * 3);
    for y in 0..height {
        row.clear();
        for x in 0..width {
            let pixel = image.get_pixel(x, y);
            let (r, g, b) = if flatten_white {
                let alpha = u16::from(pixel[3]);
                let blend = |ch: u8| -> u8 {
                    ((u16::from(ch) * alpha + 255 * (255 - alpha)) / 255) as u8
                };
                (blend(pixel[0]), blend(pixel[1]), blend(pixel[2]))
            } else {
                (pixel[0], pixel[1], pixel[2])
            };
            row.extend_from_slice(&[r, g, b]);
        }
        file.write_all(&row)
            .map_err(|_| PareError::new(ErrorCode::IoError))?;
    }
    Ok(())
}
