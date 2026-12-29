use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::backend::{BackendKind, BackendPreference};
use crate::effects::aurora::AuroraEffect;
use crate::effects::breathing::BreathingEffect;
use crate::effects::color_math::{apply_brightness, apply_hardware_color_pipeline, pack_rgb_u32};
use crate::effects::heatmap::HeatmapEffect;
use crate::effects::reactive_ripple::ReactiveRippleEffect;
use crate::effects::scanner::ScannerEffect;
use crate::effects::starlight::StarlightEffect;
use crate::effects::{
    color_wave::sample_color_wave, led_spatial_info, rainbow_full::sample_rainbow_full, Effect,
    EffectContext, EffectParams,
};
use crate::layout::{
    find_key_index_by_id, find_light_bar_index_by_id, KEYS, KEY_COUNT, LIGHT_BAR_COUNT,
    LIGHT_BAR_ZONES, TOTAL_LED_SLOTS,
};
use crate::win_platform;

const DEFAULT_COLOR: (u8, u8, u8) = (0, 170, 255);
const DEFAULT_RAINBOW_SPEED: f32 = 90.0;
const MIN_RAINBOW_SPEED: f32 = 5.0;
const MAX_RAINBOW_SPEED: f32 = 360.0;
pub const DEFAULT_AFK_TIMEOUT_SECS: u16 = 60;
pub const MIN_AFK_TIMEOUT_SECS: u16 = 10;
pub const MAX_AFK_TIMEOUT_SECS: u16 = 600;
const CONFIG_VERSION: u32 = 5;
const CONFIG_FILE_NAME: &str = "config.json";
const CONFIG_APP_DIR: &str = "g316x_rgb";

pub fn normalize_language(code: &str) -> &'static str {
    match code.trim().to_ascii_lowercase().as_str() {
        "en" => "en",
        "it" => "it",
        "es" => "es",
        "fr" => "fr",
        "de" => "de",
        _ => "en",
    }
}

fn default_language() -> String {
    "en".to_string()
}

fn default_afk_enabled() -> bool {
    true
}

