use super::error::ErrorCode;
use super::resize::compute_target_size;
use super::settings::SettingsV2;
use super::types::{Kind, OutputFormat, WarningCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    Unsupported,
    Fail(ErrorCode),
    Passthrough(WarningCode),
    Optimize {
        kind: Kind,
        warning: Option<WarningCode>,
    },
    Transcode {
        to: OutputFormat,
        first_frame: bool,
        target_size: Option<(u32, u32)>,
        warning: Option<WarningCode>,
    },
}

pub fn decide(
    kind: Kind,
    animated: bool,
    width: Option<u32>,
    height: Option<u32>,
    settings: &SettingsV2,
) -> Plan {
    if kind == Kind::Other {
        return Plan::Unsupported;
    }

    let requested_resize = match (width, height) {
        (Some(w), Some(h)) => compute_target_size(w, h, settings.resize),
        _ => None,
    };

    let has_flip = settings.flip.is_any();

    if kind == Kind::Webp && animated {
        if has_flip {
            return Plan::Fail(ErrorCode::AnimatedWebpUnsupported);
        }
        return match settings.output_format {
            OutputFormat::Original | OutputFormat::Webp => {
                Plan::Passthrough(WarningCode::AnimatedWebpPassthrough)
            }
            OutputFormat::Jpeg | OutputFormat::Png => {
                Plan::Fail(ErrorCode::AnimatedWebpUnsupported)
            }
        };
    }

    match settings.output_format {
        OutputFormat::Original => {
            if kind == Kind::Svg {
                if has_flip {
                    return Plan::Transcode {
                        to: OutputFormat::Original,
                        first_frame: false,
                        target_size: None,
                        warning: Some(WarningCode::TransformReencode),
                    };
                }
                let warning = if settings.resize.mode != super::settings::ResizeMode::None {
                    Some(WarningCode::SvgVectorKept)
                } else {
                    None
                };
                return Plan::Optimize { kind, warning };
            }
            if requested_resize.is_some() || has_flip {
                let to = match kind {
                    Kind::Jpeg => OutputFormat::Jpeg,
                    Kind::Png => OutputFormat::Png,
                    Kind::Webp => OutputFormat::Webp,
                    Kind::Gif | Kind::Svg | Kind::Other => OutputFormat::Original,
                };
                let warning = if has_flip {
                    Some(WarningCode::TransformReencode)
                } else {
                    Some(WarningCode::ResizeReencode)
                };
                return Plan::Transcode {
                    to,
                    first_frame: false,
                    target_size: requested_resize,
                    warning,
                };
            }
            Plan::Optimize { kind, warning: None }
        }
        OutputFormat::Jpeg | OutputFormat::Png
            if kind == Kind::Gif && animated && !settings.gif_first_frame =>
        {
            Plan::Fail(ErrorCode::AnimatedToStaticBlocked)
        }
        OutputFormat::Jpeg | OutputFormat::Png if kind == Kind::Gif && animated => Plan::Transcode {
            to: settings.output_format,
            first_frame: true,
            target_size: requested_resize,
            warning: None,
        },
        other => {
            let warning = if kind == Kind::Jpeg && other == OutputFormat::Png {
                Some(WarningCode::JpegToPngLarger)
            } else {
                None
            };
            Plan::Transcode {
                to: other,
                first_frame: false,
                target_size: requested_resize,
                warning,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::settings::{ResizeConfig, ResizeMode};

    #[test]
    fn animated_webp_passthrough_and_blocks_static() {
        let mut s = SettingsV2 {
            output_format: OutputFormat::Webp,
            ..Default::default()
        };
        assert_eq!(
            decide(Kind::Webp, true, Some(400), Some(300), &s),
            Plan::Passthrough(WarningCode::AnimatedWebpPassthrough)
        );
        s.output_format = OutputFormat::Jpeg;
        assert_eq!(
            decide(Kind::Webp, true, Some(400), Some(300), &s),
            Plan::Fail(ErrorCode::AnimatedWebpUnsupported)
        );
    }

    #[test]
    fn resize_in_original_triggers_single_reencode() {
        let s = SettingsV2 {
            output_format: OutputFormat::Original,
            resize: ResizeConfig {
                mode: ResizeMode::MaxWidth,
                value: 1000,
            },
            ..Default::default()
        };
        assert_eq!(
            decide(Kind::Jpeg, false, Some(2000), Some(1000), &s),
            Plan::Transcode {
                to: OutputFormat::Jpeg,
                first_frame: false,
                target_size: Some((1000, 500)),
                warning: Some(WarningCode::ResizeReencode),
            }
        );
    }

    #[test]
    fn animated_gif_blocks_until_first_frame_enabled() {
        let mut s = SettingsV2 {
            output_format: OutputFormat::Jpeg,
            ..Default::default()
        };
        assert_eq!(
            decide(Kind::Gif, true, Some(200), Some(200), &s),
            Plan::Fail(ErrorCode::AnimatedToStaticBlocked)
        );
        s.gif_first_frame = true;
        assert_eq!(
            decide(Kind::Gif, true, Some(200), Some(200), &s),
            Plan::Transcode {
                to: OutputFormat::Jpeg,
                first_frame: true,
                target_size: None,
                warning: None,
            }
        );
    }

    #[test]
    fn jpeg_to_png_emits_warning() {
        let s = SettingsV2 {
            output_format: OutputFormat::Png,
            ..Default::default()
        };
        assert_eq!(
            decide(Kind::Jpeg, false, Some(800), Some(600), &s),
            Plan::Transcode {
                to: OutputFormat::Png,
                first_frame: false,
                target_size: None,
                warning: Some(WarningCode::JpegToPngLarger),
            }
        );
    }

    #[test]
    fn original_svg_keeps_vector_when_resize_on() {
        let s = SettingsV2 {
            output_format: OutputFormat::Original,
            resize: ResizeConfig {
                mode: ResizeMode::MaxWidth,
                value: 512,
            },
            ..Default::default()
        };
        assert_eq!(
            decide(Kind::Svg, false, Some(1024), Some(1024), &s),
            Plan::Optimize {
                kind: Kind::Svg,
                warning: Some(WarningCode::SvgVectorKept),
            }
        );
    }
}
