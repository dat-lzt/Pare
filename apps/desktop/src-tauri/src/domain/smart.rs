use super::settings::{ControlMode, EngineToggles, QualityOverrides, SettingsV2, SmartGoal, SmartStrength};
use super::types::{Kind, OutputFormat, Preset};

pub fn resolve_settings(
    base: &SettingsV2,
    kind: Kind,
    has_alpha: bool,
    animated: bool,
) -> SettingsV2 {
    if base.control_mode != ControlMode::Smart {
        return base.clone().normalized();
    }

    let mut resolved = base.clone();
    resolved.engines = EngineToggles::default();

    match base.smart.goal {
        SmartGoal::Smaller => {
            resolved.output_format = OutputFormat::Webp;
            resolved.lossy = false;
            let is_graphic = has_alpha || matches!(kind, Kind::Png | Kind::Svg) || (kind == Kind::Gif && !animated);
            match (is_graphic, base.smart.strength) {
                (true, SmartStrength::Compact) => {
                    resolved.preset = Preset::Photo;
                    resolved.quality = QualityOverrides { enabled: true, value: 75 };
                }
                (true, SmartStrength::Balanced) => {
                    resolved.preset = Preset::Ui;
                    resolved.quality = QualityOverrides { enabled: false, value: 85 };
                }
                (true, SmartStrength::High) => {
                    resolved.preset = Preset::Lossless;
                    resolved.quality = QualityOverrides { enabled: false, value: 92 };
                }
                (false, SmartStrength::Compact) => {
                    resolved.preset = Preset::Photo;
                    resolved.quality = QualityOverrides { enabled: true, value: 75 };
                }
                (false, SmartStrength::Balanced) => {
                    resolved.preset = Preset::Photo;
                    resolved.quality = QualityOverrides { enabled: true, value: 85 };
                }
                (false, SmartStrength::High) => {
                    resolved.preset = Preset::Photo;
                    resolved.quality = QualityOverrides { enabled: true, value: 92 };
                }
            }
        }
        SmartGoal::Original => {
            resolved.output_format = OutputFormat::Original;
            match base.smart.strength {
                SmartStrength::High => {
                    resolved.preset = Preset::Lossless;
                    resolved.lossy = false;
                    resolved.quality = QualityOverrides { enabled: false, value: 92 };
                }
                SmartStrength::Balanced => {
                    resolved.preset = Preset::Photo;
                    resolved.lossy = matches!(kind, Kind::Jpeg | Kind::Gif);
                    resolved.quality = QualityOverrides { enabled: true, value: 82 };
                }
                SmartStrength::Compact => {
                    resolved.preset = Preset::Photo;
                    resolved.lossy = true;
                    resolved.quality = QualityOverrides { enabled: true, value: 75 };
                }
            }
        }
        SmartGoal::Compatible => {
            resolved.output_format = OutputFormat::Jpeg;
            resolved.lossy = false;
            resolved.preset = Preset::Photo;
            resolved.quality = QualityOverrides {
                enabled: true,
                value: match base.smart.strength {
                    SmartStrength::Compact => 75,
                    SmartStrength::Balanced => 85,
                    SmartStrength::High => 94,
                },
            };
        }
    }

    resolved.normalized()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::settings::SmartConfig;

    #[test]
    fn smart_routes_alpha_png_to_ui_near_lossless() {
        let base = SettingsV2 {
            control_mode: ControlMode::Smart,
            smart: SmartConfig {
                goal: SmartGoal::Smaller,
                strength: SmartStrength::Balanced,
            },
            ..Default::default()
        };
        let eff = resolve_settings(&base, Kind::Png, true, false);
        assert_eq!(eff.output_format, OutputFormat::Webp);
        assert_eq!(eff.preset, Preset::Ui);
        assert!(!eff.quality.enabled);
    }

    #[test]
    fn smart_routes_photo_jpeg_to_q85_webp() {
        let base = SettingsV2::default();
        let eff = resolve_settings(&base, Kind::Jpeg, false, false);
        assert_eq!(eff.output_format, OutputFormat::Webp);
        assert_eq!(eff.preset, Preset::Photo);
        assert!(eff.quality.enabled);
        assert_eq!(eff.quality.value, 85);
    }

    #[test]
    fn smart_original_balanced_keeps_png_lossless() {
        let base = SettingsV2 {
            control_mode: ControlMode::Smart,
            smart: SmartConfig {
                goal: SmartGoal::Original,
                strength: SmartStrength::Balanced,
            },
            ..Default::default()
        };
        let png = resolve_settings(&base, Kind::Png, true, false);
        assert!(!png.lossy);
        let jpg = resolve_settings(&base, Kind::Jpeg, false, false);
        assert!(jpg.lossy);
        assert_eq!(jpg.quality.value, 82);
    }

    #[test]
    fn pro_mode_preserves_manual_settings() {
        let base = SettingsV2 {
            control_mode: ControlMode::Pro,
            output_format: OutputFormat::Png,
            preset: Preset::Lossless,
            ..Default::default()
        };
        let eff = resolve_settings(&base, Kind::Jpeg, false, false);
        assert_eq!(eff.output_format, OutputFormat::Png);
        assert_eq!(eff.preset, Preset::Lossless);
    }
}
