pub mod aurora;
pub mod breathing;
pub mod color_math;
pub mod color_wave;
pub mod heatmap;
pub mod rainbow_full;
pub mod reactive_ripple;
pub mod scanner;
pub mod starlight;

use serde::{Deserialize, Serialize};

pub use self::aurora::{
    AuroraPalette, AuroraParams, DEFAULT_AURORA_SCALE, DEFAULT_AURORA_SPEED, MAX_AURORA_SCALE,
    MAX_AURORA_SPEED, MIN_AURORA_SCALE, MIN_AURORA_SPEED,
};
pub use self::breathing::{
    BreathingBarSync, BreathingColorMode, BreathingParams, DEFAULT_BREATHING_SPEED,
    MAX_BREATHING_SPEED, MIN_BREATHING_SPEED,
};
pub use self::heatmap::{
    HeatmapPalette, HeatmapParams, DEFAULT_HEATMAP_DECAY_SECS, DEFAULT_HEATMAP_SPREAD,
    MAX_HEATMAP_DECAY_SECS, MAX_HEATMAP_SPREAD, MIN_HEATMAP_DECAY_SECS, MIN_HEATMAP_SPREAD,
};
pub use self::scanner::{
    ScannerMode, ScannerParams, DEFAULT_SCANNER_SPEED, DEFAULT_SCANNER_WIDTH, MAX_SCANNER_SPEED,
    MAX_SCANNER_WIDTH, MIN_SCANNER_SPEED, MIN_SCANNER_WIDTH,
};
pub use crate::layout::{KeyLayout, LedSpatialInfo, TOTAL_LED_SLOTS};
use crate::state::{LedIndex, RgbColor};

pub const MIN_BRIGHTNESS: u8 = 5;
pub const MAX_BRIGHTNESS: u8 = 100;
pub const DEFAULT_BRIGHTNESS: u8 = 100;
pub const DEFAULT_GAMMA_CORRECTION: bool = true;

pub const MIN_WAVE_WIDTH: f32 = 0.25;
pub const MAX_WAVE_WIDTH: f32 = 4.0;
pub const DEFAULT_WAVE_WIDTH: f32 = 1.0;

pub const MIN_STARLIGHT_COUNT: u8 = 1;
pub const MAX_STARLIGHT_COUNT: u8 = 60;
pub const DEFAULT_STARLIGHT_COUNT: u8 = 12;

pub const MIN_STARLIGHT_FADE_MS: u16 = 200;
pub const MAX_STARLIGHT_FADE_MS: u16 = 5000;
pub const DEFAULT_STARLIGHT_FADE_MS: u16 = 1200;

pub const MIN_RIPPLE_FADE_MS: u16 = 200;
pub const MAX_RIPPLE_FADE_MS: u16 = 4000;
pub const DEFAULT_RIPPLE_FADE_MS: u16 = 900;

pub const MIN_RIPPLE_SPEED: f32 = 3.0;
pub const MAX_RIPPLE_SPEED: f32 = 40.0;
pub const DEFAULT_RIPPLE_SPEED: f32 = 14.0;

fn default_brightness() -> u8 {
    DEFAULT_BRIGHTNESS
}

fn default_gamma_correction() -> bool {
    DEFAULT_GAMMA_CORRECTION
}

fn default_wave_width() -> f32 {
    DEFAULT_WAVE_WIDTH
}

fn default_starlight_bg_color() -> RgbColor {
    RgbColor::new(10, 14, 28)
}

fn default_starlight_star_color() -> RgbColor {
    RgbColor::new(0, 184, 240)
}

fn default_starlight_count() -> u8 {
    DEFAULT_STARLIGHT_COUNT
}

fn default_starlight_fade_ms() -> u16 {
    DEFAULT_STARLIGHT_FADE_MS
}

fn default_ripple_color() -> RgbColor {
    RgbColor::new(0, 184, 240)
}

fn default_ripple_bg_color() -> RgbColor {
    RgbColor::new(0, 0, 0)
}

fn default_ripple_fade_ms() -> u16 {
    DEFAULT_RIPPLE_FADE_MS
}

fn default_ripple_speed() -> f32 {
    DEFAULT_RIPPLE_SPEED
}

fn default_breathing_color_a() -> RgbColor {
    RgbColor::new(0, 184, 240)
}

fn default_breathing_color_b() -> RgbColor {
    RgbColor::new(12, 24, 48)
}

fn default_breathing_speed() -> f32 {
    DEFAULT_BREATHING_SPEED
}

fn default_aurora_color_a() -> RgbColor {
    RgbColor::new(16, 220, 160)
}

