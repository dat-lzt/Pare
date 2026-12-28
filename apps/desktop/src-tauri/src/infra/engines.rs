use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::types::{EngineInfo, OutputFormat};

#[cfg(target_os = "macos")]
const IMAGEOPTIM_ENGINES: &str =
    "/Applications/ImageOptim.app/Contents/Frameworks/ImageOptimGPL.framework/Versions/A/Resources";

pub const ALL_ENGINES: &[&str] = &[
    "cwebp",
    "gif2webp",
    "cjpeg",
    "oxipng",
    "pngquant",
    "zopflipng",
    "jpegtran",
    "jpegoptim",
    "gifsicle",
    "svgcleaner",
];

#[derive(Clone, Default)]
pub struct EngineSet;

impl EngineSet {
    pub fn find(&self, name: &str) -> Option<PathBuf> {
        let file_name = if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_string()
        };
        for dir in candidate_dirs() {
            let path = dir.join(&file_name);
            if path.is_file() {
                return Some(path);
            }
        }
        None
    }

    pub fn require(&self, name: &str) -> Result<PathBuf, PareError> {
        self.find(name)
            .ok_or_else(|| PareError::new(ErrorCode::EngineMissing).with_engine(name))
    }

    pub fn status(&self) -> Vec<EngineInfo> {
        ALL_ENGINES
            .iter()
            .map(|&name| {
                let path = self.find(name);
                let version = path.as_deref().and_then(version_of);
                EngineInfo {
                    name: name.to_string(),
                    available: path.is_some(),
                    version,
                    path: path.map(|p| p.to_string_lossy().to_string()),
                    required_for: required_formats(name),
                }
            })
            .collect()
    }
}

fn required_formats(name: &str) -> Vec<OutputFormat> {
    match name {
        "cwebp" | "gif2webp" => vec![OutputFormat::Webp],
        "cjpeg" => vec![OutputFormat::Jpeg],
        "oxipng" => vec![OutputFormat::Original, OutputFormat::Png],
        "pngquant" | "zopflipng" | "jpegtran" | "jpegoptim" | "gifsicle" | "svgcleaner" => {
            vec![OutputFormat::Original]
        }
        _ => Vec::new(),
    }
}

fn candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(custom) = std::env::var_os("PARE_ENGINES") {
        dirs.push(PathBuf::from(custom));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs.push(dir.join("engines"));
            #[cfg(target_os = "macos")]
            {
                dirs.push(dir.join("../Resources/engines"));
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        dirs.push(PathBuf::from(IMAGEOPTIM_ENGINES));
    }
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    #[cfg(target_os = "macos")]
    {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
    }
    dirs
}

fn version_of(path: &Path) -> Option<String> {
    for flag in ["-version", "--version", "-V"] {
        let output = Command::new(path)
            .arg(flag)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .ok()?;
        let mut text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if text.is_empty() {
            text = String::from_utf8_lossy(&output.stderr).trim().to_string();
        }
        if let Some(line) = text.lines().next() {
            let line = line.trim();
            if !line.is_empty() && !line.to_ascii_lowercase().starts_with("usage") {
                return Some(line.to_string());
            }
        }
    }
    None
}
