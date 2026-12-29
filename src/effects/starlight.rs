use std::time::{Instant, SystemTime, UNIX_EPOCH};

use super::{
    color_wave::sample_color_wave_f32, rainbow_full::sample_rainbow_full_f32, rgb_f32_to_u8,
    Effect, EffectContext, EffectParams, LedSpatialInfo, StarlightLayerMode, MAX_STARLIGHT_COUNT,
    MAX_STARLIGHT_FADE_MS, MIN_STARLIGHT_COUNT, MIN_STARLIGHT_FADE_MS, TOTAL_LED_SLOTS,
};
use crate::state::RgbColor;

const RNG_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const MIN_STAR_DURATION_SECS: f32 = 0.05;
const DURATION_JITTER_MIN: f32 = 0.85;
const DURATION_JITTER_SPAN: f32 = 0.30;
const RANDOM_PICK_ATTEMPTS: usize = 16;

fn entropic_seed() -> u64 {
    let sys_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(RNG_SEED);
    let inst = Instant::now();
    let inst_hash = (inst.elapsed().as_nanos() as u64) ^ ((&inst as *const Instant) as usize as u64);
    let mut x = sys_nanos ^ inst_hash.rotate_left(17) ^ RNG_SEED;
    // SplitMix64 finalizer
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    if x == 0 { RNG_SEED } else { x }
}

#[derive(Debug, Clone, Copy, Default)]
struct StarSlot {
    active: bool,
    birth_secs: f64,
    duration_secs: f32,
    phase_offset_deg: f32,
    cached_alpha: f32,
}

#[derive(Debug, Clone)]
pub struct StarlightEffect {
    slots: [StarSlot; TOTAL_LED_SLOTS],
    active_slots: [bool; TOTAL_LED_SLOTS],
    clock_secs: f64,
    rng_state: u64,
    spawn_accum_secs: f32,
    cached_uniform_bg: Option<(f32, f32, f32)>,
    frame_counter: u32,
}

impl Default for StarlightEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl StarlightEffect {
    pub fn new() -> Self {
        Self {
            slots: [StarSlot::default(); TOTAL_LED_SLOTS],
            active_slots: [true; TOTAL_LED_SLOTS],
            clock_secs: 0.0,
            rng_state: entropic_seed(),
            spawn_accum_secs: 0.0,
            cached_uniform_bg: None,
            frame_counter: 0,
        }
    }

    /// Updates which LED slots are assigned to the Starlight effect so stars only
    /// spawn on active slots. Inactive slots that were running are cleared immediately.
    pub fn set_active_slots(&mut self, active: &[bool; TOTAL_LED_SLOTS]) {
        self.active_slots = *active;
        for (idx, allowed) in self.active_slots.iter().enumerate() {
            if !*allowed && self.slots[idx].active {
                self.slots[idx] = StarSlot::default();
            }
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.rng_state;
        if x == 0 {
            x = RNG_SEED;
        }
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        x
    }

    fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn pick_inactive_slot(&mut self) -> Option<usize> {
        let start = (self.next_u64() as usize) % TOTAL_LED_SLOTS;
        for _ in 0..RANDOM_PICK_ATTEMPTS {
            let idx = (self.next_u64() as usize) % TOTAL_LED_SLOTS;
            if self.active_slots[idx] && !self.slots[idx].active {
                return Some(idx);
            }
        }
        for offset in 0..TOTAL_LED_SLOTS {
            let idx = (start + offset) % TOTAL_LED_SLOTS;
            if self.active_slots[idx] && !self.slots[idx].active {
                return Some(idx);
            }
        }
        None
    }

    #[cfg(test)]
    fn active_count(&self) -> usize {
        self.slots.iter().filter(|slot| slot.active).count()
    }
}

fn sample_layer_f32(
    mode: StarlightLayerMode,
    static_color: RgbColor,
    led: LedSpatialInfo,
    ctx: &EffectContext,
    params: &EffectParams,
) -> (f32, f32, f32) {
    match mode {
        StarlightLayerMode::Static => {
            (static_color.r as f32, static_color.g as f32, static_color.b as f32)
        }
        StarlightLayerMode::ColorWave => sample_color_wave_f32(led, ctx, params),
        StarlightLayerMode::RainbowFull => sample_rainbow_full_f32(ctx),
    }
}

impl Effect for StarlightEffect {
    fn name(&self) -> &'static str {
        "starlight"
    }

