use super::settings::SettingsV2;
use super::types::Preset;

pub fn gifsicle_lossy_level(quality: u8) -> u32 {
    let q = u32::from(quality.min(100));
    ((100 - q) * 3).div_ceil(2)
}

pub fn effective_lossy_quality(settings: &SettingsV2) -> u8 {
    if settings.quality.enabled && settings.preset != Preset::Lossless {
        settings.quality.value.clamp(1, 100)
    } else {
        80
    }
}

pub fn effective_webp_quality(settings: &SettingsV2) -> Option<u8> {
    if settings.preset == Preset::Lossless {
        return None;
    }
    if settings.quality.enabled {
        return Some(settings.quality.value.clamp(1, 100));
    }
    match settings.preset {
        Preset::Photo => Some(85),
        Preset::Ui => None,
        Preset::Lossless => None,
    }
}

pub fn effective_jpeg_quality(settings: &SettingsV2) -> u8 {
    if settings.preset == Preset::Lossless {
        return 100;
    }
    if settings.quality.enabled {
        return settings.quality.value.clamp(1, 100);
    }
    85
}

pub fn pngquant_range(quality: u8) -> (u8, u8) {
    let min_q = quality.clamp(1, 95);
    (min_q, 100)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::settings::QualityOverrides;

    #[test]
    fn gifsicle_formula_matches_spec() {
        assert_eq!(gifsicle_lossy_level(80), 30);
        assert_eq!(gifsicle_lossy_level(100), 0);
        assert_eq!(gifsicle_lossy_level(99), 2);
    }

    #[test]
    fn custom_quality_overrides_preset_when_enabled() {
        let mut s = SettingsV2 {
            preset: Preset::Ui,
            ..Default::default()
        };
        assert_eq!(effective_webp_quality(&s), None);
        s.quality = QualityOverrides { enabled: true, value: 72 };
        assert_eq!(effective_webp_quality(&s), Some(72));
        assert_eq!(effective_jpeg_quality(&s), 72);
        assert_eq!(effective_lossy_quality(&s), 72);
    }

    #[test]
    fn lossless_overrides_quality_slider() {
        let s = SettingsV2 {
            preset: Preset::Lossless,
            quality: QualityOverrides { enabled: true, value: 60 },
            ..Default::default()
        };
        assert_eq!(effective_webp_quality(&s), None);
        assert_eq!(effective_jpeg_quality(&s), 100);
    }
}