fn default_aurora_color_b() -> RgbColor {
    RgbColor::new(32, 120, 255)
}

fn default_aurora_color_c() -> RgbColor {
    RgbColor::new(160, 60, 255)
}

fn default_aurora_speed() -> f32 {
    DEFAULT_AURORA_SPEED
}

fn default_aurora_scale() -> f32 {
    DEFAULT_AURORA_SCALE
}

fn default_heatmap_cold_color() -> RgbColor {
    RgbColor::new(16, 32, 72)
}

fn default_heatmap_hot_color() -> RgbColor {
    RgbColor::new(255, 72, 24)
}

fn default_heatmap_decay_secs() -> f32 {
    DEFAULT_HEATMAP_DECAY_SECS
}

fn default_heatmap_spread() -> f32 {
    DEFAULT_HEATMAP_SPREAD
}

fn default_scanner_color() -> RgbColor {
    RgbColor::new(255, 48, 48)
}

fn default_scanner_bg_color() -> RgbColor {
    RgbColor::new(8, 10, 16)
}

fn default_scanner_speed() -> f32 {
    DEFAULT_SCANNER_SPEED
}

fn default_scanner_width() -> f32 {
    DEFAULT_SCANNER_WIDTH
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaveDirection {
    LeftToRight,
    RightToLeft,
    TopToBottom,
    BottomToTop,
    CenterOut,
    OutsideIn,
}

impl Default for WaveDirection {
    fn default() -> Self {
        Self::RightToLeft
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StarlightLayerMode {
    Static,
    ColorWave,
    RainbowFull,
}

impl Default for StarlightLayerMode {
    fn default() -> Self {
        Self::Static
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RippleColorMode {
    Rainbow,
    Static,
}

impl Default for RippleColorMode {
    fn default() -> Self {
        Self::Rainbow
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EffectParams {
    #[serde(default = "default_brightness")]
    pub brightness: u8,
    #[serde(default = "default_gamma_correction")]
    pub gamma_correction: bool,
    #[serde(default)]
    pub direction: WaveDirection,
    #[serde(default = "default_wave_width")]
    pub wave_width: f32,
    #[serde(default)]
    pub starlight_bg_mode: StarlightLayerMode,
    #[serde(default = "default_starlight_bg_color")]
    pub starlight_bg_color: RgbColor,
    #[serde(default)]
    pub starlight_star_mode: StarlightLayerMode,
    #[serde(default = "default_starlight_star_color")]
    pub starlight_star_color: RgbColor,
    #[serde(default = "default_starlight_count")]
    pub starlight_count: u8,
    #[serde(default = "default_starlight_fade_ms")]
    pub starlight_fade_ms: u16,
    #[serde(default)]
    pub ripple_color_mode: RippleColorMode,
    #[serde(default = "default_ripple_color")]
    pub ripple_color: RgbColor,
    #[serde(default = "default_ripple_bg_color")]
    pub ripple_bg_color: RgbColor,
    #[serde(default = "default_ripple_fade_ms")]
    pub ripple_fade_ms: u16,
    #[serde(default = "default_ripple_speed")]
    pub ripple_speed: f32,
    #[serde(default)]
    pub breathing_color_mode: BreathingColorMode,
    #[serde(default = "default_breathing_color_a")]
    pub breathing_color_a: RgbColor,
    #[serde(default = "default_breathing_color_b")]
    pub breathing_color_b: RgbColor,
    #[serde(default = "default_breathing_speed")]
    pub breathing_speed: f32,
    #[serde(default)]
    pub breathing_bar_sync: BreathingBarSync,
    #[serde(default)]
    pub aurora_palette: AuroraPalette,
    #[serde(default = "default_aurora_color_a")]
    pub aurora_color_a: RgbColor,
    #[serde(default = "default_aurora_color_b")]
    pub aurora_color_b: RgbColor,
    #[serde(default = "default_aurora_color_c")]
    pub aurora_color_c: RgbColor,
    #[serde(default = "default_aurora_speed")]
    pub aurora_speed: f32,
    #[serde(default = "default_aurora_scale")]
    pub aurora_scale: f32,
    #[serde(default)]
    pub heatmap_palette: HeatmapPalette,
    #[serde(default = "default_heatmap_cold_color")]
    pub heatmap_cold_color: RgbColor,
    #[serde(default = "default_heatmap_hot_color")]
    pub heatmap_hot_color: RgbColor,
    #[serde(default = "default_heatmap_decay_secs")]
    pub heatmap_decay_secs: f32,
    #[serde(default = "default_heatmap_spread")]
    pub heatmap_spread: f32,
    #[serde(default)]
    pub scanner_mode: ScannerMode,
    #[serde(default = "default_scanner_color")]
    pub scanner_color: RgbColor,
    #[serde(default = "default_scanner_bg_color")]
    pub scanner_bg_color: RgbColor,
    #[serde(default = "default_scanner_speed")]
    pub scanner_speed: f32,
    #[serde(default = "default_scanner_width")]
    pub scanner_width: f32,
}

impl Default for EffectParams {
    fn default() -> Self {
        Self {
            brightness: DEFAULT_BRIGHTNESS,
            gamma_correction: DEFAULT_GAMMA_CORRECTION,
            direction: WaveDirection::default(),
            wave_width: DEFAULT_WAVE_WIDTH,
            starlight_bg_mode: StarlightLayerMode::default(),
            starlight_bg_color: default_starlight_bg_color(),
            starlight_star_mode: StarlightLayerMode::default(),
            starlight_star_color: default_starlight_star_color(),
            starlight_count: DEFAULT_STARLIGHT_COUNT,
            starlight_fade_ms: DEFAULT_STARLIGHT_FADE_MS,
            ripple_color_mode: RippleColorMode::default(),
            ripple_color: default_ripple_color(),
            ripple_bg_color: default_ripple_bg_color(),
            ripple_fade_ms: DEFAULT_RIPPLE_FADE_MS,
            ripple_speed: DEFAULT_RIPPLE_SPEED,
            breathing_color_mode: BreathingColorMode::default(),
            breathing_color_a: default_breathing_color_a(),
            breathing_color_b: default_breathing_color_b(),
            breathing_speed: DEFAULT_BREATHING_SPEED,
            breathing_bar_sync: BreathingBarSync::default(),
            aurora_palette: AuroraPalette::default(),
            aurora_color_a: default_aurora_color_a(),
            aurora_color_b: default_aurora_color_b(),
            aurora_color_c: default_aurora_color_c(),
            aurora_speed: DEFAULT_AURORA_SPEED,
            aurora_scale: DEFAULT_AURORA_SCALE,
            heatmap_palette: HeatmapPalette::default(),
            heatmap_cold_color: default_heatmap_cold_color(),
            heatmap_hot_color: default_heatmap_hot_color(),
            heatmap_decay_secs: DEFAULT_HEATMAP_DECAY_SECS,
            heatmap_spread: DEFAULT_HEATMAP_SPREAD,
            scanner_mode: ScannerMode::default(),
            scanner_color: default_scanner_color(),
            scanner_bg_color: default_scanner_bg_color(),
            scanner_speed: DEFAULT_SCANNER_SPEED,
            scanner_width: DEFAULT_SCANNER_WIDTH,
        }
    }
}

impl EffectParams {
    pub fn clamped(mut self) -> Self {
        self.brightness = self.brightness.clamp(MIN_BRIGHTNESS, MAX_BRIGHTNESS);
        self.wave_width = if self.wave_width.is_finite() {
            self.wave_width.clamp(MIN_WAVE_WIDTH, MAX_WAVE_WIDTH)
        } else {
            DEFAULT_WAVE_WIDTH
        };
        self.starlight_count = self
            .starlight_count
            .clamp(MIN_STARLIGHT_COUNT, MAX_STARLIGHT_COUNT);
        self.starlight_fade_ms = self
            .starlight_fade_ms
            .clamp(MIN_STARLIGHT_FADE_MS, MAX_STARLIGHT_FADE_MS);
        self.ripple_fade_ms = self
            .ripple_fade_ms
            .clamp(MIN_RIPPLE_FADE_MS, MAX_RIPPLE_FADE_MS);
        self.ripple_speed = if self.ripple_speed.is_finite() {
            self.ripple_speed.clamp(MIN_RIPPLE_SPEED, MAX_RIPPLE_SPEED)
        } else {
            DEFAULT_RIPPLE_SPEED
        };
        self.breathing_speed = if self.breathing_speed.is_finite() {
            self.breathing_speed
                .clamp(MIN_BREATHING_SPEED, MAX_BREATHING_SPEED)
        } else {
            DEFAULT_BREATHING_SPEED
        };
        self.aurora_speed = if self.aurora_speed.is_finite() {
            self.aurora_speed.clamp(MIN_AURORA_SPEED, MAX_AURORA_SPEED)
        } else {
            DEFAULT_AURORA_SPEED
        };
        self.aurora_scale = if self.aurora_scale.is_finite() {
            self.aurora_scale.clamp(MIN_AURORA_SCALE, MAX_AURORA_SCALE)
        } else {
            DEFAULT_AURORA_SCALE
        };
        self.heatmap_decay_secs = if self.heatmap_decay_secs.is_finite() {
            self.heatmap_decay_secs
                .clamp(MIN_HEATMAP_DECAY_SECS, MAX_HEATMAP_DECAY_SECS)
        } else {
            DEFAULT_HEATMAP_DECAY_SECS
        };
        self.heatmap_spread = if self.heatmap_spread.is_finite() {
            self.heatmap_spread
                .clamp(MIN_HEATMAP_SPREAD, MAX_HEATMAP_SPREAD)
        } else {
            DEFAULT_HEATMAP_SPREAD
        };
        self.scanner_speed = if self.scanner_speed.is_finite() {
            self.scanner_speed
                .clamp(MIN_SCANNER_SPEED, MAX_SCANNER_SPEED)
        } else {
            DEFAULT_SCANNER_SPEED
        };
        self.scanner_width = if self.scanner_width.is_finite() {
            self.scanner_width
                .clamp(MIN_SCANNER_WIDTH, MAX_SCANNER_WIDTH)
        } else {
            DEFAULT_SCANNER_WIDTH
        };
        self
    }

    pub fn breathing_params(&self) -> BreathingParams {
        BreathingParams {
            color_mode: self.breathing_color_mode,
            color_a: self.breathing_color_a,
            color_b: self.breathing_color_b,
            speed: self.breathing_speed,
            bar_sync: self.breathing_bar_sync,
        }
    }

    pub fn aurora_params(&self) -> AuroraParams {
        AuroraParams {
            palette: self.aurora_palette,
            color_a: self.aurora_color_a,
            color_b: self.aurora_color_b,
            color_c: self.aurora_color_c,
            speed: self.aurora_speed,
            scale: self.aurora_scale,
        }
    }

    pub fn heatmap_params(&self) -> HeatmapParams {
        HeatmapParams {
            palette: self.heatmap_palette,
            cold_color: self.heatmap_cold_color,
            hot_color: self.heatmap_hot_color,
            decay_secs: self.heatmap_decay_secs,
            spread: self.heatmap_spread,
        }
    }

    pub fn scanner_params(&self) -> ScannerParams {
        ScannerParams {
            mode: self.scanner_mode,
            color: self.scanner_color,
            bg_color: self.scanner_bg_color,
            speed: self.scanner_speed,
            width: self.scanner_width,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EffectContext {
    pub phase_deg: f32,
    pub time_secs: f32,
    pub speed_deg_per_sec: f32,
}

pub fn keyboard_layout() -> &'static KeyLayout {
    KeyLayout::global()
}

pub fn led_spatial_info(target: LedIndex) -> LedSpatialInfo {
    let layout = KeyLayout::global();
    match target {
        LedIndex::Key(idx) => layout.keys[idx],
        LedIndex::LightBar(idx) => layout.light_bar[idx],
    }
}

pub fn hsv_to_rgb_f32(h_deg: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let h = h_deg.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let h_prime = h / 60.0;
    let x = c * (1.0 - ((h_prime % 2.0) - 1.0).abs());
    let (r1, g1, b1) = if h_prime < 1.0 {
        (c, x, 0.0)
    } else if h_prime < 2.0 {
        (x, c, 0.0)
    } else if h_prime < 3.0 {
        (0.0, c, x)
    } else if h_prime < 4.0 {
        (0.0, x, c)
    } else if h_prime < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let m = v - c;
    (
        ((r1 + m) * 255.0).clamp(0.0, 255.0),
        ((g1 + m) * 255.0).clamp(0.0, 255.0),
        ((b1 + m) * 255.0).clamp(0.0, 255.0),
    )
}

pub fn rgb_f32_to_u8(color: (f32, f32, f32)) -> RgbColor {
    RgbColor::new(
        color.0.round().clamp(0.0, 255.0) as u8,
        color.1.round().clamp(0.0, 255.0) as u8,
        color.2.round().clamp(0.0, 255.0) as u8,
    )
}

pub trait Effect {
    fn name(&self) -> &'static str;

    fn tick(&mut self, _dt_secs: f32, _ctx: &EffectContext, _params: &EffectParams) {}

    fn sample(
        &self,
        led: LedSpatialInfo,
        ctx: &EffectContext,
        params: &EffectParams,
    ) -> RgbColor;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::reactive_ripple::ReactiveRippleEffect;
    use crate::effects::starlight::StarlightEffect;
    use std::hint::black_box;
    use std::time::Instant;

    fn stats_us(samples: &mut [f64]) -> (f64, f64, f64, f64) {
        samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let sum: f64 = samples.iter().sum();
        let mean = sum / samples.len() as f64;
        let min = samples[0];
        let max = samples[samples.len() - 1];
        let p99_idx = ((samples.len() as f64 * 0.99).ceil() as usize)
            .saturating_sub(1)
            .min(samples.len() - 1);
        let p99 = samples[p99_idx];
        (mean, min, max, p99)
    }

    #[test]
    fn test_starlight_and_ripple_120_frame_benchmark() {
        const FRAMES: usize = 120;
        const DT: f32 = 1.0 / 60.0;

        let layout = crate::layout::KeyLayout::global();
        assert_eq!(layout.keys.len() + layout.light_bar.len(), TOTAL_LED_SLOTS);

        // --- Starlight benchmark (120 frames, dt = 1/60s) ---
        let mut starlight = StarlightEffect::new();
        let mut starlight_params = EffectParams::default();
        starlight_params.starlight_count = 16;
        starlight_params.starlight_fade_ms = 1200;
        starlight_params.starlight_bg_mode = StarlightLayerMode::RainbowFull;
        starlight_params.starlight_star_mode = StarlightLayerMode::Static;

        let mut starlight_us = Vec::with_capacity(FRAMES);
        for frame in 0..FRAMES {
            let time_secs = frame as f32 * DT;
            let ctx = EffectContext {
                phase_deg: (time_secs * 90.0).rem_euclid(360.0),
                time_secs,
                speed_deg_per_sec: 90.0,
            };

            let t0 = Instant::now();
            starlight.tick(DT, &ctx, &starlight_params);
            for &led in &layout.keys {
                black_box(starlight.sample(led, &ctx, &starlight_params));
            }
            for &led in &layout.light_bar {
                black_box(starlight.sample(led, &ctx, &starlight_params));
            }
            let elapsed_us = t0.elapsed().as_secs_f64() * 1_000_000.0;
            starlight_us.push(elapsed_us);
        }

        let (sl_mean, sl_min, sl_max, sl_p99) = stats_us(&mut starlight_us);
        println!(
            "Starlight (120 frames, 127 LEDs): mean={sl_mean:.2} us, min={sl_min:.2} us, max={sl_max:.2} us, p99={sl_p99:.2} us"
        );
        assert!(
            sl_p99 < 500.0,
            "Starlight p99 latency {sl_p99:.2} us exceeded 500.0 us threshold"
        );

        // --- ReactiveRipple benchmark (120 frames, dt = 1/60s, 5 simultaneous active waves) ---
        let mut ripple = ReactiveRippleEffect::new();
        let ripple_params = EffectParams::default();
        let trigger_keys = [
            (37usize, 0.0f32),   // Esc
            (22usize, 72.0f32),  // W
            (6usize, 144.0f32),  // G
            (40usize, 216.0f32), // Space
            (80usize, 288.0f32), // Numpad 5
        ];
        for (key_idx, hue_seed) in trigger_keys {
            ripple.trigger_key_index(key_idx, hue_seed, &ripple_params);
        }
        assert_eq!(ripple.active_count(), 5);

        let mut ripple_us = Vec::with_capacity(FRAMES);
        for frame in 0..FRAMES {
            let time_secs = frame as f32 * DT;
            let ctx = EffectContext {
                phase_deg: (time_secs * 90.0).rem_euclid(360.0),
                time_secs,
                speed_deg_per_sec: 90.0,
            };

            let t0 = Instant::now();
            ripple.tick(DT, &ctx, &ripple_params);
            for &led in &layout.keys {
                black_box(ripple.sample(led, &ctx, &ripple_params));
            }
            for &led in &layout.light_bar {
                black_box(ripple.sample(led, &ctx, &ripple_params));
            }
            let elapsed_us = t0.elapsed().as_secs_f64() * 1_000_000.0;
            ripple_us.push(elapsed_us);
        }

        let (rp_mean, rp_min, rp_max, rp_p99) = stats_us(&mut ripple_us);
        println!(
            "ReactiveRipple 5-wave (120 frames, 127 LEDs): mean={rp_mean:.2} us, min={rp_min:.2} us, max={rp_max:.2} us, p99={rp_p99:.2} us"
        );
        assert!(
            rp_p99 < 500.0,
            "ReactiveRipple p99 latency {rp_p99:.2} us exceeded 500.0 us threshold"
        );
    }
}