    fn tick(&mut self, dt_secs: f32, ctx: &EffectContext, params: &EffectParams) {
        if dt_secs <= 0.0 || !dt_secs.is_finite() {
            return;
        }

        self.clock_secs += dt_secs as f64;
        self.frame_counter = self.frame_counter.wrapping_add(1);

        self.cached_uniform_bg = match params.starlight_bg_mode {
            StarlightLayerMode::Static => {
                let bg = params.starlight_bg_color;
                Some((bg.r as f32, bg.g as f32, bg.b as f32))
            }
            StarlightLayerMode::RainbowFull => Some(sample_rainbow_full_f32(ctx)),
            StarlightLayerMode::ColorWave => None,
        };

        let mut active_count = 0usize;
        for (idx, slot) in self.slots.iter_mut().enumerate() {
            if !slot.active {
                continue;
            }
            if !self.active_slots[idx] {
                *slot = StarSlot::default();
                continue;
            }
            let age = (self.clock_secs - slot.birth_secs).max(0.0) as f32;
            if age >= slot.duration_secs {
                *slot = StarSlot::default();
            } else {
                let progress = (age / slot.duration_secs).clamp(0.0, 1.0);
                let s = (std::f32::consts::PI * progress).sin();
                slot.cached_alpha = (s * s).clamp(0.0, 1.0);
                active_count += 1;
            }
        }

        let target_count = (params
            .starlight_count
            .clamp(MIN_STARLIGHT_COUNT, MAX_STARLIGHT_COUNT) as usize)
            .min(TOTAL_LED_SLOTS);
        let base_dur_secs = (params
            .starlight_fade_ms
            .clamp(MIN_STARLIGHT_FADE_MS, MAX_STARLIGHT_FADE_MS) as f32)
            / 1000.0;

        if active_count >= target_count {
            self.spawn_accum_secs = 0.0;
            return;
        }

        let spawn_interval_secs = base_dur_secs / (target_count as f32);
        self.spawn_accum_secs += dt_secs;

        let max_spawns = target_count - active_count;
        let mut spawned = 0usize;
        while spawned < max_spawns && self.spawn_accum_secs >= spawn_interval_secs {
            self.spawn_accum_secs -= spawn_interval_secs;
            let Some(idx) = self.pick_inactive_slot() else {
                break;
            };
            let jitter = DURATION_JITTER_MIN + self.next_f32() * DURATION_JITTER_SPAN;
            let duration_secs = (base_dur_secs * jitter).max(MIN_STAR_DURATION_SECS);
            let phase_offset_deg = self.next_f32() * 360.0;
            self.slots[idx] = StarSlot {
                active: true,
                birth_secs: self.clock_secs,
                duration_secs,
                phase_offset_deg,
                cached_alpha: 0.0,
            };
            spawned += 1;
        }

        // Prevent accumulated bursts after stalls or when the target count is already reached.
        self.spawn_accum_secs = self.spawn_accum_secs.min(spawn_interval_secs);
    }

