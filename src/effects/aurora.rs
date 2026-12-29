//! Multi-band flowing aurora curtain effect spanning lightbar and key matrix.

use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

use crate::effects::{rgb_f32_to_u8, EffectContext};
use crate::layout::LedSpatialInfo;
use crate::state::RgbColor;

pub const MIN_AURORA_SPEED: f32 = 0.1;
pub const MAX_AURORA_SPEED: f32 = 4.0;
pub const DEFAULT_AURORA_SPEED: f32 = 0.8;

pub const MIN_AURORA_SCALE: f32 = 0.5;
pub const MAX_AURORA_SCALE: f32 = 3.0;
pub const DEFAULT_AURORA_SCALE: f32 = 1.2;

/// Common period for harmonic frequencies `(1.0, 0.5, 1.5)` so phase wrapping is seamless.
const PHASE_PERIOD: f64 = TAU * 2.0;

fn default_color_a() -> RgbColor {
    RgbColor::new(16, 220, 160)
}

fn default_color_b() -> RgbColor {
    RgbColor::new(32, 120, 255)
}

fn default_color_c() -> RgbColor {
    RgbColor::new(160, 60, 255)
}

fn default_speed() -> f32 {
    DEFAULT_AURORA_SPEED
}

fn default_scale() -> f32 {
    DEFAULT_AURORA_SCALE
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuroraPalette {
    #[default]
    Borealis,
    Sunset,
    Cyber,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AuroraParams {
    #[serde(default)]
    pub palette: AuroraPalette,
    #[serde(default = "default_color_a")]
    pub color_a: RgbColor,
    #[serde(default = "default_color_b")]
    pub color_b: RgbColor,
    #[serde(default = "default_color_c")]
    pub color_c: RgbColor,
    #[serde(default = "default_speed")]
    pub speed: f32,
    #[serde(default = "default_scale")]
    pub scale: f32,
}

impl Default for AuroraParams {
    fn default() -> Self {
        Self {
            palette: AuroraPalette::default(),
            color_a: default_color_a(),
            color_b: default_color_b(),
            color_c: default_color_c(),
            speed: DEFAULT_AURORA_SPEED,
            scale: DEFAULT_AURORA_SCALE,
        }
    }
}

impl AuroraParams {
    pub fn clamped(mut self) -> Self {
        self.speed = if self.speed.is_finite() {
            self.speed.clamp(MIN_AURORA_SPEED, MAX_AURORA_SPEED)
        } else {
            DEFAULT_AURORA_SPEED
        };
        self.scale = if self.scale.is_finite() {
            self.scale.clamp(MIN_AURORA_SCALE, MAX_AURORA_SCALE)
        } else {
            DEFAULT_AURORA_SCALE
        };
        self
    }

    #[inline]
    fn palette_colors(&self) -> (RgbColor, RgbColor, RgbColor) {
        match self.palette {
            AuroraPalette::Borealis => (
                RgbColor::new(16, 220, 160),
                RgbColor::new(24, 190, 210),
                RgbColor::new(135, 72, 235),
            ),
            AuroraPalette::Sunset => (
                RgbColor::new(255, 178, 36),
                RgbColor::new(255, 92, 68),
                RgbColor::new(210, 48, 165),
            ),
            AuroraPalette::Cyber => (
                RgbColor::new(0, 235, 255),
                RgbColor::new(32, 110, 255),
                RgbColor::new(170, 52, 255),
            ),
            AuroraPalette::Custom => (self.color_a, self.color_b, self.color_c),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AuroraEffect {
    phase: f64,
}

impl AuroraEffect {
    pub fn new() -> Self {
        Self { phase: 0.0 }
    }

    pub fn tick(&mut self, dt_secs: f32, params: &AuroraParams) {
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        let speed = params.clamped().speed as f64;
        self.phase = (self.phase + dt_secs as f64 * speed * 1.15).rem_euclid(PHASE_PERIOD);
    }

    pub fn sample(
        &self,
        led: LedSpatialInfo,
        _ctx: &EffectContext,
        params: &AuroraParams,
    ) -> RgbColor {
        let clamped = params.clamped();
        let scale = clamped.scale;
        let nx = led.nx.clamp(0.0, 1.0);
        let ny = led.ny.clamp(0.0, 1.0);
        let p = self.phase as f32;

        // Three drifting harmonic waves with rational time ratios (1.0, 0.5, 1.5)
        // seamlessly bridging the top lightbar (ny=0.0) and key matrix (ny=0.18..0.93).
        let w1 = (nx * 4.4 * scale + ny * 1.7 + p).sin();
        let w2 = (nx * 2.9 * scale - ny * 2.4 - p * 0.5 + 1.15).sin();
        let w3 = (nx * 6.1 * scale + ny * 3.1 + p * 1.5 + 2.35).cos();

        // Curtain vertical shimmer: softly brighter ribbons flowing across the keyboard.
        let ribbon_a = (0.5 + 0.5 * (w1 * 0.65 + w2 * 0.35)).powf(1.35);
        let ribbon_b = (0.5 + 0.5 * (w2 * 0.60 - w3 * 0.40)).powf(1.50);
        let shimmer = (0.5 + 0.5 * w3).powf(1.80);

        let mix = (0.5 + 0.5 * (w1 * 0.48 + w2 * 0.32 - w3 * 0.20)).clamp(0.0, 1.0);
        let (ca, cb, cc) = clamped.palette_colors();
        let base = sample_tri_gradient(ca, cb, cc, mix);

        // Give the lightbar a slightly livelier upper-curtain glow without breaking continuity.
        let elevation_gain = if led.is_light_bar { 1.08 } else { 0.92 + (1.0 - ny) * 0.10 };
        let brightness = ((0.16 + 0.62 * ribbon_a + 0.24 * ribbon_b + 0.12 * shimmer)
            * elevation_gain)
            .clamp(0.0, 1.0);

        rgb_f32_to_u8((
            base.0 * brightness,
            base.1 * brightness,
            base.2 * brightness,
        ))
    }
}

#[inline]
fn sample_tri_gradient(a: RgbColor, b: RgbColor, c: RgbColor, t: f32) -> (f32, f32, f32) {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        let k = t * 2.0;
        let inv = 1.0 - k;
        (
            a.r as f32 * inv + b.r as f32 * k,
            a.g as f32 * inv + b.g as f32 * k,
            a.b as f32 * inv + b.b as f32 * k,
        )
    } else {
        let k = (t - 0.5) * 2.0;
        let inv = 1.0 - k;
        (
            b.r as f32 * inv + c.r as f32 * k,
            b.g as f32 * inv + c.g as f32 * k,
            b.b as f32 * inv + c.b as f32 * k,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> EffectContext {
        EffectContext {
            phase_deg: 0.0,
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

    #[test]
    fn params_clamped_handles_bounds_and_nan() {
        let low = AuroraParams {
            speed: 0.0,
            scale: -1.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!(low.speed, MIN_AURORA_SPEED);
        assert_eq!(low.scale, MIN_AURORA_SCALE);

        let high = AuroraParams {
            speed: 99.0,
            scale: 12.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!(high.speed, MAX_AURORA_SPEED);
        assert_eq!(high.scale, MAX_AURORA_SCALE);

        let nan = AuroraParams {
            speed: f32::NAN,
            scale: f32::INFINITY,
            ..Default::default()
        }
        .clamped();
        assert_eq!(nan.speed, DEFAULT_AURORA_SPEED);
        assert_eq!(nan.scale, DEFAULT_AURORA_SCALE);
    }

    #[test]
    fn palettes_produce_distinct_colors() {
        let effect = AuroraEffect::new();
        let c = ctx();
        let led = key_led(10, 0.35, 0.45);

        let borealis = effect.sample(
            led,
            &c,
            &AuroraParams {
                palette: AuroraPalette::Borealis,
                ..Default::default()
            },
        );
        let sunset = effect.sample(
            led,
            &c,
            &AuroraParams {
                palette: AuroraPalette::Sunset,
                ..Default::default()
            },
        );
        let cyber = effect.sample(
            led,
            &c,
            &AuroraParams {
                palette: AuroraPalette::Cyber,
                ..Default::default()
            },
        );
        let custom = effect.sample(
            led,
            &c,
            &AuroraParams {
                palette: AuroraPalette::Custom,
                color_a: RgbColor::new(255, 255, 255),
                color_b: RgbColor::new(200, 200, 200),
                color_c: RgbColor::new(180, 180, 180),
                ..Default::default()
            },
        );

        assert_ne!(borealis, sunset);
        assert_ne!(borealis, cyber);
        assert_ne!(sunset, cyber);
        assert_ne!(borealis, custom);
    }

    #[test]
    fn tick_animates_lightbar_and_keys() {
        let mut effect = AuroraEffect::new();
        let params = AuroraParams::default();
        let c = ctx();

        let bar0 = effect.sample(bar_led(5, 0.17), &c, &params);
        let key0 = effect.sample(key_led(22, 0.14, 0.39), &c, &params);

        effect.tick(0.75, &params);

        let bar1 = effect.sample(bar_led(5, 0.17), &c, &params);
        let key1 = effect.sample(key_led(22, 0.14, 0.39), &c, &params);

        assert_ne!(bar0, bar1);
        assert_ne!(key0, key1);
    }

    #[test]
    fn spatial_variation_across_lightbar() {
        let effect = AuroraEffect::new();
        let params = AuroraParams::default();
        let c = ctx();

        let left = effect.sample(bar_led(0, 0.0), &c, &params);
        let mid = effect.sample(bar_led(15, 0.5), &c, &params);
        let right = effect.sample(bar_led(29, 1.0), &c, &params);

        assert!(left != mid || mid != right);
    }
}
