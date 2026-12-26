use super::settings::{ResizeConfig, ResizeMode};

pub fn compute_target_size(width: u32, height: u32, config: ResizeConfig) -> Option<(u32, u32)> {
    if width == 0 || height == 0 {
        return None;
    }
    match config.mode {
        ResizeMode::None => None,
        ResizeMode::MaxWidth => {
            let max_w = config.value.max(1);
            if width <= max_w {
                return None;
            }
            let h = ((u64::from(height) * u64::from(max_w)) as f64 / f64::from(width))
                .round()
                .max(1.0) as u32;
            Some((max_w, h))
        }
        ResizeMode::MaxHeight => {
            let max_h = config.value.max(1);
            if height <= max_h {
                return None;
            }
            let w = ((u64::from(width) * u64::from(max_h)) as f64 / f64::from(height))
                .round()
                .max(1.0) as u32;
            Some((w, max_h))
        }
        ResizeMode::MaxEdge => {
            let max_edge = config.value.max(1);
            let longest = width.max(height);
            if longest <= max_edge {
                return None;
            }
            let scale = f64::from(max_edge) / f64::from(longest);
            let w = (f64::from(width) * scale).round().max(1.0) as u32;
            let h = (f64::from(height) * scale).round().max(1.0) as u32;
            Some((w, h))
        }
        ResizeMode::Percent => {
            let pct = config.value.clamp(10, 100);
            if pct == 100 {
                return None;
            }
            let scale = f64::from(pct) / 100.0;
            let w = (f64::from(width) * scale).round().max(1.0) as u32;
            let h = (f64::from(height) * scale).round().max(1.0) as u32;
            Some((w, h))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_upscales() {
        let cfg = ResizeConfig {
            mode: ResizeMode::MaxWidth,
            value: 2000,
        };
        assert_eq!(compute_target_size(1200, 800, cfg), None);
    }

    #[test]
    fn max_edge_preserves_aspect_ratio() {
        let cfg = ResizeConfig {
            mode: ResizeMode::MaxEdge,
            value: 1600,
        };
        assert_eq!(compute_target_size(2400, 1600, cfg), Some((1600, 1067)));
        assert_eq!(compute_target_size(1600, 2400, cfg), Some((1067, 1600)));
    }

    #[test]
    fn percent_rounds_and_clamps() {
        let cfg = ResizeConfig {
            mode: ResizeMode::Percent,
            value: 50,
        };
        assert_eq!(compute_target_size(1001, 1, cfg), Some((501, 1)));
        assert_eq!(
            compute_target_size(100, 100, ResizeConfig { mode: ResizeMode::Percent, value: 100 }),
            None
        );
    }
}
