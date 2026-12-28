use serde::{Deserialize, Serialize};

use super::error::PareError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutputFormat {
    Original,
    Webp,
    Jpeg,
    Png,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Preset {
    Photo,
    Ui,
    Lossless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Jpeg,
    Png,
    Gif,
    Svg,
    Webp,
    Other,
}

impl Kind {
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => Self::Jpeg,
            "png" => Self::Png,
            "gif" => Self::Gif,
            "svg" => Self::Svg,
            "webp" => Self::Webp,
            _ => Self::Other,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Gif => "gif",
            Self::Svg => "svg",
            Self::Webp => "webp",
            Self::Other => "bin",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileStatus {
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "unchanged")]
    Unchanged,
    #[serde(rename = "first-frame")]
    FirstFrame,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "cancelled")]
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WarningCode {
    AnimatedWebpPassthrough,
    JpegToPngLarger,
    SvgVectorKept,
    ResizeReencode,
    TransformReencode,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileRecord {
    pub input_path: String,
    pub relative_path: String,
    pub input_bytes: u64,
    pub kind: Kind,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub animated: bool,
    pub has_alpha: bool,
    pub zip_session_id: Option<String>,
    pub warning_code: Option<WarningCode>,
    pub error: Option<PareError>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectResult {
    pub files: Vec<FileRecord>,
    pub roots: Vec<String>,
    pub suggested_output: Option<String>,
    pub zip_session_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobRequest {
    pub id: String,
    pub input_path: String,
    pub relative_path: String,
    pub kind: Kind,
    #[serde(default)]
    pub animated: bool,
    #[serde(default)]
    #[allow(dead_code)]
    pub has_alpha: bool,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    pub input_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileUpdate {
    pub batch_id: u64,
    pub id: String,
    pub status: FileStatus,
    pub output_bytes: Option<u64>,
    pub output_width: Option<u32>,
    pub output_height: Option<u32>,
    pub delta_ratio: Option<f64>,
    pub engine: Option<String>,
    pub warning_code: Option<WarningCode>,
    pub error: Option<PareError>,
    pub output_path: Option<String>,
    pub elapsed_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchFinishedPayload {
    pub batch_id: u64,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineInfo {
    pub name: String,
    pub version: Option<String>,
    pub path: Option<String>,
    pub available: bool,
    pub required_for: Vec<OutputFormat>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewImage {
    pub mime: String,
    pub base64: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub bytes: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZipEntry {
    pub path: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashFailure {
    pub path: String,
    pub error: PareError,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashResult {
    pub trashed: Vec<String>,
    pub missing: Vec<String>,
    pub failed: Vec<TrashFailure>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchRequest {
    pub jobs: Vec<JobRequest>,
    pub settings: super::settings::SettingsV2,
    pub output_dir: String,
    pub roots: Vec<String>,
}
