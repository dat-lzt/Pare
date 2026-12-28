use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    OutputDirEmpty,
    OutputNestedInInput,
    OutputPathEscape,
    NoProcessableJobs,
    BatchAlreadyRunning,
    BatchNotRunning,
    FileNotFound,
    PermissionDenied,
    DiskFull,
    TempDirFailed,
    ImageUnreadable,
    UnsupportedFormat,
    AnimatedToStaticBlocked,
    AnimatedWebpUnsupported,
    EngineMissing,
    EngineFailed,
    EngineTimeout,
    EncodeInvalidOutput,
    ZipOpenFailed,
    ZipTooLarge,
    ZipPathUnsafe,
    ZipEmpty,
    ZipCreateFailed,
    PreviewUnsupported,
    PreviewTooLarge,
    OpenPathFailed,
    TrashFailed,
    InvalidPath,
    IoError,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PareError {
    pub code: ErrorCode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub retryable: bool,
}

impl PareError {
    pub fn new(code: ErrorCode) -> Self {
        Self {
            code,
            engine: None,
            detail: None,
            retryable: default_retryable(code),
        }
    }

    pub fn with_engine(mut self, engine: impl Into<String>) -> Self {
        self.engine = Some(engine.into());
        self
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

fn default_retryable(code: ErrorCode) -> bool {
    matches!(
        code,
        ErrorCode::EngineFailed
            | ErrorCode::EngineTimeout
            | ErrorCode::EncodeInvalidOutput
            | ErrorCode::PermissionDenied
            | ErrorCode::DiskFull
            | ErrorCode::TempDirFailed
            | ErrorCode::TrashFailed
            | ErrorCode::IoError
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_serializes_screaming_snake_code() {
        let err = PareError::new(ErrorCode::EngineTimeout).with_engine("zopflipng");
        let json = serde_json::to_value(&err).unwrap();
        assert_eq!(json["code"], "ENGINE_TIMEOUT");
        assert_eq!(json["engine"], "zopflipng");
        assert_eq!(json["retryable"], true);
        assert!(json.get("detail").is_none());
    }
}