    fn sample(&self, led: LedSpatialInfo, ctx: &EffectContext, params: &EffectParams) -> RgbColor {
        let bg = self.cached_uniform_bg.unwrap_or_else(|| {
            sample_layer_f32(
                params.starlight_bg_mode,
                params.starlight_bg_color,
                led,
                ctx,
                params,
            )
        });
        let Some(slot) = self.slots.get(led.slot) else {
            return rgb_f32_to_u8(bg);
        };
        if !slot.active || slot.duration_secs <= 0.0 {
            return rgb_f32_to_u8(bg);
        }
        let alpha = slot.cached_alpha;
        let star_ctx = EffectContext {
            phase_deg: (ctx.phase_deg + slot.phase_offset_deg).rem_euclid(360.0),
            ..*ctx
        };
        let fg = sample_layer_f32(
            params.starlight_star_mode,
            params.starlight_star_color,
            led,
            &star_ctx,
            params,
        );
        let dither = if 0.0 < alpha && alpha < 1.0 {
            let frac =
                ((self.frame_counter as f32 * 0.618_034 + led.slot as f32 * 0.381_966).fract())
                    - 0.5;
            frac * 0.75
        } else {
            0.0
        };
        rgb_f32_to_u8((
            bg.0 + (fg.0 - bg.0) * alpha + dither,
            bg.1 + (fg.1 - bg.1) * alpha + dither,
            bg.2 + (fg.2 - bg.2) * alpha + dither,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_led(slot: usize) -> LedSpatialInfo {
        LedSpatialInfo {
            slot,
            index: slot,
            is_light_bar: false,
            x: slot as f32,
            y: 0.0,
            nx: 0.5,
            ny: 0.5,
            radial_norm: 0.0,
        }
    }

    fn test_ctx(phase_deg: f32) -> EffectContext {
        EffectContext {
            phase_deg,
            time_secs: 0.0,
            speed_deg_per_sec: 90.0,
        }
    }

    #[test]
    fn test_starlight_fade_curve_and_blend() {
        let bg = RgbColor::new(10, 20, 30);
        let fg = RgbColor::new(250, 220, 190);
        let mut params = EffectParams::default();
        params.starlight_bg_mode = StarlightLayerMode::Static;
        params.starlight_bg_color = bg;
        params.starlight_star_mode = StarlightLayerMode::Static;
        params.starlight_star_color = fg;
        params.starlight_count = 1;
        params.starlight_fade_ms = 1000;

        let mut effect = StarlightEffect::new();
        let led = test_led(0);
        let ctx = test_ctx(0.0);

        // Inactive slot returns background unchanged.
        assert_eq!(effect.sample(led, &ctx, &params), bg);

        // Activate a known star slot directly to assert exact raised-cosine curve behavior.
        effect.slots[0] = StarSlot {
            active: true,
            birth_secs: effect.clock_secs,
            duration_secs: 1.0,
            phase_offset_deg: 0.0,
            cached_alpha: 0.0,
        };
        assert_eq!(effect.sample(led, &ctx, &params), bg);

        // Near start (t = 0.05): zero-slope sin² easing keeps alpha very small (~0.0245).
        effect.tick(0.05, &ctx, &params);
        let early = effect.sample(led, &ctx, &params);
        assert!(
            early.r >= bg.r && early.r - bg.r <= 10,
            "expected gentle start near t=0.05, got early.r={} (bg.r={})",
            early.r,
            bg.r
        );

        // Quarter way through (t = 0.25): sin²(π/4) = 0.5 exact midpoint blend.
        effect.tick(0.20, &ctx, &params);
        let quarter = effect.sample(led, &ctx, &params);
        assert_eq!(quarter, RgbColor::new(130, 120, 110));

        // Midpoint (t = 0.5): peaks at fg.
        effect.tick(0.25, &ctx, &params);
        let mid = effect.sample(led, &ctx, &params);
        assert_eq!(mid, fg);

        // Three-quarter way through (t = 0.75): fades back down symmetrically.
        effect.tick(0.25, &ctx, &params);
        let three_quarter = effect.sample(led, &ctx, &params);
        assert_eq!(three_quarter, quarter);

        // After duration expires: slot deactivates and returns bg.
        effect.tick(0.30, &ctx, &params);
        assert!(!effect.slots[0].active);
        assert_eq!(effect.sample(led, &ctx, &params), bg);
    }

    #[test]
    fn test_starlight_respects_count_bound() {
        let mut params = EffectParams::default();
        params.starlight_count = 5;
        params.starlight_fade_ms = 600;

        let mut effect = StarlightEffect::new();
        let ctx = test_ctx(0.0);

        for _ in 0..200 {
            effect.tick(0.05, &ctx, &params);
            assert!(
                effect.active_count() <= params.starlight_count as usize,
                "active star count {} exceeded limit {}",
                effect.active_count(),
                params.starlight_count
            );
        }

        // Guard against invalid delta times.
        let before = effect.active_count();
        effect.tick(0.0, &ctx, &params);
        effect.tick(-1.0, &ctx, &params);
        effect.tick(f32::NAN, &ctx, &params);
        effect.tick(f32::INFINITY, &ctx, &params);
        assert_eq!(effect.active_count(), before);

        // Lowering target count stops new spawns until existing stars expire naturally.
        params.starlight_count = 2;
        for _ in 0..100 {
            effect.tick(0.05, &ctx, &params);
        }
        assert!(effect.active_count() <= 2);
    }

    #[test]
    fn test_starlight_supports_all_layer_modes() {
        let modes = [
            StarlightLayerMode::Static,
            StarlightLayerMode::ColorWave,
            StarlightLayerMode::RainbowFull,
        ];
        let led = test_led(3);
        let ctx = test_ctx(45.0);

        let mut effect = StarlightEffect::new();
        effect.clock_secs = 0.5;
        effect.slots[3] = StarSlot {
            active: true,
            birth_secs: 0.0,
            duration_secs: 1.0,
            phase_offset_deg: 120.0,
            cached_alpha: 1.0,
        };

        for bg_mode in modes {
            for star_mode in modes {
                let mut params = EffectParams::default();
                params.starlight_bg_mode = bg_mode;
                params.starlight_bg_color = RgbColor::new(0, 0, 0);
                params.starlight_star_mode = star_mode;
                params.starlight_star_color = RgbColor::new(255, 255, 255);

                let expected_star_ctx = EffectContext {
                    phase_deg: (ctx.phase_deg + 120.0).rem_euclid(360.0),
                    ..ctx
                };
                let expected = rgb_f32_to_u8(sample_layer_f32(
                    star_mode,
                    params.starlight_star_color,
                    led,
                    &expected_star_ctx,
                    &params,
                ));
                assert_eq!(effect.sample(led, &ctx, &params), expected);
            }
        }
    }
}
