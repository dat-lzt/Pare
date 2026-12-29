use std::fs;
use std::io::Cursor;
use std::path::Path;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::types::{Kind, PreviewImage};
use crate::infra::probe::probe_file;
use crate::infra::raster::{open_bitmap, thumbnail_svg};

const MAX_PREVIEW_BYTES: u64 = 25 * 1024 * 1024;

pub fn read_preview(path: &Path) -> Result<PreviewImage, PareError> {
    if !path.is_file() {
        return Err(PareError::new(ErrorCode::FileNotFound));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (mime, kind) = match ext.as_str() {
        "jpg" | "jpeg" => ("image/jpeg", Kind::Jpeg),
        "png" => ("image/png", Kind::Png),
        "gif" => ("image/gif", Kind::Gif),
        "svg" => ("image/svg+xml", Kind::Svg),
        "webp" => ("image/webp", Kind::Webp),
        _ => return Err(PareError::new(ErrorCode::PreviewUnsupported)),
    };
    let meta_len = fs::metadata(path)
        .map_err(|_| PareError::new(ErrorCode::FileNotFound))?
        .len();
    if meta_len > MAX_PREVIEW_BYTES {
        return Err(PareError::new(ErrorCode::PreviewTooLarge));
    }
    let bytes = fs::read(path).map_err(|_| PareError::new(ErrorCode::ImageUnreadable))?;
    let probed = probe_file(path, kind);
    Ok(PreviewImage {
        mime: mime.to_string(),
        base64: STANDARD.encode(&bytes),
        width: probed.width,
        height: probed.height,
        bytes: bytes.len() as u64,
    })
}

pub fn read_thumbnail(path: &Path) -> Result<PreviewImage, PareError> {
    if !path.is_file() {
        return Err(PareError::new(ErrorCode::FileNotFound));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "svg" {
        let (png, w, h) = thumbnail_svg(path)?;
        return Ok(PreviewImage {
            mime: "image/png".to_string(),
            base64: STANDARD.encode(&png),
            width: Some(w),
            height: Some(h),
            bytes: png.len() as u64,
        });
    }
    if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "gif" | "webp") {
        let img = open_bitmap(path).map_err(|_| PareError::new(ErrorCode::PreviewUnsupported))?;
        let thumb = img.thumbnail(96, 96);
        let (w, h) = (thumb.width(), thumb.height());
        let mut buf = Cursor::new(Vec::new());
        thumb
            .write_to(&mut buf, image::ImageFormat::Png)
            .map_err(|_| PareError::new(ErrorCode::PreviewUnsupported))?;
        let bytes = buf.into_inner();
        return Ok(PreviewImage {
            mime: "image/png".to_string(),
            base64: STANDARD.encode(&bytes),
            width: Some(w),
            height: Some(h),
            bytes: bytes.len() as u64,
        });
    }
    Err(PareError::new(ErrorCode::PreviewUnsupported))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::fs_safe::TempDir;

    #[test]
    fn thumbnail_supports_png_and_webp() {
        let dir = TempDir::new("thumb-it").unwrap();
        let png = dir.path().join("wide.png");
        image::RgbImage::from_pixel(400, 200, image::Rgb([15, 30, 60]))
            .save(&png)
            .unwrap();
        let res = read_thumbnail(&png).unwrap();
        assert_eq!(res.width, Some(96));
        assert_eq!(res.height, Some(48));

        let webp = dir.path().join("wide.webp");
        image::RgbImage::from_pixel(200, 100, image::Rgb([20, 60, 100]))
            .save(&webp)
            .unwrap();
        let res_w = read_thumbnail(&webp).unwrap();
        assert_eq!(res_w.width, Some(96));
        assert_eq!(res_w.height, Some(48));
    }

    #[test]
    fn preview_enforces_format_missing_and_25mb_limit() {
        let dir = TempDir::new("preview-limits").unwrap();
        assert_eq!(read_preview(&dir.path().join("missing.png")).unwrap_err().code, ErrorCode::FileNotFound);

        let txt = dir.path().join("note.txt");
        fs::write(&txt, b"hi").unwrap();
        assert_eq!(read_preview(&txt).unwrap_err().code, ErrorCode::PreviewUnsupported);

        let huge = dir.path().join("huge.png");
        let f = fs::File::create(&huge).unwrap();
        f.set_len(MAX_PREVIEW_BYTES + 1).unwrap();
        assert_eq!(read_preview(&huge).unwrap_err().code, ErrorCode::PreviewTooLarge);

        let unicode_dir = dir.path().join("中文 目录");
        fs::create_dir_all(&unicode_dir).unwrap();
        let img = unicode_dir.join("封面 图.png");
        image::RgbImage::from_pixel(16, 12, image::Rgb([100, 150, 200])).save(&img).unwrap();
        let ok = read_preview(&img).unwrap();
        assert_eq!(ok.mime, "image/png");
        assert_eq!((ok.width, ok.height), (Some(16), Some(12)));
    }
}
