//! Linear scanner / Knight Rider effect with sharper core on the 30-zone lightbar.

use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

use crate::effects::{rgb_f32_to_u8, EffectContext};
use crate::layout::LedSpatialInfo;
use crate::state::RgbColor;

pub const MIN_SCANNER_SPEED: f32 = 0.2;
pub const MAX_SCANNER_SPEED: f32 = 4.0;
pub const DEFAULT_SCANNER_SPEED: f32 = 1.0;

pub const MIN_SCANNER_WIDTH: f32 = 0.05;
pub const MAX_SCANNER_WIDTH: f32 = 0.50;
pub const DEFAULT_SCANNER_WIDTH: f32 = 0.18;

fn default_color() -> RgbColor {
    RgbColor::new(255, 48, 48)
}

fn default_bg_color() -> RgbColor {
    RgbColor::new(8, 10, 16)
}

fn default_speed() -> f32 {
    DEFAULT_SCANNER_SPEED
}

fn default_width() -> f32 {
    DEFAULT_SCANNER_WIDTH
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScannerMode {
    #[default]
    Bounce,
    Sweep,
    Dual,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScannerParams {
    #[serde(default)]
    pub mode: ScannerMode,
    #[serde(default = "default_color")]
    pub color: RgbColor,
    #[serde(default = "default_bg_color")]
    pub bg_color: RgbColor,
    #[serde(default = "default_speed")]
    pub speed: f32,
    #[serde(default = "default_width")]
    pub width: f32,
}

impl Default for ScannerParams {
    fn default() -> Self {
        Self {
            mode: ScannerMode::default(),
            color: default_color(),
            bg_color: default_bg_color(),
            speed: DEFAULT_SCANNER_SPEED,
            width: DEFAULT_SCANNER_WIDTH,
        }
    }
}

impl ScannerParams {
    pub fn clamped(mut self) -> Self {
        self.speed = if self.speed.is_finite() {
            self.speed.clamp(MIN_SCANNER_SPEED, MAX_SCANNER_SPEED)
        } else {
            DEFAULT_SCANNER_SPEED
        };
        self.width = if self.width.is_finite() {
            self.width.clamp(MIN_SCANNER_WIDTH, MAX_SCANNER_WIDTH)
        } else {
            DEFAULT_SCANNER_WIDTH
        };
        self
    }
}

#[derive(Debug, Clone, Default)]
pub struct ScannerEffect {
    phase: f64,
}

impl ScannerEffect {
    pub fn new() -> Self {
        Self { phase: 0.0 }
    }

    pub fn tick(&mut self, dt_secs: f32, params: &ScannerParams) {
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        let speed = params.clamped().speed as f64;
        self.phase = (self.phase + dt_secs as f64 * speed * 0.65).rem_euclid(1.0);
    }

    pub fn sample(
        &self,
        led: LedSpatialInfo,
        _ctx: &EffectContext,
        params: &ScannerParams,
    ) -> RgbColor {
        let clamped = params.clamped();
        let nx = led.nx.clamp(0.0, 1.0);
        // Slightly tighter core on the 30-LED top lightbar highlights its linear resolution.
        let width = if led.is_light_bar {
            clamped.width * 0.72
        } else {
            clamped.width
        };

        let intensity = match clamped.mode {
            ScannerMode::Bounce => sample_bounce(nx, self.phase, width),
            ScannerMode::Sweep => sample_sweep(nx, self.phase, width),
            ScannerMode::Dual => sample_dual(nx, self.phase, width),
        };

        lerp_rgb(clamped.bg_color, clamped.color, intensity)
    }
}

/// Smooth sinusoidal ping-pong across `[0.0, 1.0]` with directional exponential wake.
#[inline]
fn sample_bounce(nx: f32, phase: f64, width: f32) -> f32 {
    let angle = phase * TAU;
    let head = (0.5 - 0.5 * angle.cos()) as f32;
    let dir = angle.sin() as f32; // >= 0 moving right, < 0 moving left
    let offset = nx - head;
    directional_beam(offset, dir, width)
}

/// Wrap-around left-to-right sweep with seamless modulo distance.
#[inline]
fn sample_sweep(nx: f32, phase: f64, width: f32) -> f32 {
    let head = phase.rem_euclid(1.0) as f32;
    let behind = (head - nx).rem_euclid(1.0);
    let ahead = (nx - head).rem_euclid(1.0);
    let core = (-(ahead / (width * 0.35)).powi(2)).exp();
    let wake = (-(behind / (width * 1.45))).exp();
    core.max(wake).clamp(0.0, 1.0)
}

/// Mirrored twin beams colliding at `0.5` and reflecting back to `0.0` / `1.0`.
#[inline]
fn sample_dual(nx: f32, phase: f64, width: f32) -> f32 {
    let angle = phase * TAU;
    let head_a = (0.25 - 0.25 * angle.cos()) as f32;
    let head_b = 1.0 - head_a;
    let dir_a = angle.sin() as f32;
    let beam_a = directional_beam(nx - head_a, dir_a, width * 0.85);
    let beam_b = directional_beam(nx - head_b, -dir_a, width * 0.85);
    beam_a.max(beam_b).clamp(0.0, 1.0)
}

#[inline]
fn directional_beam(offset: f32, dir: f32, width: f32) -> f32 {
    let sigma_core = (width * 0.38).max(0.015);
    let core = (-(offset / sigma_core).powi(2)).exp();
    // Trailing side receives a longer exponential wake biased by travel direction.
    let trailing = if dir >= 0.0 { -offset } else { offset };
    let wake = if trailing > 0.0 {
        let dir_strength = dir.abs().clamp(0.25, 1.0);
        (-(trailing / (width * (0.9 + 0.7 * dir_strength)))).exp()
    } else {
        0.0
    };
    core.max(wake).clamp(0.0, 1.0)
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

    fn luma(c: RgbColor) -> u32 {
        c.r as u32 + c.g as u32 + c.b as u32
    }

    #[test]
    fn params_clamped_handles_bounds_and_nan() {
        let low = ScannerParams {
            speed: 0.0,
            width: 0.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!(low.speed, MIN_SCANNER_SPEED);
        assert_eq!(low.width, MIN_SCANNER_WIDTH);

        let high = ScannerParams {
            speed: 99.0,
            width: 9.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!(high.speed, MAX_SCANNER_SPEED);
        assert_eq!(high.width, MAX_SCANNER_WIDTH);

        let nan = ScannerParams {
            speed: f32::NAN,
            width: f32::INFINITY,
            ..Default::default()
        }
        .clamped();
        assert_eq!(nan.speed, DEFAULT_SCANNER_SPEED);
        assert_eq!(nan.width, DEFAULT_SCANNER_WIDTH);
    }

    #[test]
    fn dual_mode_is_horizontally_symmetric() {
        let mut effect = ScannerEffect::new();
        let params = ScannerParams {
            mode: ScannerMode::Dual,
            ..Default::default()
        };
        effect.tick(0.35, &params);
        let c = ctx();

        let left = effect.sample(bar_led(3, 0.15), &c, &params);
        let right = effect.sample(bar_led(26, 0.85), &c, &params);
        assert_eq!(left, right);
    }

    #[test]
    fn lightbar_core_is_sharper_than_keys() {
        let effect = ScannerEffect::new();
        let params = ScannerParams {
            mode: ScannerMode::Bounce,
            ..Default::default()
        };
        let c = ctx();
        // At phase 0.0, beam head is at nx = 0.0; off-center within the core falloff should drop faster on lightbar.
        let key_off = effect.sample(key_led(10, 0.06, 0.5), &c, &params);
        let bar_off = effect.sample(bar_led(2, 0.06), &c, &params);
        assert!(luma(bar_off) < luma(key_off));
    }

    #[test]
    fn modes_produce_distinct_patterns() {
        let mut effect = ScannerEffect::new();
        let c = ctx();
        let base = ScannerParams {
            speed: 1.0,
            ..Default::default()
        };
        effect.tick(0.4, &base);
        let probe = key_led(40, 0.72, 0.5);

        let bounce = effect.sample(
            probe,
            &c,
            &ScannerParams {
                mode: ScannerMode::Bounce,
                ..base
            },
        );
        let sweep = effect.sample(
            probe,
            &c,
            &ScannerParams {
                mode: ScannerMode::Sweep,
                ..base
            },
        );
        let dual = effect.sample(
            probe,
            &c,
            &ScannerParams {
                mode: ScannerMode::Dual,
                ..base
            },
        );

        assert!(bounce != sweep || sweep != dual);
    }

    #[test]
    fn sweep_wraps_seamlessly() {
        let near_end = sample_sweep(0.99, 0.0, 0.18);
        let near_start = sample_sweep(0.01, 0.0, 0.18);
        assert!(near_end > 0.8);
        assert!(near_start > 0.8);
    }
}
