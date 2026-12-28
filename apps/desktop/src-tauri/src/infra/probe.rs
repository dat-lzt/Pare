use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::domain::types::Kind;
use crate::infra::raster::{orientation_swaps_axes, read_orientation};

#[derive(Debug, Clone, Copy, Default)]
pub struct ImageMeta {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub animated: bool,
    pub has_alpha: bool,
}

pub fn probe_file(path: &Path, kind: Kind) -> ImageMeta {
    match kind {
        Kind::Gif => probe_gif(path),
        Kind::Png => probe_png(path),
        Kind::Webp => probe_webp(path),
        Kind::Jpeg => probe_jpeg(path),
        Kind::Svg => probe_svg(path),
        Kind::Other => ImageMeta::default(),
    }
}

fn apply_orientation_dims(path: &Path, dims: (u32, u32)) -> (u32, u32) {
    if orientation_swaps_axes(read_orientation(path)) {
        (dims.1, dims.0)
    } else {
        dims
    }
}

fn probe_jpeg(path: &Path) -> ImageMeta {
    let mut meta = ImageMeta::default();
    if let Ok((w, h)) = image::image_dimensions(path) {
        let (dw, dh) = apply_orientation_dims(path, (w, h));
        meta.width = Some(dw);
        meta.height = Some(dh);
    }
    meta
}

fn probe_png(path: &Path) -> ImageMeta {
    let mut meta = ImageMeta::default();
    if let Ok((w, h)) = image::image_dimensions(path) {
        let (dw, dh) = apply_orientation_dims(path, (w, h));
        meta.width = Some(dw);
        meta.height = Some(dh);
    }
    meta.has_alpha = png_has_alpha(path);
    meta
}

fn probe_svg(path: &Path) -> ImageMeta {
    let mut meta = ImageMeta {
        has_alpha: true,
        ..ImageMeta::default()
    };
    if let Ok(data) = fs::read(path) {
        let options = usvg::Options {
            default_size: usvg::Size::from_wh(1024.0, 1024.0).unwrap(),
            ..Default::default()
        };
        if let Ok(tree) = usvg::Tree::from_data(&data, &options) {
            let size = tree.size();
            meta.width = Some(size.width().round().max(1.0) as u32);
            meta.height = Some(size.height().round().max(1.0) as u32);
        }
    }
    meta
}

fn probe_gif(path: &Path) -> ImageMeta {
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(_) => return ImageMeta::default(),
    };
    match gif_details(&data) {
        Some(info) => ImageMeta {
            width: info.width,
            height: info.height,
            animated: info.frames > 1,
            has_alpha: info.transparent,
        },
        None => ImageMeta::default(),
    }
}

pub fn probe_webp(path: &Path) -> ImageMeta {
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(_) => return ImageMeta::default(),
    };
    let mut meta = parse_webp_header(&data).unwrap_or_default();
    if meta.width.is_none() || meta.height.is_none() {
        if let Ok((w, h)) = image::image_dimensions(path) {
            meta.width = Some(w);
            meta.height = Some(h);
        }
    }
    if let (Some(w), Some(h)) = (meta.width, meta.height) {
        let (dw, dh) = apply_orientation_dims(path, (w, h));
        meta.width = Some(dw);
        meta.height = Some(dh);
    }
    meta
}

pub fn parse_webp_header(data: &[u8]) -> Option<ImageMeta> {
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"WEBP" {
        return None;
    }
    let mut meta = ImageMeta::default();
    let mut pos = 12usize;
    while pos + 8 <= data.len() {
        let chunk_type = &data[pos..pos + 4];
        let chunk_size = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().ok()?) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.saturating_add(chunk_size).min(data.len());
        let payload = &data[payload_start..payload_end];

        match chunk_type {
            b"VP8X" if payload.len() >= 10 => {
                let flags = payload[0];
                meta.animated = (flags & 0x02) != 0;
                meta.has_alpha = (flags & 0x10) != 0;
                let w = 1 + u32::from_le_bytes([payload[4], payload[5], payload[6], 0]);
                let h = 1 + u32::from_le_bytes([payload[7], payload[8], payload[9], 0]);
                meta.width = Some(w);
                meta.height = Some(h);
            }
            b"ANIM" | b"ANMF" => {
                meta.animated = true;
            }
            b"ALPH" => {
                meta.has_alpha = true;
            }
            b"VP8L" if payload.len() >= 5 && payload[0] == 0x2F => {
                let b1 = u32::from(payload[1]);
                let b2 = u32::from(payload[2]);
                let b3 = u32::from(payload[3]);
                let b4 = u32::from(payload[4]);
                let w = 1 + (b1 | ((b2 & 0x3F) << 8));
                let h = 1 + ((b2 >> 6) | (b3 << 2) | ((b4 & 0x0F) << 10));
                if meta.width.is_none() {
                    meta.width = Some(w);
                    meta.height = Some(h);
                }
                if (b4 & 0x10) != 0 {
                    meta.has_alpha = true;
                }
            }
            b"VP8 "
                if payload.len() >= 10
                    && payload[3] == 0x9D
                    && payload[4] == 0x01
                    && payload[5] == 0x2A
                    && meta.width.is_none() =>
            {
                let w = u16::from_le_bytes([payload[6], payload[7]]) & 0x3FFF;
                let h = u16::from_le_bytes([payload[8], payload[9]]) & 0x3FFF;
                meta.width = Some(u32::from(w));
                meta.height = Some(u32::from(h));
            }
            _ => {}
        }

        let padded = chunk_size + (chunk_size & 1);
        pos = payload_start.saturating_add(padded);
    }
    Some(meta)
}