fn default_afk_timeout_secs() -> u16 {
    DEFAULT_AFK_TIMEOUT_SECS
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

impl Default for RgbColor {
    fn default() -> Self {
        Self::new(DEFAULT_COLOR.0, DEFAULT_COLOR.1, DEFAULT_COLOR.2)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedMode {
    Static(u8, u8, u8),
    Rainbow,
    RainbowFull,
    Starlight,
    ReactiveRipple,
    Breathing,
    Aurora,
    Heatmap,
    Scanner,
}

impl LedMode {
    pub fn dto_key(self) -> &'static str {
        match self {
            Self::Static(_, _, _) => "static",
            Self::Rainbow => "rainbow",
            Self::RainbowFull => "rainbowFull",
            Self::Starlight => "starlight",
            Self::ReactiveRipple => "reactiveRipple",
            Self::Breathing => "breathing",
            Self::Aurora => "aurora",
            Self::Heatmap => "heatmap",
            Self::Scanner => "scanner",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LedIndex {
    Key(usize),
    LightBar(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedColorUpdate {
    pub id: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModeCounts {
    pub key_static: usize,
    pub key_rainbow: usize,
    pub bar_static: usize,
    pub bar_rainbow: usize,
}

#[derive(Debug, Clone)]
pub struct ConnectionInfo {
    pub connected: bool,
    pub status_message: String,
    pub last_error: Option<String>,
    pub conflict_warning: Option<String>,
    pub frames_sent: u64,
    pub is_afk: bool,
    pub idle_secs: u64,
    pub backend_kind: BackendKind,
    pub lamparray_unavailable: bool,
}

impl Default for ConnectionInfo {
    fn default() -> Self {
        Self {
            connected: false,
            status_message: "Initializing RGB backend...".to_string(),
            last_error: None,
            conflict_warning: None,
            frames_sent: 0,
            is_afk: false,
            idle_secs: 0,
            backend_kind: BackendKind::LogiLedSdk,
            lamparray_unavailable: false,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct SavedLedEntry {
    id: u8,
    name: String,
    mode: LedMode,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct KeyboardConfig {
    version: u32,
    #[serde(default = "default_language")]
    language: String,
    #[serde(default)]
    backend_preference: BackendPreference,
    rainbow_speed_deg_per_sec: f32,
    #[serde(default = "default_afk_enabled")]
    afk_enabled: bool,
    #[serde(default = "default_afk_timeout_secs")]
    afk_timeout_secs: u16,
    #[serde(default)]
    effect_params: EffectParams,
    keys: Vec<SavedLedEntry>,
    light_bar: Vec<SavedLedEntry>,
}

/// Converts HSV (`h_deg` in degrees, `s` and `v` in `0.0..=1.0`) to RGB (`u8`).
pub fn hsv_to_rgb(h_deg: f32, s: f32, v: f32) -> RgbColor {
    let hue = h_deg.rem_euclid(360.0);
    let sat = s.clamp(0.0, 1.0);
    let val = v.clamp(0.0, 1.0);

    let c = val * sat;
    let sector = hue / 60.0;
    let x = c * (1.0 - ((sector.rem_euclid(2.0)) - 1.0).abs());
    let m = val - c;

    let (r1, g1, b1) = if hue < 60.0 {
        (c, x, 0.0)
    } else if hue < 120.0 {
        (x, c, 0.0)
    } else if hue < 180.0 {
        (0.0, c, x)
    } else if hue < 240.0 {
        (0.0, x, c)
    } else if hue < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    let to_u8 = |chan: f32| -> u8 { ((chan + m) * 255.0).round().clamp(0.0, 255.0) as u8 };

    RgbColor::new(to_u8(r1), to_u8(g1), to_u8(b1))
}

/// Event-driven wakeup signal shared between state mutators and the HID render worker.
#[derive(Debug)]
pub struct RenderSignal {
    seq: AtomicU64,
    mutex: Mutex<()>,
    cv: Condvar,
}

impl Default for RenderSignal {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderSignal {
    pub fn new() -> Self {
        Self {
            seq: AtomicU64::new(0),
            mutex: Mutex::new(()),
            cv: Condvar::new(),
        }
    }

    pub fn notify(&self) {
        let _guard = self.mutex.lock().unwrap_or_else(|p| p.into_inner());
        self.seq.fetch_add(1, Ordering::Release);
        self.cv.notify_one();
    }

    /// Lock-free wakeup safe to call inside `WH_KEYBOARD_LL` hooks.
    pub fn try_notify(&self) {
        self.seq.fetch_add(1, Ordering::Release);
        if let Ok(_guard) = self.mutex.try_lock() {
            self.cv.notify_one();
        }
    }

    pub fn current_seq(&self) -> u64 {
        self.seq.load(Ordering::Acquire)
    }

    pub fn wait_timeout_since(&self, seen_seq: u64, timeout: Duration) -> u64 {
        let current = self.current_seq();
        if current != seen_seq || timeout.is_zero() {
            return current;
        }

        let deadline = Instant::now() + timeout;
        let mut guard = self.mutex.lock().unwrap_or_else(|p| p.into_inner());
        loop {
            let latest = self.current_seq();
            if latest != seen_seq {
                return latest;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return latest;
            }
            let (new_guard, wait_res) = self
                .cv
                .wait_timeout(guard, remaining)
                .unwrap_or_else(|p| p.into_inner());
            guard = new_guard;
            let latest = self.current_seq();
            if latest != seen_seq || wait_res.timed_out() {
                return latest;
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct KeyboardState {
    key_modes: Vec<LedMode>,
    light_bar_modes: Vec<LedMode>,
    language: String,
    backend_preference: BackendPreference,
    rainbow_phase: f32,
    elapsed_secs: f32,
    rainbow_speed_deg_per_sec: f32,
    effect_params: EffectParams,
    starlight: StarlightEffect,
    reactive_ripple: ReactiveRippleEffect,
    breathing: BreathingEffect,
    aurora: AuroraEffect,
    heatmap: HeatmapEffect,
    scanner: ScannerEffect,
    afk_enabled: bool,
    afk_timeout_secs: u16,
    config_revision: u64,
    connection: ConnectionInfo,
    reconnect_requested: bool,
    render_signal: Arc<RenderSignal>,
}

impl Default for KeyboardState {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyboardState {
    pub fn new() -> Self {
        let initial_mode = LedMode::Static(DEFAULT_COLOR.0, DEFAULT_COLOR.1, DEFAULT_COLOR.2);
        Self {
            key_modes: vec![initial_mode; KEY_COUNT],
            light_bar_modes: vec![initial_mode; LIGHT_BAR_COUNT],
            language: default_language(),
            backend_preference: BackendPreference::default(),
            rainbow_phase: 0.0,
            elapsed_secs: 0.0,
            rainbow_speed_deg_per_sec: DEFAULT_RAINBOW_SPEED,
            effect_params: EffectParams::default(),
            starlight: StarlightEffect::new(),
            reactive_ripple: ReactiveRippleEffect::new(),
            breathing: BreathingEffect::new(),
            aurora: AuroraEffect::new(),
            heatmap: HeatmapEffect::new(),
            scanner: ScannerEffect::new(),
            afk_enabled: default_afk_enabled(),
            afk_timeout_secs: DEFAULT_AFK_TIMEOUT_SECS,
            config_revision: 0,
            connection: ConnectionInfo::default(),
            reconnect_requested: false,
            render_signal: Arc::new(RenderSignal::new()),
        }
    }

    pub fn backend_preference(&self) -> BackendPreference {
        self.backend_preference
    }

    pub fn set_backend_preference(&mut self, pref: BackendPreference) {
        if self.backend_preference != pref {
            self.backend_preference = pref;
            self.config_revision = self.config_revision.saturating_add(1);
        }
    }

    pub fn set_backend_kind(&mut self, kind: BackendKind) {
        self.connection.backend_kind = kind;
    }

    pub fn render_signal(&self) -> Arc<RenderSignal> {
        Arc::clone(&self.render_signal)
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn set_language(&mut self, code: &str) {
        let normalized = normalize_language(code);
        if self.language != normalized {
            self.language = normalized.to_string();
            self.config_revision = self.config_revision.saturating_add(1);
        }
    }

    pub fn get_mode(&self, target: LedIndex) -> Option<LedMode> {
        match target {
            LedIndex::Key(idx) => self.key_modes.get(idx).copied(),
            LedIndex::LightBar(idx) => self.light_bar_modes.get(idx).copied(),
        }
    }

    fn set_mode_inner(&mut self, target: LedIndex, mode: LedMode) -> bool {
        let changed = match target {
            LedIndex::Key(idx) => match self.key_modes.get_mut(idx) {
                Some(slot) if *slot != mode => {
                    *slot = mode;
                    true
                }
                _ => false,
            },
            LedIndex::LightBar(idx) => match self.light_bar_modes.get_mut(idx) {
                Some(slot) if *slot != mode => {
                    *slot = mode;
                    true
                }
                _ => false,
            },
        };
        if changed {
            self.config_revision = self.config_revision.saturating_add(1);
        }
        changed
    }

    pub fn set_mode(&mut self, target: LedIndex, mode: LedMode) {
        let changed = self.set_mode_inner(target, mode);
        let is_valid = match target {
            LedIndex::Key(idx) => idx < self.key_modes.len(),
            LedIndex::LightBar(idx) => idx < self.light_bar_modes.len(),
        };
        if changed {
            self.sync_starlight_active_slots();
            self.render_signal.notify();
        } else if is_valid
            && matches!(
                mode,
                LedMode::ReactiveRipple | LedMode::Starlight | LedMode::Heatmap
            )
        {
            self.sync_starlight_active_slots();
            self.config_revision = self.config_revision.saturating_add(1);
            self.render_signal.notify();
        }
    }

    pub fn set_mode_for_many(&mut self, targets: &[LedIndex], mode: LedMode) {
        let mut any_changed = false;
        let mut any_valid = false;
        for &target in targets {
            let valid = match target {
                LedIndex::Key(idx) => idx < self.key_modes.len(),
                LedIndex::LightBar(idx) => idx < self.light_bar_modes.len(),
            };
            if valid {
                any_valid = true;
            }
            if self.set_mode_inner(target, mode) {
                any_changed = true;
            }
        }
        if any_changed {
            self.sync_starlight_active_slots();
            self.render_signal.notify();
        } else if any_valid
            && matches!(
                mode,
                LedMode::ReactiveRipple | LedMode::Starlight | LedMode::Heatmap
            )
        {
            self.sync_starlight_active_slots();
            self.config_revision = self.config_revision.saturating_add(1);
            self.render_signal.notify();
        }
    }

    pub fn set_all_mode(&mut self, mode: LedMode) {
        self.key_modes.fill(mode);
        self.light_bar_modes.fill(mode);
        self.sync_starlight_active_slots();
        self.config_revision = self.config_revision.saturating_add(1);
        self.render_signal.notify();
    }

    fn sync_starlight_active_slots(&mut self) {
        let mut active = [false; TOTAL_LED_SLOTS];
        for (i, m) in self.key_modes.iter().enumerate() {
            if matches!(m, LedMode::Starlight) {
                active[i] = true;
            }
        }
        for (i, m) in self.light_bar_modes.iter().enumerate() {
            if matches!(m, LedMode::Starlight) {
                active[KEY_COUNT + i] = true;
            }
        }
        self.starlight.set_active_slots(&active);
    }

    pub fn set_all_rainbow(&mut self) {
        self.set_all_mode(LedMode::Rainbow);
    }

    pub fn has_any_rainbow(&self) -> bool {
        self.has_any_continuous_effect()
    }

    pub fn has_any_continuous_effect(&self) -> bool {
        let is_continuous = |m: &LedMode| {
            matches!(
                m,
                LedMode::Rainbow
                    | LedMode::RainbowFull
                    | LedMode::Starlight
                    | LedMode::Breathing
                    | LedMode::Aurora
                    | LedMode::Scanner
            )
        };
        self.key_modes.iter().any(is_continuous) || self.light_bar_modes.iter().any(is_continuous)
    }

    pub fn has_any_reactive_ripple(&self) -> bool {
        let is_reactive =
            |m: &LedMode| matches!(m, LedMode::ReactiveRipple | LedMode::Heatmap);
        self.key_modes.iter().any(is_reactive) || self.light_bar_modes.iter().any(is_reactive)
    }

    pub fn has_any_heatmap(&self) -> bool {
        self.key_modes.iter().any(|m| matches!(m, LedMode::Heatmap))
            || self
                .light_bar_modes
                .iter()
                .any(|m| matches!(m, LedMode::Heatmap))
    }

    pub fn has_active_ripples(&self) -> bool {
        self.reactive_ripple.has_active_ripples() || self.heatmap.has_active_heat()
    }

    pub fn trigger_ripple_key(&mut self, key_index: usize) {
        let hue_seed = self.rainbow_phase;
        if self
            .key_modes
            .iter()
            .any(|m| matches!(m, LedMode::ReactiveRipple))
            || self
                .light_bar_modes
                .iter()
                .any(|m| matches!(m, LedMode::ReactiveRipple))
        {
            self.reactive_ripple
                .trigger_key_index(key_index, hue_seed, &self.effect_params);
        }
        if self.has_any_heatmap() {
            let hp = self.effect_params.heatmap_params();
            self.heatmap.trigger_key_index(key_index, &hp);
        }
        self.render_signal.try_notify();
    }

    pub fn effect_params(&self) -> EffectParams {
        self.effect_params
    }

    pub fn set_effect_params(&mut self, params: EffectParams) {
        let clamped = params.clamped();
        if self.effect_params != clamped {
            self.effect_params = clamped;
            self.config_revision = self.config_revision.saturating_add(1);
            self.render_signal.notify();
        }
    }

    pub fn mode_counts(&self) -> ModeCounts {
        let mut counts = ModeCounts::default();
        for mode in &self.key_modes {
            match mode {
                LedMode::Static(_, _, _) => counts.key_static += 1,
                _ => counts.key_rainbow += 1,
            }
        }
        for mode in &self.light_bar_modes {
            match mode {
                LedMode::Static(_, _, _) => counts.bar_static += 1,
                _ => counts.bar_rainbow += 1,
            }
        }
        counts
    }

    pub fn mode_counts_by_key(&self) -> (std::collections::BTreeMap<&'static str, usize>, std::collections::BTreeMap<&'static str, usize>) {
        let mut key_map = std::collections::BTreeMap::new();
        let mut bar_map = std::collections::BTreeMap::new();
        for mode in &self.key_modes {
            *key_map.entry(mode.dto_key()).or_insert(0) += 1;
        }
        for mode in &self.light_bar_modes {
            *bar_map.entry(mode.dto_key()).or_insert(0) += 1;
        }
        (key_map, bar_map)
    }

    fn effect_context(&self) -> EffectContext {
        EffectContext {
            phase_deg: self.rainbow_phase,
            time_secs: self.elapsed_secs,
            speed_deg_per_sec: self.rainbow_speed_deg_per_sec,
        }
    }

    pub fn advance_effects(&mut self, dt_secs: f32) {
        if dt_secs > 0.0 && dt_secs.is_finite() {
            let clamped_dt = dt_secs.min(0.25);
            if !self.has_any_continuous_effect() && !self.has_active_ripples() {
                return;
            }
            self.elapsed_secs += clamped_dt;
            let delta = clamped_dt * self.rainbow_speed_deg_per_sec;
            self.rainbow_phase = (self.rainbow_phase + delta).rem_euclid(360.0);
            let ctx = self.effect_context();
            let params = self.effect_params;
            if self.key_modes.iter().any(|m| matches!(m, LedMode::Starlight))
                || self
                    .light_bar_modes
                    .iter()
                    .any(|m| matches!(m, LedMode::Starlight))
            {
                self.starlight.tick(clamped_dt, &ctx, &params);
            }
            if self.reactive_ripple.has_active_ripples()
                || self
                    .key_modes
                    .iter()
                    .any(|m| matches!(m, LedMode::ReactiveRipple))
                || self
                    .light_bar_modes
                    .iter()
                    .any(|m| matches!(m, LedMode::ReactiveRipple))
            {
                self.reactive_ripple.tick(clamped_dt, &ctx, &params);
            }
            if self.key_modes.iter().any(|m| matches!(m, LedMode::Breathing))
                || self
                    .light_bar_modes
                    .iter()
                    .any(|m| matches!(m, LedMode::Breathing))
            {
                let bp = params.breathing_params();
                self.breathing.tick(clamped_dt, &bp);
            }
            if self.key_modes.iter().any(|m| matches!(m, LedMode::Aurora))
                || self
                    .light_bar_modes
                    .iter()
                    .any(|m| matches!(m, LedMode::Aurora))
            {
                let ap = params.aurora_params();
                self.aurora.tick(clamped_dt, &ap);
            }
            if self.heatmap.has_active_heat() || self.has_any_heatmap() {
                let hp = params.heatmap_params();
                self.heatmap.tick(clamped_dt, &hp);
            }
            if self.key_modes.iter().any(|m| matches!(m, LedMode::Scanner))
                || self
                    .light_bar_modes
                    .iter()
                    .any(|m| matches!(m, LedMode::Scanner))
            {
                let sp = params.scanner_params();
                self.scanner.tick(clamped_dt, &sp);
            }
        }
    }

    pub fn advance_rainbow(&mut self, dt_secs: f32) {
        self.advance_effects(dt_secs);
    }

    pub fn rainbow_speed(&self) -> f32 {
        self.rainbow_speed_deg_per_sec
    }

    pub fn set_rainbow_speed(&mut self, speed: f32) {
        if speed.is_finite() {
            let clamped = speed.clamp(MIN_RAINBOW_SPEED, MAX_RAINBOW_SPEED);
            if (clamped - self.rainbow_speed_deg_per_sec).abs() > f32::EPSILON {
                self.rainbow_speed_deg_per_sec = clamped;
                self.config_revision = self.config_revision.saturating_add(1);
                self.render_signal.notify();
            }
        }
    }

    pub fn afk_enabled(&self) -> bool {
        self.afk_enabled
    }

    pub fn set_afk_enabled(&mut self, enabled: bool) {
        if self.afk_enabled != enabled {
            self.afk_enabled = enabled;
            self.config_revision = self.config_revision.saturating_add(1);
            self.render_signal.notify();
        }
    }

    pub fn afk_timeout_secs(&self) -> u16 {
        self.afk_timeout_secs
    }

    pub fn set_afk_timeout_secs(&mut self, secs: u16) {
        let clamped = secs.clamp(MIN_AFK_TIMEOUT_SECS, MAX_AFK_TIMEOUT_SECS);
        if self.afk_timeout_secs != clamped {
            self.afk_timeout_secs = clamped;
            self.config_revision = self.config_revision.saturating_add(1);
            self.render_signal.notify();
        }
    }

    pub fn config_revision(&self) -> u64 {
        self.config_revision
    }

    pub fn set_activity_status(&mut self, is_afk: bool, idle_secs: u64) {
        self.connection.is_afk = is_afk;
        self.connection.idle_secs = idle_secs;
    }

    pub fn request_reconnect(&mut self) {
        self.reconnect_requested = true;
        self.render_signal.notify();
    }

    pub fn take_reconnect_request(&mut self) -> bool {
        let requested = self.reconnect_requested;
        self.reconnect_requested = false;
        requested
    }

    pub fn connection(&self) -> &ConnectionInfo {
        &self.connection
    }

    pub fn set_connection_status(
        &mut self,
        connected: bool,
        status_message: String,
        last_error: Option<String>,
    ) {
        self.connection.connected = connected;
        self.connection.status_message = status_message;
        self.connection.last_error = last_error;
    }

    pub fn set_conflict_warning(&mut self, warning: Option<String>) {
        self.connection.conflict_warning = warning;
    }

    pub fn set_lamparray_unavailable(&mut self, unavailable: bool) {
        self.connection.lamparray_unavailable = unavailable;
    }

    pub fn increment_frames_sent(&mut self) {
        self.connection.frames_sent = self.connection.frames_sent.saturating_add(1);
    }

    fn resolve_raw_color(&self, target: LedIndex) -> RgbColor {
        let mode = self.get_mode(target).unwrap_or(LedMode::Static(0, 0, 0));
        match mode {
            LedMode::Static(r, g, b) => RgbColor::new(r, g, b),
            LedMode::Rainbow => {
                let led = led_spatial_info(target);
                let ctx = self.effect_context();
                sample_color_wave(led, &ctx, &self.effect_params)
            }
            LedMode::RainbowFull => {
                let ctx = self.effect_context();
                sample_rainbow_full(&ctx)
            }
            LedMode::Starlight => {
                let led = led_spatial_info(target);
                let ctx = self.effect_context();
                self.starlight.sample(led, &ctx, &self.effect_params)
            }
            LedMode::ReactiveRipple => {
                let led = led_spatial_info(target);
                let ctx = self.effect_context();
                self.reactive_ripple.sample_with_bg(
                    led,
                    &ctx,
                    &self.effect_params,
                    self.effect_params.ripple_bg_color,
                )
            }
            LedMode::Breathing => {
                let led = led_spatial_info(target);
                let ctx = self.effect_context();
                let bp = self.effect_params.breathing_params();
                self.breathing.sample(led, &ctx, &bp)
            }
            LedMode::Aurora => {
                let led = led_spatial_info(target);
                let ctx = self.effect_context();
                let ap = self.effect_params.aurora_params();
                self.aurora.sample(led, &ctx, &ap)
            }
            LedMode::Heatmap => {
                let led = led_spatial_info(target);
                let hp = self.effect_params.heatmap_params();
                self.heatmap.sample(led, &hp)
            }
            LedMode::Scanner => {
                let led = led_spatial_info(target);
                let ctx = self.effect_context();
                let sp = self.effect_params.scanner_params();
                self.scanner.sample(led, &ctx, &sp)
            }
        }
    }

    /// Resolves color for WebView sRGB UI preview (applies brightness, skips hardware gamma).
    pub fn resolve_color(&self, target: LedIndex) -> RgbColor {
        let raw = self.resolve_raw_color(target);
        apply_brightness(raw, self.effect_params.brightness)
    }

    /// Resolves color for physical hardware output (applies brightness + optional gamma 2.2).
    pub fn resolve_hardware_color(&self, target: LedIndex) -> RgbColor {
        let raw = self.resolve_raw_color(target);
        apply_hardware_color_pipeline(
            raw,
            self.effect_params.brightness,
            self.effect_params.gamma_correction,
        )
    }

    /// Fills the caller's pre-allocated buffers with the exact ordered per-key (97)
    /// and light bar (30) color snapshots for hardware output without heap allocation.
    pub fn fill_frame_snapshot(
        &self,
        key_out: &mut Vec<LedColorUpdate>,
        bar_out: &mut Vec<LedColorUpdate>,
    ) {
        key_out.clear();
        for (idx, key_def) in KEYS.iter().enumerate() {
            let color = self.resolve_hardware_color(LedIndex::Key(idx));
            key_out.push(LedColorUpdate {
                id: key_def.id,
                r: color.r,
                g: color.g,
                b: color.b,
            });
        }

        bar_out.clear();
        for (idx, zone_def) in LIGHT_BAR_ZONES.iter().enumerate() {
            let color = self.resolve_hardware_color(LedIndex::LightBar(idx));
            bar_out.push(LedColorUpdate {
                id: zone_def.id,
                r: color.r,
                g: color.g,
                b: color.b,
            });
        }
    }

    /// Fills packed `0xRRGGBB` arrays for the UI frame channel without heap allocations.
    /// Returns `true` if any key or lightbar LED changed relative to the passed buffers.
    pub fn fill_packed_ui_frame(
        &self,
        keys_out: &mut [u32; KEY_COUNT],
        bar_out: &mut [u32; LIGHT_BAR_COUNT],
    ) -> bool {
        let mut changed = false;
        for idx in 0..KEY_COUNT {
            let packed = pack_rgb_u32(self.resolve_color(LedIndex::Key(idx)));
            if keys_out[idx] != packed {
                keys_out[idx] = packed;
                changed = true;
            }
        }
        for idx in 0..LIGHT_BAR_COUNT {
            let packed = pack_rgb_u32(self.resolve_color(LedIndex::LightBar(idx)));
            if bar_out[idx] != packed {
                bar_out[idx] = packed;
                changed = true;
            }
        }
        changed
    }

    /// Builds the exact ordered per-key (97) and light bar (30) color snapshots.
    pub fn build_frame_snapshot(&self) -> (Vec<LedColorUpdate>, Vec<LedColorUpdate>) {
        let mut key_updates = Vec::with_capacity(KEYS.len());
        let mut bar_updates = Vec::with_capacity(LIGHT_BAR_ZONES.len());
        self.fill_frame_snapshot(&mut key_updates, &mut bar_updates);
        (key_updates, bar_updates)
    }

    pub fn default_config_path() -> PathBuf {
        #[cfg(windows)]
        {
            if let Some(dir) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
                return PathBuf::from(dir).join(CONFIG_APP_DIR).join(CONFIG_FILE_NAME);
            }
            if let Some(dir) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
                return PathBuf::from(dir).join(CONFIG_APP_DIR).join(CONFIG_FILE_NAME);
            }
            match std::env::current_exe() {
                Ok(exe_path) => match exe_path.parent() {
                    Some(dir) => dir.join(CONFIG_FILE_NAME),
                    None => PathBuf::from(CONFIG_FILE_NAME),
                },
                Err(_) => PathBuf::from(CONFIG_FILE_NAME),
            }
        }
        #[cfg(not(windows))]
        {
            if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
                return PathBuf::from(dir).join(CONFIG_APP_DIR).join(CONFIG_FILE_NAME);
            }
            if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
                return PathBuf::from(home)
                    .join(".config")
                    .join(CONFIG_APP_DIR)
                    .join(CONFIG_FILE_NAME);
            }
            PathBuf::from(CONFIG_FILE_NAME)
        }
    }

    pub fn to_json_pretty(&self) -> Result<String, String> {
        let mut keys = Vec::with_capacity(KEYS.len());
        for (idx, key_def) in KEYS.iter().enumerate() {
            let mode = self
                .key_modes
                .get(idx)
                .copied()
                .unwrap_or(LedMode::Static(DEFAULT_COLOR.0, DEFAULT_COLOR.1, DEFAULT_COLOR.2));
            keys.push(SavedLedEntry {
                id: key_def.id,
                name: key_def.name.to_string(),
                mode,
            });
        }

        let mut light_bar = Vec::with_capacity(LIGHT_BAR_ZONES.len());
        for (idx, zone_def) in LIGHT_BAR_ZONES.iter().enumerate() {
            let mode = self
                .light_bar_modes
                .get(idx)
                .copied()
                .unwrap_or(LedMode::Static(DEFAULT_COLOR.0, DEFAULT_COLOR.1, DEFAULT_COLOR.2));
            light_bar.push(SavedLedEntry {
                id: zone_def.id,
                name: zone_def.name.to_string(),
                mode,
            });
        }

        let config = KeyboardConfig {
            version: CONFIG_VERSION,
            language: self.language.clone(),
            backend_preference: self.backend_preference,
            rainbow_speed_deg_per_sec: self.rainbow_speed_deg_per_sec,
            afk_enabled: self.afk_enabled,
            afk_timeout_secs: self.afk_timeout_secs,
            effect_params: self.effect_params,
            keys,
            light_bar,
        };

        serde_json::to_string_pretty(&config)
            .map_err(|err| format!("Errore serializzazione JSON: {err}"))
    }

    pub fn load_from_json_str(&mut self, raw: &str, source_label: &str) -> Result<(), String> {
        let config: KeyboardConfig = serde_json::from_str(raw)
            .map_err(|err| format!("Errore parsing JSON '{source_label}': {err}"))?;

        self.set_language(&config.language);
        self.set_backend_preference(config.backend_preference);
        self.set_rainbow_speed(config.rainbow_speed_deg_per_sec);
        self.set_afk_enabled(config.afk_enabled);
        self.set_afk_timeout_secs(config.afk_timeout_secs);
        self.effect_params = config.effect_params.clamped();

        for entry in config.keys {
            if let Some(idx) = find_key_index_by_id(entry.id) {
                if let Some(slot) = self.key_modes.get_mut(idx) {
                    *slot = entry.mode;
                }
            }
        }

        for entry in config.light_bar {
            if let Some(idx) = find_light_bar_index_by_id(entry.id) {
                if let Some(slot) = self.light_bar_modes.get_mut(idx) {
                    *slot = entry.mode;
                }
            }
        }

        self.sync_starlight_active_slots();
        self.config_revision = self.config_revision.saturating_add(1);
        self.render_signal.notify();
        Ok(())
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        let json = self.to_json_pretty()?;
        win_platform::write_file_atomic(path, json.as_bytes())
    }

    pub fn load_from_file(&mut self, path: &Path) -> Result<(), String> {
        let raw = fs::read_to_string(path)
            .map_err(|err| format!("Errore lettura file '{}': {err}", path.display()))?;
        self.load_from_json_str(&raw, &path.display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_canvas_dimensions_match_layout() {
        assert_eq!(crate::layout::CANVAS_WIDTH, 21);
        assert_eq!(crate::layout::CANVAS_HEIGHT, 6);
        for key in &KEYS {
            assert!(key.canvas_pos.0 < crate::layout::CANVAS_WIDTH);
            assert!(key.canvas_pos.1 < crate::layout::CANVAS_HEIGHT);
        }
    }

    #[test]
    fn test_hsv_to_rgb_primary_colors() {
        assert_eq!(hsv_to_rgb(0.0, 1.0, 1.0), RgbColor::new(255, 0, 0));
        assert_eq!(hsv_to_rgb(120.0, 1.0, 1.0), RgbColor::new(0, 255, 0));
        assert_eq!(hsv_to_rgb(240.0, 1.0, 1.0), RgbColor::new(0, 0, 255));
        assert_eq!(hsv_to_rgb(360.0, 1.0, 1.0), RgbColor::new(255, 0, 0));
        assert_eq!(hsv_to_rgb(180.0, 0.0, 0.5), RgbColor::new(128, 128, 128));
    }

    #[test]
    fn test_mixed_static_and_rainbow_adjacent_elements() {
        let mut state = KeyboardState::new();
        let mut params = state.effect_params();
        params.gamma_correction = false;
        state.set_effect_params(params);
        state.set_mode(LedIndex::Key(0), LedMode::Static(12, 34, 56));
        state.set_mode(LedIndex::Key(1), LedMode::Rainbow);
        state.set_mode(LedIndex::LightBar(0), LedMode::Static(200, 100, 50));
        state.set_mode(LedIndex::LightBar(1), LedMode::Rainbow);

        let (keys_t0, bar_t0) = state.build_frame_snapshot();
        assert_eq!(keys_t0.len(), KEY_COUNT);
        assert_eq!(bar_t0.len(), LIGHT_BAR_COUNT);
        assert_eq!((keys_t0[0].r, keys_t0[0].g, keys_t0[0].b), (12, 34, 56));
        assert_eq!((bar_t0[0].r, bar_t0[0].g, bar_t0[0].b), (200, 100, 50));

        let rainbow_key_t0 = (keys_t0[1].r, keys_t0[1].g, keys_t0[1].b);
        let rainbow_bar_t0 = (bar_t0[1].r, bar_t0[1].g, bar_t0[1].b);

        state.advance_rainbow(1.0);
        let (keys_t1, bar_t1) = state.build_frame_snapshot();
        assert_eq!((keys_t1[0].r, keys_t1[0].g, keys_t1[0].b), (12, 34, 56));
        assert_eq!((bar_t1[0].r, bar_t1[0].g, bar_t1[0].b), (200, 100, 50));
        assert_ne!((keys_t1[1].r, keys_t1[1].g, keys_t1[1].b), rainbow_key_t0);
        assert_ne!((bar_t1[1].r, bar_t1[1].g, bar_t1[1].b), rainbow_bar_t0);
    }

    #[test]
    fn test_set_all_rainbow() {
        let mut state = KeyboardState::new();
        state.set_all_rainbow();
        for idx in 0..KEY_COUNT {
            assert_eq!(state.get_mode(LedIndex::Key(idx)), Some(LedMode::Rainbow));
        }
        for idx in 0..LIGHT_BAR_COUNT {
            assert_eq!(
                state.get_mode(LedIndex::LightBar(idx)),
                Some(LedMode::Rainbow)
            );
        }
    }

    #[test]
    fn test_json_roundtrip() {
        let mut state = KeyboardState::new();
        state.set_rainbow_speed(145.5);
        state.set_mode(LedIndex::Key(5), LedMode::Static(255, 10, 20));
        state.set_mode(LedIndex::Key(88), LedMode::Rainbow);
        state.set_mode(LedIndex::LightBar(0), LedMode::Static(5, 250, 120));
        state.set_mode(LedIndex::LightBar(29), LedMode::Rainbow);

        let path = std::env::temp_dir().join("g316x_state_roundtrip_test.json");
        let save_res = state.save_to_file(&path);
        assert!(save_res.is_ok());

        let mut loaded = KeyboardState::new();
        let load_res = loaded.load_from_file(&path);
        let _ = fs::remove_file(&path);
        assert!(load_res.is_ok());

        assert!((loaded.rainbow_speed() - 145.5).abs() < 0.01);
        assert_eq!(
            loaded.get_mode(LedIndex::Key(5)),
            Some(LedMode::Static(255, 10, 20))
        );
        assert_eq!(loaded.get_mode(LedIndex::Key(88)), Some(LedMode::Rainbow));
        assert_eq!(
            loaded.get_mode(LedIndex::LightBar(0)),
            Some(LedMode::Static(5, 250, 120))
        );
        assert_eq!(
            loaded.get_mode(LedIndex::LightBar(29)),
            Some(LedMode::Rainbow)
        );
    }

    #[test]
    fn test_afk_config_revision_and_backward_compat() {
        let mut state = KeyboardState::new();
        assert!(state.afk_enabled());
        assert_eq!(state.afk_timeout_secs(), DEFAULT_AFK_TIMEOUT_SECS);
        assert!(!state.has_any_rainbow());
        let rev0 = state.config_revision();

        state.set_afk_timeout_secs(1);
        assert_eq!(state.afk_timeout_secs(), MIN_AFK_TIMEOUT_SECS);
        state.set_afk_timeout_secs(9999);
        assert_eq!(state.afk_timeout_secs(), MAX_AFK_TIMEOUT_SECS);
        state.set_afk_enabled(false);
        assert!(!state.afk_enabled());
        assert!(state.config_revision() > rev0);

        state.set_mode(LedIndex::Key(0), LedMode::Rainbow);
        assert!(state.has_any_rainbow());

        let legacy_json = r#"{
            "version": 1,
            "rainbow_speed_deg_per_sec": 75.0,
            "keys": [{ "id": 1, "name": "A", "mode": { "Static": [255, 0, 0] } }],
            "light_bar": []
        }"#;
        let path = std::env::temp_dir().join("g316x_legacy_v1_test.json");
        assert!(fs::write(&path, legacy_json).is_ok());

        let mut loaded = KeyboardState::new();
        loaded.set_afk_enabled(false);
        loaded.set_afk_timeout_secs(120);
        let res = loaded.load_from_file(&path);
        let _ = fs::remove_file(&path);
        assert!(res.is_ok());
        assert!(loaded.afk_enabled());
        assert_eq!(loaded.afk_timeout_secs(), DEFAULT_AFK_TIMEOUT_SECS);
        assert_eq!(loaded.get_mode(LedIndex::Key(0)), Some(LedMode::Static(255, 0, 0)));
    }

    #[test]
    fn test_mode_counts_and_lock_free_json() {
        let mut state = KeyboardState::new();
        let initial = state.mode_counts();
        assert_eq!(initial.key_static, KEY_COUNT);
        assert_eq!(initial.key_rainbow, 0);
        assert_eq!(initial.bar_static, LIGHT_BAR_COUNT);
        assert_eq!(initial.bar_rainbow, 0);

        state.set_mode(LedIndex::Key(0), LedMode::Rainbow);
        state.set_mode(LedIndex::Key(1), LedMode::Rainbow);
        state.set_mode(LedIndex::LightBar(0), LedMode::Rainbow);
        let updated = state.mode_counts();
        assert_eq!(updated.key_static, KEY_COUNT - 2);
        assert_eq!(updated.key_rainbow, 2);
        assert_eq!(updated.bar_static, LIGHT_BAR_COUNT - 1);
        assert_eq!(updated.bar_rainbow, 1);

        let json = state.to_json_pretty();
        assert!(json.is_ok());
        let mut restored = KeyboardState::new();
        assert!(restored
            .load_from_json_str(&json.unwrap_or_default(), "mem")
            .is_ok());
        assert_eq!(restored.mode_counts(), updated);
    }

    #[test]
    fn test_language_roundtrip_and_normalization() {
        let mut state = KeyboardState::new();
        assert_eq!(state.language(), "en");
        let rev0 = state.config_revision();

        // Setting same normalized language must not bump revision
        state.set_language("EN");
        assert_eq!(state.language(), "en");
        assert_eq!(state.config_revision(), rev0);

        state.set_language("  It ");
        assert_eq!(state.language(), "it");
        assert!(state.config_revision() > rev0);

        for (raw, expected) in [
            ("en", "en"),
            ("IT", "it"),
            ("es", "es"),
            ("fr", "fr"),
            ("de", "de"),
            ("jp", "en"),
            ("", "en"),
        ] {
            assert_eq!(normalize_language(raw), expected);
        }

        let path = std::env::temp_dir().join("g316x_lang_roundtrip_test.json");
        assert!(state.save_to_file(&path).is_ok());

        let mut loaded = KeyboardState::new();
        assert!(loaded.load_from_file(&path).is_ok());
        let _ = fs::remove_file(&path);
        assert_eq!(loaded.language(), "it");
    }

    #[test]
    fn test_missing_or_corrupt_config_returns_err() {
        let mut state = KeyboardState::new();
        let missing = std::env::temp_dir().join("g316x_definitely_missing_config_xyz.json");
        let _ = fs::remove_file(&missing);
        assert!(state.load_from_file(&missing).is_err());

        let corrupt = std::env::temp_dir().join("g316x_corrupt_config_test.json");
        assert!(fs::write(&corrupt, "{ not valid json").is_ok());
        assert!(state.load_from_file(&corrupt).is_err());
        let _ = fs::remove_file(&corrupt);
    }

    #[test]
    fn test_default_config_path_ends_with_config_json() {
        let path = KeyboardState::default_config_path();
        assert_eq!(
            path.file_name().and_then(|n| n.to_str()),
            Some(CONFIG_FILE_NAME)
        );
    }

    #[test]
    fn test_v4_effect_params_roundtrip_and_legacy_v3_compat() {
        use crate::effects::{RippleColorMode, StarlightLayerMode, WaveDirection};

        let mut state = KeyboardState::new();
        let mut params = state.effect_params();
        params.direction = WaveDirection::CenterOut;
        params.wave_width = 2.25;
        params.starlight_bg_mode = StarlightLayerMode::ColorWave;
        params.starlight_star_mode = StarlightLayerMode::RainbowFull;
        params.starlight_count = 24;
        params.starlight_fade_ms = 1800;
        params.ripple_color_mode = RippleColorMode::Static;
        params.ripple_color = RgbColor::new(255, 64, 128);
        params.ripple_fade_ms = 1100;
        params.ripple_speed = 22.5;
        state.set_effect_params(params);
        state.set_mode(LedIndex::Key(0), LedMode::Starlight);
        state.set_mode(LedIndex::Key(1), LedMode::RainbowFull);
        state.set_mode(LedIndex::LightBar(0), LedMode::ReactiveRipple);

        let json = state.to_json_pretty().expect("serialize v4");
        let mut restored = KeyboardState::new();
        restored.load_from_json_str(&json, "v4").expect("load v4");
        assert_eq!(restored.effect_params(), params);
        assert_eq!(restored.get_mode(LedIndex::Key(0)), Some(LedMode::Starlight));
        assert_eq!(restored.get_mode(LedIndex::Key(1)), Some(LedMode::RainbowFull));
        assert_eq!(
            restored.get_mode(LedIndex::LightBar(0)),
            Some(LedMode::ReactiveRipple)
        );

        let v3_legacy = r#"{
            "version": 3,
            "language": "en",
            "rainbow_speed_deg_per_sec": 90.0,
            "afk_enabled": true,
            "afk_timeout_secs": 60,
            "keys": [{ "id": 1, "name": "A", "mode": "Rainbow" }],
            "light_bar": []
        }"#;
        let mut from_v3 = KeyboardState::new();
        from_v3.load_from_json_str(v3_legacy, "v3").expect("load v3");
        assert_eq!(from_v3.effect_params(), EffectParams::default());
        assert_eq!(from_v3.get_mode(LedIndex::Key(0)), Some(LedMode::Rainbow));
    }

    #[test]
    fn test_reactive_ripple_and_starlight_always_bump_and_notify() {
        let mut state = KeyboardState::new();
        let signal = state.render_signal();

        for mode in [LedMode::ReactiveRipple, LedMode::Starlight] {
            // Switch from another mode via set_all_mode
            state.set_all_mode(LedMode::Rainbow);
            let rev_before = state.config_revision();
            let seq_before = signal.current_seq();
            state.set_all_mode(mode);
            assert!(state.config_revision() > rev_before);
            assert!(signal.current_seq() > seq_before);

            // Re-applying the exact same mode via set_all_mode
            let rev_reapply = state.config_revision();
            let seq_reapply = signal.current_seq();
            state.set_all_mode(mode);
            assert!(state.config_revision() > rev_reapply);
            assert!(signal.current_seq() > seq_reapply);

            // Re-applying the exact same mode via set_mode_for_many
            let rev_many = state.config_revision();
            let seq_many = signal.current_seq();
            state.set_mode_for_many(&[LedIndex::Key(0), LedIndex::LightBar(0)], mode);
            assert!(state.config_revision() > rev_many);
            assert!(signal.current_seq() > seq_many);

            // Re-applying the exact same mode via set_mode
            let rev_one = state.config_revision();
            let seq_one = signal.current_seq();
            state.set_mode(LedIndex::Key(1), mode);
            assert!(state.config_revision() > rev_one);
            assert!(signal.current_seq() > seq_one);
        }
    }

    #[test]
    fn test_reactive_ripple_all_black_snapshot_and_id_order() {
        let mut state = KeyboardState::new();
        state.set_all_mode(LedMode::Static(10, 20, 30));
        let (static_keys, static_bar) = state.build_frame_snapshot();
        let static_key_ids: Vec<u8> = static_keys.iter().map(|u| u.id).collect();
        let static_bar_ids: Vec<u8> = static_bar.iter().map(|u| u.id).collect();

        state.set_all_mode(LedMode::ReactiveRipple);
        assert!(!state.has_any_continuous_effect());
        assert!(state.has_any_reactive_ripple());
        assert!(!state.has_active_ripples());

        // Advancing with no active ripples must not stall or skip snapshot generation
        state.advance_effects(0.016);
        let (ripple_keys, ripple_bar) = state.build_frame_snapshot();
        assert_eq!(ripple_keys.len(), KEY_COUNT);
        assert_eq!(ripple_bar.len(), LIGHT_BAR_COUNT);
        assert_eq!(
            ripple_keys.iter().map(|u| u.id).collect::<Vec<_>>(),
            static_key_ids
        );
        assert_eq!(
            ripple_bar.iter().map(|u| u.id).collect::<Vec<_>>(),
            static_bar_ids
        );
        assert!(ripple_keys.iter().all(|u| (u.r, u.g, u.b) == (0, 0, 0)));
        assert!(ripple_bar.iter().all(|u| (u.r, u.g, u.b) == (0, 0, 0)));
    }

    #[test]
    fn test_legacy_hybrid_backend_preference_falls_back_to_sdk_and_lamparray_roundtrips() {
        let mut state = KeyboardState::new();
        let base_json = state.to_json_pretty().expect("serialize v5");
        let legacy_hybrid_json = base_json.replace(
            r#""backend_preference": "sdk""#,
            r#""backend_preference": "hybrid""#,
        );
        let mut loaded_hybrid = KeyboardState::new();
        loaded_hybrid
            .load_from_json_str(&legacy_hybrid_json, "legacy_hybrid")
            .expect("legacy hybrid must deserialize cleanly");
        assert_eq!(loaded_hybrid.backend_preference(), BackendPreference::Sdk);

        state.set_backend_preference(BackendPreference::LampArray);
        let la_json = state.to_json_pretty().expect("serialize lamp_array");
        assert!(la_json.contains(r#""backend_preference": "lamp_array""#));
        let mut loaded_la = KeyboardState::new();
        loaded_la
            .load_from_json_str(&la_json, "lamp_array")
            .expect("lamp_array must deserialize cleanly");
        assert_eq!(loaded_la.backend_preference(), BackendPreference::LampArray);
    }
}
