use super::{
    hsv_to_rgb_f32, rgb_f32_to_u8, Effect, EffectContext, EffectParams, LedSpatialInfo,
    WaveDirection, DEFAULT_WAVE_WIDTH, MAX_WAVE_WIDTH, MIN_WAVE_WIDTH,
};
use crate::state::RgbColor;

pub struct ColorWaveEffect;

pub fn sample_color_wave_f32(
    led: LedSpatialInfo,
    ctx: &EffectContext,
    params: &EffectParams,
) -> (f32, f32, f32) {
    let wave_width = if params.wave_width.is_finite() {
        params.wave_width.clamp(MIN_WAVE_WIDTH, MAX_WAVE_WIDTH)
    } else {
        DEFAULT_WAVE_WIDTH
    };

    let hue = match params.direction {
        WaveDirection::LeftToRight => {
            let offset_deg = (led.nx * 360.0) / wave_width;
            ctx.phase_deg - offset_deg
        }
        WaveDirection::RightToLeft => {
            let offset_deg = (led.nx * 360.0) / wave_width;
            ctx.phase_deg + offset_deg
        }
        WaveDirection::TopToBottom => {
            let offset_deg = (led.ny * 360.0) / wave_width;
            ctx.phase_deg - offset_deg
        }
        WaveDirection::BottomToTop => {
            let offset_deg = (led.ny * 360.0) / wave_width;
            ctx.phase_deg + offset_deg
        }
        WaveDirection::CenterOut => {
            let offset_deg = (led.radial_norm * 360.0) / wave_width;
            ctx.phase_deg - offset_deg
        }
        WaveDirection::OutsideIn => {
            let offset_deg = (led.radial_norm * 360.0) / wave_width;
            ctx.phase_deg + offset_deg
        }
    };

    hsv_to_rgb_f32(hue.rem_euclid(360.0), 1.0, 1.0)
}

pub fn sample_color_wave(
    led: LedSpatialInfo,
    ctx: &EffectContext,
    params: &EffectParams,
) -> RgbColor {
    rgb_f32_to_u8(sample_color_wave_f32(led, ctx, params))
}

