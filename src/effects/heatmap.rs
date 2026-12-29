//! Typing heatmap effect with spatial diffusion and center-out lightbar VU activity meter.

use serde::{Deserialize, Serialize};

use crate::effects::rgb_f32_to_u8;
use crate::layout::{KeyLayout, LedSpatialInfo, KEY_COUNT};
use crate::state::RgbColor;

pub const MIN_HEATMAP_DECAY_SECS: f32 = 0.5;
pub const MAX_HEATMAP_DECAY_SECS: f32 = 15.0;
pub const DEFAULT_HEATMAP_DECAY_SECS: f32 = 3.5;

pub const MIN_HEATMAP_SPREAD: f32 = 0.0;
pub const MAX_HEATMAP_SPREAD: f32 = 1.0;
pub const DEFAULT_HEATMAP_SPREAD: f32 = 0.35;

/// Diffusion radius in physical key units.
const SPREAD_RADIUS: f32 = 2.2;
const ACTIVE_EPSILON: f32 = 0.002;
const SUBNORMAL_CUTOFF: f32 = 0.0005;

fn default_cold_color() -> RgbColor {
    RgbColor::new(16, 32, 72)
}

fn default_hot_color() -> RgbColor {
    RgbColor::new(255, 72, 24)
}

fn default_decay_secs() -> f32 {
    DEFAULT_HEATMAP_DECAY_SECS
}

