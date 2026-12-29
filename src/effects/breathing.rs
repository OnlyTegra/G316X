//! Organic asymmetric breathing effect with top-lightbar synchronization modes.

use serde::{Deserialize, Serialize};

use crate::effects::{hsv_to_rgb_f32, rgb_f32_to_u8, EffectContext};
use crate::layout::LedSpatialInfo;
use crate::state::RgbColor;

pub const MIN_BREATHING_SPEED: f32 = 0.15;
pub const MAX_BREATHING_SPEED: f32 = 3.0;
pub const DEFAULT_BREATHING_SPEED: f32 = 0.45;

fn default_color_a() -> RgbColor {
    RgbColor::new(0, 184, 240)
}

fn default_color_b() -> RgbColor {
    RgbColor::new(12, 24, 48)
}

fn default_speed() -> f32 {
    DEFAULT_BREATHING_SPEED
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BreathingColorMode {
    #[default]
    Dual,
    Spectrum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BreathingBarSync {
    Sync,
    #[default]
    Invert,
    Wave,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BreathingParams {
    #[serde(default)]
    pub color_mode: BreathingColorMode,
    #[serde(default = "default_color_a")]
    pub color_a: RgbColor,
    #[serde(default = "default_color_b")]
    pub color_b: RgbColor,
    #[serde(default = "default_speed")]
    pub speed: f32,
    #[serde(default)]
    pub bar_sync: BreathingBarSync,
}

impl Default for BreathingParams {
    fn default() -> Self {
        Self {
            color_mode: BreathingColorMode::default(),
            color_a: default_color_a(),
            color_b: default_color_b(),
            speed: DEFAULT_BREATHING_SPEED,
            bar_sync: BreathingBarSync::default(),
        }
    }
}

impl BreathingParams {
    pub fn clamped(mut self) -> Self {
        self.speed = if self.speed.is_finite() {
            self.speed.clamp(MIN_BREATHING_SPEED, MAX_BREATHING_SPEED)
        } else {
            DEFAULT_BREATHING_SPEED
        };
        self
    }
}

#[derive(Debug, Clone, Default)]
pub struct BreathingEffect {
    phase_cycles: f64,
}

impl BreathingEffect {
    pub fn new() -> Self {
        Self { phase_cycles: 0.0 }
    }

    pub fn tick(&mut self, dt_secs: f32, params: &BreathingParams) {
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        let speed = params.clamped().speed as f64;
        self.phase_cycles = (self.phase_cycles + dt_secs as f64 * speed).rem_euclid(1.0);
    }

    pub fn sample(
        &self,
        led: LedSpatialInfo,
        ctx: &EffectContext,
        params: &BreathingParams,
    ) -> RgbColor {
        let local_phase = match params.bar_sync {
            BreathingBarSync::Sync => self.phase_cycles,
            BreathingBarSync::Invert => {
                if led.is_light_bar {
                    self.phase_cycles + 0.5
                } else {
                    self.phase_cycles
                }
            }
            BreathingBarSync::Wave => {
                // Top-aligned layout: lightbar at ny = 0.0 leads the wave down across key rows.
                self.phase_cycles - led.ny.clamp(0.0, 1.0) as f64 * 0.45
            }
        };

        let level = breathing_curve(local_phase);

        match params.color_mode {
            BreathingColorMode::Dual => lerp_rgb(params.color_b, params.color_a, level),
            BreathingColorMode::Spectrum => {
                let hue = if ctx.phase_deg.is_finite() {
                    ctx.phase_deg.rem_euclid(360.0)
                } else {
                    0.0
                };
                rgb_f32_to_u8(hsv_to_rgb_f32(hue, 1.0, level))
            }
        }
    }
}

/// Asymmetric C1-continuous breathing curve in `[0.0, 1.0]`.
///
/// Inhales over the first 42% of the cycle (`sin^2`) and exhales more gently
/// over the remaining 58% (`cos^4`) for an organic hold near exhale.
#[inline]
fn breathing_curve(phase_cycles: f64) -> f32 {
    let p = phase_cycles.rem_euclid(1.0);
    let shaped = if p < 0.42 {
        let t = p / 0.42;
        let s = (t * std::f64::consts::FRAC_PI_2).sin();
        s * s
    } else {
        let t = (p - 0.42) / 0.58;
        let c = (t * std::f64::consts::FRAC_PI_2).cos();
        let c2 = c * c;
        c2 * c2
    };
    shaped.clamp(0.0, 1.0) as f32
}

#[inline]
fn lerp_rgb(a: RgbColor, b: RgbColor, t: f32) -> RgbColor {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    rgb_f32_to_u8((
        a.r as f32 * inv + b.r as f32 * t,
        a.g as f32 * inv + b.g as f32 * t,
        a.b as f32 * inv + b.b as f32 * t,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(phase_deg: f32) -> EffectContext {
        EffectContext {
            phase_deg,
            time_secs: 0.0,
            speed_deg_per_sec: 90.0,
        }
    }

    fn key_led(index: usize, nx: f32, ny: f32) -> LedSpatialInfo {
        LedSpatialInfo {
            slot: index,
            index,
            is_light_bar: false,
            x: nx * 21.25,
            y: ny * 7.0,
            nx,
            ny,
            radial_norm: 0.5,
        }
    }

    fn bar_led(index: usize, nx: f32) -> LedSpatialInfo {
        LedSpatialInfo {
            slot: 97 + index,
            index,
            is_light_bar: true,
            x: nx * 21.25,
            y: 0.0,
            nx,
            ny: 0.0,
            radial_norm: 0.5,
        }
    }

    fn luma(c: RgbColor) -> u32 {
        c.r as u32 + c.g as u32 + c.b as u32
    }

    #[test]
    fn params_clamped_handles_bounds_and_nan() {
        let low = BreathingParams {
            speed: -1.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!(low.speed, MIN_BREATHING_SPEED);

        let high = BreathingParams {
            speed: 99.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!(high.speed, MAX_BREATHING_SPEED);

        let nan = BreathingParams {
            speed: f32::NAN,
            ..Default::default()
        }
        .clamped();
        assert_eq!(nan.speed, DEFAULT_BREATHING_SPEED);
    }

    #[test]
    fn curve_is_bounded_and_peaks_smoothly() {
        for i in 0..=200 {
            let v = breathing_curve(i as f64 / 200.0);
            assert!(v.is_finite() && (0.0..=1.0).contains(&v));
        }
        assert!(breathing_curve(0.0) < 0.001);
        assert!((breathing_curve(0.42) - 1.0).abs() < 0.001);
        assert!(breathing_curve(0.999) < 0.001);
    }

    #[test]
    fn bar_sync_modes_produce_expected_relationships() {
        let mut effect = BreathingEffect::new();
        let params_sync = BreathingParams {
            bar_sync: BreathingBarSync::Sync,
            speed: 1.0,
            ..Default::default()
        };
        let params_invert = BreathingParams {
            bar_sync: BreathingBarSync::Invert,
            speed: 1.0,
            ..Default::default()
        };
        let params_wave = BreathingParams {
            bar_sync: BreathingBarSync::Wave,
            speed: 1.0,
            ..Default::default()
        };

        effect.tick(0.42, &params_sync); // Peak inhale for main phase

        let key = key_led(0, 0.5, 0.55);
        let bar = bar_led(15, 0.5);
        let c = ctx(180.0);

        assert_eq!(
            effect.sample(key, &c, &params_sync),
            effect.sample(bar, &c, &params_sync)
        );
        assert!(
            luma(effect.sample(key, &c, &params_invert))
                > luma(effect.sample(bar, &c, &params_invert))
        );

        let top_bar = bar_led(15, 0.5);
        let bottom_key = key_led(40, 0.5, 0.92);
        assert_ne!(
            effect.sample(top_bar, &c, &params_wave),
            effect.sample(bottom_key, &c, &params_wave)
        );
    }

    #[test]
    fn spectrum_mode_uses_ctx_phase_deg() {
        let mut effect = BreathingEffect::new();
        let params = BreathingParams {
            color_mode: BreathingColorMode::Spectrum,
            bar_sync: BreathingBarSync::Sync,
            speed: 1.0,
            ..Default::default()
        };
        effect.tick(0.42, &params); // Peak brightness

        let key = key_led(0, 0.5, 0.5);
        let red = effect.sample(key, &ctx(0.0), &params);
        let green = effect.sample(key, &ctx(120.0), &params);
        let blue = effect.sample(key, &ctx(240.0), &params);

        assert!(red.r > 240 && red.g < 10 && red.b < 10);
        assert!(green.g > 240 && green.r < 10 && green.b < 10);
        assert!(blue.b > 240 && blue.r < 10 && blue.g < 10);
    }

    #[test]
    fn non_finite_tick_and_ctx_never_panic() {
        let mut effect = BreathingEffect::new();
        let params = BreathingParams {
            color_mode: BreathingColorMode::Spectrum,
            ..Default::default()
        };
        effect.tick(f32::NAN, &params);
        effect.tick(-5.0, &params);
        effect.tick(f32::INFINITY, &params);

        let bad_ctx = EffectContext {
            phase_deg: f32::NAN,
            time_secs: f32::INFINITY,
            speed_deg_per_sec: f32::NEG_INFINITY,
        };
        let _ = effect.sample(bar_led(0, 0.0), &bad_ctx, &params);
    }
}
