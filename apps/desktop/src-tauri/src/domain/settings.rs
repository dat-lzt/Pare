use serde::{Deserialize, Serialize};

use super::types::{OutputFormat, Preset};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en")]
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ControlMode {
    #[default]
    Smart,
    Pro,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SmartGoal {
    #[default]
    Smaller,
    Original,
    Compatible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SmartStrength {
    Compact,
    #[default]
    Balanced,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SmartConfig {
    #[serde(default)]
    pub goal: SmartGoal,
    #[serde(default)]
    pub strength: SmartStrength,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FlipConfig {
    #[serde(default)]
    pub horizontal: bool,
    #[serde(default)]
    pub vertical: bool,
}

impl FlipConfig {
    pub fn is_any(self) -> bool {
        self.horizontal || self.vertical
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ResizeMode {
    #[default]
    None,
    MaxWidth,
    MaxHeight,
    MaxEdge,
    Percent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResizeConfig {
    #[serde(default)]
    pub mode: ResizeMode,
    #[serde(default = "default_resize_value")]
    pub value: u32,
}

fn default_resize_value() -> u32 {
    1920
}

impl Default for ResizeConfig {
    fn default() -> Self {
        Self {
            mode: ResizeMode::None,
            value: default_resize_value(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityOverrides {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_quality_value")]
    pub value: u8,
}

fn default_quality_value() -> u8 {
    85
}

impl Default for QualityOverrides {
    fn default() -> Self {
        Self {
            enabled: false,
            value: default_quality_value(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineToggles {
    #[serde(default = "default_true")]
    pub oxipng: bool,
    #[serde(default = "default_true")]
    pub pngquant: bool,
    #[serde(default)]
    pub zopflipng: bool,
    #[serde(default = "default_true")]
    pub jpegtran: bool,
    #[serde(default = "default_true")]
    pub jpegoptim: bool,
    #[serde(default = "default_true")]
    pub gifsicle: bool,
    #[serde(default = "default_true")]
    pub svgcleaner: bool,
}

fn default_true() -> bool {
    true
}

impl Default for EngineToggles {
    fn default() -> Self {
        Self {
            oxipng: true,
            pngquant: true,
            zopflipng: false,
            jpegtran: true,
            jpegoptim: true,
            gifsicle: true,
            svgcleaner: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsV2 {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub control_mode: ControlMode,
    #[serde(default)]
    pub smart: SmartConfig,
    #[serde(default = "default_output_format")]
    pub output_format: OutputFormat,
    #[serde(default = "default_preset")]
    pub preset: Preset,
    #[serde(default)]
    pub lossy: bool,
    #[serde(default)]
    pub quality: QualityOverrides,
    #[serde(default)]
    pub resize: ResizeConfig,
    #[serde(default)]
    pub flip: FlipConfig,
    #[serde(default)]
    pub engines: EngineToggles,
    #[serde(default = "default_concurrency")]
    pub concurrency: u8,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default)]
    pub gif_first_frame: bool,
    #[serde(default)]
    pub debug_log: bool,
    #[serde(default)]
    pub appearance: Appearance,
    #[serde(default)]
    pub language: Language,
}

fn default_schema_version() -> u32 {
    2
}
fn default_output_format() -> OutputFormat {
    OutputFormat::Webp
}
fn default_preset() -> Preset {
    Preset::Photo
}
fn default_concurrency() -> u8 {
    4
}
fn default_timeout_secs() -> u64 {
    60
}

impl Default for SettingsV2 {
    fn default() -> Self {
        Self {
            schema_version: 2,
            control_mode: ControlMode::Smart,
            smart: SmartConfig::default(),
            output_format: OutputFormat::Webp,
            preset: Preset::Photo,
            lossy: false,
            quality: QualityOverrides::default(),
            resize: ResizeConfig::default(),
            flip: FlipConfig::default(),
            engines: EngineToggles::default(),
            concurrency: 4,
            timeout_secs: 60,
            gif_first_frame: false,
            debug_log: false,
            appearance: Appearance::System,
            language: Language::System,
        }
    }
}

impl SettingsV2 {
    pub fn normalized(mut self) -> Self {
        self.schema_version = 2;
        self.concurrency = self.concurrency.clamp(1, 8);
        self.timeout_secs = self.timeout_secs.clamp(10, 300);
        self.quality.value = self.quality.value.clamp(1, 100);
        self.resize.value = match self.resize.mode {
            ResizeMode::Percent => self.resize.value.clamp(10, 100),
            _ => self.resize.value.clamp(1, 16_384),
        };
        if self.preset == Preset::Lossless {
            self.lossy = false;
            self.quality.enabled = false;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_v1_json_cleanly() {
        let v1 = r#"{
            "outputFormat": "original",
            "preset": "photo",
            "lossy": true,
            "engines": { "oxipng": false },
            "concurrency": 99,
            "gifFirstFrame": true,
            "debugLog": false
        }"#;
        let parsed: SettingsV2 = serde_json::from_str(v1).unwrap();
        let norm = parsed.normalized();
        assert_eq!(norm.schema_version, 2);
        assert_eq!(norm.concurrency, 8);
        assert_eq!(norm.timeout_secs, 60);
        assert!(!norm.quality.enabled);
        assert_eq!(norm.quality.value, 85);
        assert_eq!(norm.resize.mode, ResizeMode::None);
        assert!(!norm.engines.oxipng);
        assert!(!norm.engines.zopflipng);
        assert!(norm.engines.jpegtran);
        assert!(norm.gif_first_frame);
    }

    #[test]
    fn lossless_forces_lossy_and_custom_quality_off() {
        let s = SettingsV2 {
            preset: Preset::Lossless,
            lossy: true,
            quality: QualityOverrides { enabled: true, value: 70 },
            ..Default::default()
        };
        let norm = s.normalized();
        assert!(!norm.lossy);
        assert!(!norm.quality.enabled);
    }
}
