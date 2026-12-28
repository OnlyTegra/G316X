use super::{hsv_to_rgb_f32, rgb_f32_to_u8, Effect, EffectContext, EffectParams, LedSpatialInfo};
use crate::state::RgbColor;

pub struct RainbowFullEffect;

pub fn sample_rainbow_full_f32(ctx: &EffectContext) -> (f32, f32, f32) {
    hsv_to_rgb_f32(ctx.phase_deg.rem_euclid(360.0), 1.0, 1.0)
}

pub fn sample_rainbow_full(ctx: &EffectContext) -> RgbColor {
    rgb_f32_to_u8(sample_rainbow_full_f32(ctx))
}

impl Effect for RainbowFullEffect {
    fn name(&self) -> &'static str {
        "rainbow_full"
    }

    fn sample(
        &self,
        _led: LedSpatialInfo,
        ctx: &EffectContext,
        _params: &EffectParams,
    ) -> RgbColor {
        sample_rainbow_full(ctx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::led_spatial_info;
    use crate::state::{hsv_to_rgb, LedIndex};

    #[test]
    fn test_spatial_invariance() {
        let effect = RainbowFullEffect;
        let params = EffectParams::default();
        let ctx = EffectContext {
            phase_deg: 120.0,
            time_secs: 1.5,
            speed_deg_per_sec: 90.0,
        };

        let key_a = effect.sample(led_spatial_info(LedIndex::Key(0)), &ctx, &params);
        let key_last = effect.sample(led_spatial_info(LedIndex::Key(96)), &ctx, &params);
        let bar_first = effect.sample(led_spatial_info(LedIndex::LightBar(0)), &ctx, &params);
        let bar_last = effect.sample(led_spatial_info(LedIndex::LightBar(29)), &ctx, &params);

        let expected = hsv_to_rgb(120.0, 1.0, 1.0);
        assert_eq!(key_a, expected);
        assert_eq!(key_last, expected);
        assert_eq!(bar_first, expected);
        assert_eq!(bar_last, expected);
    }

    #[test]
    fn test_color_advances_with_phase() {
        let c0 = sample_rainbow_full(&EffectContext {
            phase_deg: 0.0,
            time_secs: 0.0,
            speed_deg_per_sec: 90.0,
        });
        let c1 = sample_rainbow_full(&EffectContext {
            phase_deg: 120.0,
            time_secs: 1.0,
            speed_deg_per_sec: 90.0,
        });
        let c2 = sample_rainbow_full(&EffectContext {
            phase_deg: 240.0,
            time_secs: 2.0,
            speed_deg_per_sec: 90.0,
        });
        let c_wrap = sample_rainbow_full(&EffectContext {
            phase_deg: 360.0,
            time_secs: 3.0,
            speed_deg_per_sec: 90.0,
        });

        assert_ne!(c0, c1);
        assert_ne!(c1, c2);
        assert_eq!(c0, c_wrap);
        assert_eq!(c0, RgbColor::new(255, 0, 0));
        assert_eq!(c1, RgbColor::new(0, 255, 0));
        assert_eq!(c2, RgbColor::new(0, 0, 255));
    }
}