impl Effect for ColorWaveEffect {
    fn name(&self) -> &'static str {
        "color_wave"
    }

    fn sample(
        &self,
        led: LedSpatialInfo,
        ctx: &EffectContext,
        params: &EffectParams,
    ) -> RgbColor {
        sample_color_wave(led, ctx, params)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::KeyLayout;
    use crate::state::hsv_to_rgb;

    fn make_led(nx: f32, ny: f32) -> LedSpatialInfo {
        let layout = KeyLayout::global();
        let x = nx * layout.width;
        let y = ny * layout.height;
        let radial_norm =
            ((x - layout.center_x).hypot(y - layout.center_y) / layout.half_diagonal)
                .clamp(0.0, 1.0);
        LedSpatialInfo {
            slot: 0,
            index: 0,
            is_light_bar: false,
            x,
            y,
            nx,
            ny,
            radial_norm,
        }
    }

    fn make_ctx(phase_deg: f32) -> EffectContext {
        EffectContext {
            phase_deg,
            time_secs: 0.0,
            speed_deg_per_sec: 90.0,
        }
    }

    #[test]
    fn test_left_to_right_and_right_to_left_are_reversed() {
        let left = make_led(0.0, 0.5);
        let right = make_led(0.25, 0.5);
        let ctx = make_ctx(90.0);

        let params_ltr = EffectParams {
            direction: WaveDirection::LeftToRight,
            wave_width: 1.0,
            ..EffectParams::default()
        };
        let params_rtl = EffectParams {
            direction: WaveDirection::RightToLeft,
            wave_width: 1.0,
            ..EffectParams::default()
        };

        // At nx = 0.0, offset = 0 so both equal phase_deg = 90.0
        assert_eq!(
            sample_color_wave(left, &ctx, &params_ltr),
            hsv_to_rgb(90.0, 1.0, 1.0)
        );
        assert_eq!(
            sample_color_wave(left, &ctx, &params_rtl),
            hsv_to_rgb(90.0, 1.0, 1.0)
        );

        // At nx = 0.25 with wave_width = 1.0, offset = 90 deg:
        // LTR: 90 - 90 = 0 (red), RTL: 90 + 90 = 180 (cyan)
        assert_eq!(
            sample_color_wave(right, &ctx, &params_ltr),
            hsv_to_rgb(0.0, 1.0, 1.0)
        );
        assert_eq!(
            sample_color_wave(right, &ctx, &params_rtl),
            hsv_to_rgb(180.0, 1.0, 1.0)
        );
    }

    #[test]
    fn test_top_to_bottom_and_bottom_to_top() {
        let top = make_led(0.5, 0.0);
        let mid = make_led(0.5, 1.0 / 3.0);
        let ctx = make_ctx(120.0);

        let params_ttb = EffectParams {
            direction: WaveDirection::TopToBottom,
            wave_width: 1.0,
            ..EffectParams::default()
        };
        let params_btt = EffectParams {
            direction: WaveDirection::BottomToTop,
            wave_width: 1.0,
            ..EffectParams::default()
        };

        assert_eq!(
            sample_color_wave(top, &ctx, &params_ttb),
            hsv_to_rgb(120.0, 1.0, 1.0)
        );
        assert_eq!(
            sample_color_wave(top, &ctx, &params_btt),
            hsv_to_rgb(120.0, 1.0, 1.0)
        );
        // offset = 120 deg: TTB -> 0 (red), BTT -> 240 (blue)
        assert_eq!(
            sample_color_wave(mid, &ctx, &params_ttb),
            hsv_to_rgb(0.0, 1.0, 1.0)
        );
        assert_eq!(
            sample_color_wave(mid, &ctx, &params_btt),
            hsv_to_rgb(240.0, 1.0, 1.0)
        );
    }

    #[test]
    fn test_center_out_and_outside_in() {
        let center = make_led(0.5, 0.5);
        let corner_tl = make_led(0.0, 0.0);
        let corner_br = make_led(1.0, 1.0);
        let ctx = make_ctx(60.0);

        let params_out = EffectParams {
            direction: WaveDirection::CenterOut,
            wave_width: 2.0,
            ..EffectParams::default()
        };
        let params_in = EffectParams {
            direction: WaveDirection::OutsideIn,
            wave_width: 2.0,
            ..EffectParams::default()
        };

        // Symmetry: opposite corners produce identical colors
        assert_eq!(
            sample_color_wave(corner_tl, &ctx, &params_out),
            sample_color_wave(corner_br, &ctx, &params_out)
        );
        assert_eq!(
            sample_color_wave(corner_tl, &ctx, &params_in),
            sample_color_wave(corner_br, &ctx, &params_in)
        );

        // Center has zero offset
        assert_eq!(
            sample_color_wave(center, &ctx, &params_out),
            hsv_to_rgb(60.0, 1.0, 1.0)
        );
        // Corner has dist = 1.0; with wave_width = 2.0, offset = 180 deg
        assert_eq!(
            sample_color_wave(corner_tl, &ctx, &params_out),
            hsv_to_rgb(240.0, 1.0, 1.0)
        );
        assert_eq!(
            sample_color_wave(corner_tl, &ctx, &params_in),
            hsv_to_rgb(240.0, 1.0, 1.0)
        );

        // With wave_width = 3.0, offset = 120 deg: out -> 300, in -> 180
        let params_out_3 = EffectParams {
            wave_width: 3.0,
            ..params_out
        };
        let params_in_3 = EffectParams {
            wave_width: 3.0,
            ..params_in
        };
        assert_eq!(
            sample_color_wave(corner_tl, &ctx, &params_out_3),
            hsv_to_rgb(300.0, 1.0, 1.0)
        );
        assert_eq!(
            sample_color_wave(corner_tl, &ctx, &params_in_3),
            hsv_to_rgb(180.0, 1.0, 1.0)
        );
    }

    #[test]
    fn test_wave_width_scaling_and_clamping() {
        let led = make_led(0.5, 0.5);
        let ctx = make_ctx(0.0);

        // RightToLeft: offset = (0.5 * 360) / wave_width = 180 / wave_width
        let w_wide = EffectParams {
            direction: WaveDirection::RightToLeft,
            wave_width: 1.5,
            ..EffectParams::default()
        };
        assert_eq!(
            sample_color_wave(led, &ctx, &w_wide),
            hsv_to_rgb(120.0, 1.0, 1.0)
        );

        let w_narrow = EffectParams {
            direction: WaveDirection::RightToLeft,
            wave_width: 0.75,
            ..EffectParams::default()
        };
        assert_eq!(
            sample_color_wave(led, &ctx, &w_narrow),
            hsv_to_rgb(240.0, 1.0, 1.0)
        );

        // Non-finite wave_width falls back to DEFAULT_WAVE_WIDTH (1.0 -> offset 180)
        let w_nan = EffectParams {
            direction: WaveDirection::RightToLeft,
            wave_width: f32::NAN,
            ..EffectParams::default()
        };
        assert_eq!(
            sample_color_wave(led, &ctx, &w_nan),
            hsv_to_rgb(180.0, 1.0, 1.0)
        );
    }

    #[test]
    fn test_center_out_physical_circular_symmetry() {
        let layout = KeyLayout::global();
        let r = 2.0_f32;
        let make_phys = |x: f32, y: f32| LedSpatialInfo {
            slot: 0,
            index: 0,
            is_light_bar: false,
            x,
            y,
            nx: (x / layout.width).clamp(0.0, 1.0),
            ny: (y / layout.height).clamp(0.0, 1.0),
            radial_norm: ((x - layout.center_x).hypot(y - layout.center_y) / layout.half_diagonal)
                .clamp(0.0, 1.0),
        };

        let horiz = make_phys(layout.center_x + r, layout.center_y);
        let vert = make_phys(layout.center_x, layout.center_y + r);
        assert!((horiz.radial_norm - vert.radial_norm).abs() < 1e-6);

        let ctx = make_ctx(150.0);
        let params_out = EffectParams {
            direction: WaveDirection::CenterOut,
            wave_width: 1.0,
            ..EffectParams::default()
        };
        let params_in = EffectParams {
            direction: WaveDirection::OutsideIn,
            wave_width: 1.0,
            ..EffectParams::default()
        };

        assert_eq!(
            sample_color_wave(horiz, &ctx, &params_out),
            sample_color_wave(vert, &ctx, &params_out)
        );
        assert_eq!(
            sample_color_wave(horiz, &ctx, &params_in),
            sample_color_wave(vert, &ctx, &params_in)
        );
    }
}