fn default_spread() -> f32 {
    DEFAULT_HEATMAP_SPREAD
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeatmapPalette {
    #[default]
    Thermal,
    Plasma,
    Ice,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HeatmapParams {
    #[serde(default)]
    pub palette: HeatmapPalette,
    #[serde(default = "default_cold_color")]
    pub cold_color: RgbColor,
    #[serde(default = "default_hot_color")]
    pub hot_color: RgbColor,
    #[serde(default = "default_decay_secs")]
    pub decay_secs: f32,
    #[serde(default = "default_spread")]
    pub spread: f32,
}

impl Default for HeatmapParams {
    fn default() -> Self {
        Self {
            palette: HeatmapPalette::default(),
            cold_color: default_cold_color(),
            hot_color: default_hot_color(),
            decay_secs: DEFAULT_HEATMAP_DECAY_SECS,
            spread: DEFAULT_HEATMAP_SPREAD,
        }
    }
}

impl HeatmapParams {
    pub fn clamped(mut self) -> Self {
        self.decay_secs = if self.decay_secs.is_finite() {
            self.decay_secs
                .clamp(MIN_HEATMAP_DECAY_SECS, MAX_HEATMAP_DECAY_SECS)
        } else {
            DEFAULT_HEATMAP_DECAY_SECS
        };
        self.spread = if self.spread.is_finite() {
            self.spread.clamp(MIN_HEATMAP_SPREAD, MAX_HEATMAP_SPREAD)
        } else {
            DEFAULT_HEATMAP_SPREAD
        };
        self
    }
}

#[derive(Debug, Clone)]
pub struct HeatmapEffect {
    heat: [f32; KEY_COUNT],
    activity_level: f32,
}

impl Default for HeatmapEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl HeatmapEffect {
    pub fn new() -> Self {
        Self {
            heat: [0.0; KEY_COUNT],
            activity_level: 0.0,
        }
    }

    pub fn trigger_key_index(&mut self, key_index: usize, params: &HeatmapParams) {
        if key_index >= KEY_COUNT {
            return;
        }
        let clamped = params.clamped();
        self.heat[key_index] = (self.heat[key_index] + 0.72).min(1.0);
        self.activity_level = (self.activity_level + 0.22).min(1.0);

        if clamped.spread <= 0.0 {
            return;
        }

        let layout = KeyLayout::global();
        let origin = layout.keys[key_index];
        for (i, other) in layout.keys.iter().enumerate() {
            if i == key_index {
                continue;
            }
            let dist = (origin.x - other.x).hypot(origin.y - other.y);
            if dist <= SPREAD_RADIUS {
                let falloff = (1.0 - dist / SPREAD_RADIUS).powf(1.6);
                let delta = 0.55 * clamped.spread * falloff;
                self.heat[i] = (self.heat[i] + delta).min(1.0);
            }
        }
    }

    pub fn has_active_heat(&self) -> bool {
        self.activity_level > ACTIVE_EPSILON || self.heat.iter().any(|&h| h > ACTIVE_EPSILON)
    }

    pub fn tick(&mut self, dt_secs: f32, params: &HeatmapParams) {
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        let decay_secs = params.clamped().decay_secs;
        let heat_factor = (-dt_secs / decay_secs).exp();
        for cell in &mut self.heat {
            let next = *cell * heat_factor;
            *cell = if next < SUBNORMAL_CUTOFF { 0.0 } else { next };
        }

        let activity_decay = (decay_secs * 0.75).max(MIN_HEATMAP_DECAY_SECS);
        let next_activity = self.activity_level * (-dt_secs / activity_decay).exp();
        self.activity_level = if next_activity < SUBNORMAL_CUTOFF {
            0.0
        } else {
            next_activity
        };
    }

    pub fn sample(&self, led: LedSpatialInfo, params: &HeatmapParams) -> RgbColor {
        if led.is_light_bar {
            let dist = (led.nx.clamp(0.0, 1.0) - 0.5).abs() * 2.0;
            let edge = 0.12_f32;
            let fill = smoothstep(self.activity_level + edge, self.activity_level - edge, dist);
            let value = (fill * (self.activity_level * 1.4).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            map_palette(value, params)
        } else {
            let heat = self.heat.get(led.index).copied().unwrap_or(0.0);
            map_palette(heat.clamp(0.0, 1.0), params)
        }
    }
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < 1e-6 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn lerp_tuple(a: RgbColor, b: RgbColor, t: f32) -> RgbColor {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    rgb_f32_to_u8((
        a.r as f32 * inv + b.r as f32 * t,
        a.g as f32 * inv + b.g as f32 * t,
        a.b as f32 * inv + b.b as f32 * t,
    ))
}

fn map_palette(value: f32, params: &HeatmapParams) -> RgbColor {
    let t = value.clamp(0.0, 1.0);
    match params.palette {
        HeatmapPalette::Thermal => sample_stops(
            t,
            &[
                (0.00, RgbColor::new(10, 18, 44)),
                (0.28, RgbColor::new(24, 92, 185)),
                (0.55, RgbColor::new(240, 190, 28)),
                (0.80, RgbColor::new(255, 78, 24)),
                (1.00, RgbColor::new(255, 244, 214)),
            ],
        ),
        HeatmapPalette::Plasma => sample_stops(
            t,
            &[
                (0.00, RgbColor::new(16, 8, 52)),
                (0.30, RgbColor::new(124, 22, 168)),
                (0.60, RgbColor::new(228, 68, 96)),
                (0.85, RgbColor::new(252, 178, 42)),
                (1.00, RgbColor::new(255, 248, 178)),
            ],
        ),
        HeatmapPalette::Ice => sample_stops(
            t,
            &[
                (0.00, RgbColor::new(8, 18, 36)),
                (0.35, RgbColor::new(16, 84, 168)),
                (0.70, RgbColor::new(36, 200, 245)),
                (1.00, RgbColor::new(230, 250, 255)),
            ],
        ),
        HeatmapPalette::Custom => lerp_tuple(params.cold_color, params.hot_color, t),
    }
}

fn sample_stops(t: f32, stops: &[(f32, RgbColor)]) -> RgbColor {
    let t = t.clamp(0.0, 1.0);
    for w in stops.windows(2) {
        let (p0, c0) = w[0];
        let (p1, c1) = w[1];
        if t <= p1 {
            let local = if (p1 - p0) > 1e-6 {
                (t - p0) / (p1 - p0)
            } else {
                0.0
            };
            return lerp_tuple(c0, c1, local);
        }
    }
    stops[stops.len() - 1].1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar_led(index: usize, nx: f32) -> LedSpatialInfo {
        LedSpatialInfo {
            slot: KEY_COUNT + index,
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
        let low = HeatmapParams {
            decay_secs: 0.0,
            spread: -1.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!(low.decay_secs, MIN_HEATMAP_DECAY_SECS);
        assert_eq!(low.spread, MIN_HEATMAP_SPREAD);

        let high = HeatmapParams {
            decay_secs: 99.0,
            spread: 5.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!(high.decay_secs, MAX_HEATMAP_DECAY_SECS);
        assert_eq!(high.spread, MAX_HEATMAP_SPREAD);

        let nan = HeatmapParams {
            decay_secs: f32::NAN,
            spread: f32::INFINITY,
            ..Default::default()
        }
        .clamped();
        assert_eq!(nan.decay_secs, DEFAULT_HEATMAP_DECAY_SECS);
        assert_eq!(nan.spread, DEFAULT_HEATMAP_SPREAD);
    }

    #[test]
    fn trigger_heats_key_and_diffuses_to_neighbors() {
        let mut effect = HeatmapEffect::new();
        let params = HeatmapParams {
            spread: 0.5,
            ..Default::default()
        };
        assert!(!effect.has_active_heat());

        let layout = KeyLayout::global();
        // Key 0 = A, Key 18 = S (adjacent), Key 80 = Numpad 5 (far away)
        effect.trigger_key_index(0, &params);
        assert!(effect.has_active_heat());

        let c_a = effect.sample(layout.keys[0], &params);
        let c_s = effect.sample(layout.keys[18], &params);
        let c_np5 = effect.sample(layout.keys[80], &params);

        assert!(luma(c_a) > luma(c_s));
        assert!(luma(c_s) > luma(c_np5));
    }

    #[test]
    fn out_of_bounds_trigger_does_not_panic() {
        let mut effect = HeatmapEffect::new();
        let params = HeatmapParams::default();
        effect.trigger_key_index(KEY_COUNT + 10, &params);
        assert!(!effect.has_active_heat());
    }

    #[test]
    fn lightbar_is_symmetric_center_out_activity_meter() {
        let mut effect = HeatmapEffect::new();
        let params = HeatmapParams::default();
        effect.trigger_key_index(0, &params);
        effect.trigger_key_index(3, &params);

        let left = effect.sample(bar_led(0, 0.0), &params);
        let center = effect.sample(bar_led(15, 0.5), &params);
        let right = effect.sample(bar_led(29, 1.0), &params);

        assert_eq!(left, right);
        assert!(luma(center) > luma(left));
    }

    #[test]
    fn decay_returns_to_inactive() {
        let mut effect = HeatmapEffect::new();
        let params = HeatmapParams {
            decay_secs: 0.5,
            ..Default::default()
        };
        effect.trigger_key_index(0, &params);
        assert!(effect.has_active_heat());

        for _ in 0..80 {
            effect.tick(0.1, &params);
        }
        assert!(!effect.has_active_heat());
    }
}