fn png_has_alpha(path: &Path) -> bool {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(_) => return false,
    };
    let mut header = [0u8; 26];
    if file.read_exact(&mut header).is_err() {
        return false;
    }
    if &header[0..8] != b"\x89PNG\r\n\x1a\n" {
        return false;
    }
    let color = header[25];
    if color == 4 || color == 6 {
        return true;
    }
    let mut buf = [0u8; 8];
    let mut seen = 26u64;
    while seen < 1_048_576 {
        if file.read_exact(&mut buf).is_err() {
            break;
        }
        let len = u32::from_be_bytes(buf[0..4].try_into().unwrap()) as u64;
        let kind = &buf[4..8];
        if kind == b"tRNS" {
            return true;
        }
        if kind == b"IDAT" || kind == b"IEND" {
            break;
        }
        if file.seek(SeekFrom::Current((len + 4) as i64)).is_err() {
            break;
        }
        seen += 12 + len;
    }
    false
}

struct GifInfo {
    width: Option<u32>,
    height: Option<u32>,
    frames: u32,
    transparent: bool,
}

fn gif_details(data: &[u8]) -> Option<GifInfo> {
    if data.len() < 13 || &data[0..3] != b"GIF" {
        return None;
    }
    let width = Some(u32::from(u16::from_le_bytes([data[6], data[7]])));
    let height = Some(u32::from(u16::from_le_bytes([data[8], data[9]])));
    let packed = data[10];
    let mut i = 13usize;
    if packed & 0x80 != 0 {
        i += 3 * (1usize << ((packed & 0x07) + 1));
    }
    let mut frames = 0u32;
    let mut transparent = false;
    while i < data.len() {
        match data[i] {
            0x3B => break,
            0x21 => {
                if i + 1 >= data.len() {
                    break;
                }
                let label = data[i + 1];
                i += 2;
                if label == 0xF9 && i < data.len() {
                    let block = data[i] as usize;
                    if block >= 1 && i + 1 < data.len() && data[i + 1] & 0x01 != 0 {
                        transparent = true;
                    }
                }
                while i < data.len() {
                    let n = data[i] as usize;
                    i += 1;
                    if n == 0 {
                        break;
                    }
                    i = i.saturating_add(n);
                }
            }
            0x2C => {
                frames += 1;
                if i + 10 > data.len() {
                    break;
                }
                let packed = data[i + 9];
                i += 10;
                if packed & 0x80 != 0 {
                    i += 3 * (1usize << ((packed & 0x07) + 1));
                }
                if i >= data.len() {
                    break;
                }
                i += 1;
                while i < data.len() {
                    let n = data[i] as usize;
                    i += 1;
                    if n == 0 {
                        break;
                    }
                    i = i.saturating_add(n);
                }
            }
            _ => break,
        }
    }
    Some(GifInfo {
        width,
        height,
        frames,
        transparent,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_animated_webp_vp8x() {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&22u32.to_le_bytes());
        buf.extend_from_slice(b"WEBP");
        buf.extend_from_slice(b"VP8X");
        buf.extend_from_slice(&10u32.to_le_bytes());
        // flags: ANIM (0x02) | ALPHA (0x10)
        buf.push(0x12);
        buf.extend_from_slice(&[0, 0, 0]);
        // width = 400 (399 LE 24-bit), height = 300 (299 LE 24-bit)
        buf.extend_from_slice(&[0x8F, 0x01, 0x00]);
        buf.extend_from_slice(&[0x2B, 0x01, 0x00]);
        let meta = parse_webp_header(&buf).unwrap();
        assert!(meta.animated);
        assert!(meta.has_alpha);
        assert_eq!(meta.width, Some(400));
        assert_eq!(meta.height, Some(300));
    }

    #[test]
    fn counts_gif_frames_and_dimensions() {
        let mut enc = gif::Encoder::new(Vec::new(), 4, 3, &[0, 0, 0, 255, 255, 255]).unwrap();
        enc.write_frame(&gif::Frame::from_rgb(4, 3, &[255; 36])).unwrap();
        enc.write_frame(&gif::Frame::from_rgb(4, 3, &[0; 36])).unwrap();
        let bytes = enc.into_inner().unwrap();
        let info = gif_details(&bytes).unwrap();
        assert_eq!(info.frames, 2);
        assert_eq!(info.width, Some(4));
        assert_eq!(info.height, Some(3));
    }
}
