//! IPC bridge between the WebView frontend (HTML/CSS/JS) and the Rust backend.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::autostart;
use crate::backend::{BackendPreference, RenderTelemetry};
use crate::effects::{
    AuroraPalette, BreathingBarSync, BreathingColorMode, EffectParams, HeatmapPalette,
    RippleColorMode, ScannerMode, StarlightLayerMode, WaveDirection,
};
use crate::file_dialog::{self, FileDialogOutcome};
use crate::layout::{self, KEYS, KEY_COUNT, LIGHT_BAR_COUNT, LIGHT_BAR_ZONES};
use crate::logger;
use crate::state::{KeyboardState, LedIndex, LedMode, RgbColor};
use crate::tray;
use crate::win_platform;

const LOG_TAG: &str = "ipc";
const SLOW_LOCK_THRESHOLD: Duration = Duration::from_millis(10);
const AUTO_SAVE_DEBOUNCE: Duration = Duration::from_millis(400);
const HARDWARE_LABEL: &str = "Logitech G316 X 98 (VID 0x046D, PID 0xC36B)";

// ---------------------------------------------------------------------------
// Rust -> JS DTOs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyLayoutDto {
    pub index: usize,
    pub id: u8,
    pub name: &'static str,
    pub short_label: &'static str,
    pub ui_rect: [f32; 4],
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LightBarLayoutDto {
    pub zone_index: usize,
    pub id: u8,
    pub name: &'static str,
    pub canvas_x: u8,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutPayload {
    pub grid_width: f32,
    pub grid_height: f32,
    pub light_bar_position: &'static str,
    pub keys: Vec<KeyLayoutDto>,
    pub light_bar: Vec<LightBarLayoutDto>,
}

/// Accepts both `[r, g, b]` arrays (preferred by UI) and `{ r, g, b }` objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbColorDto(pub RgbColor);

impl Serialize for RgbColorDto {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        [self.0.r, self.0.g, self.0.b].serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for RgbColorDto {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Arr([u8; 3]),
            Obj { r: u8, g: u8, b: u8 },
        }
        match Repr::deserialize(deserializer)? {
            Repr::Arr([r, g, b]) => Ok(Self(RgbColor::new(r, g, b))),
            Repr::Obj { r, g, b } => Ok(Self(RgbColor::new(r, g, b))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum LedModeDto {
    Static { r: u8, g: u8, b: u8 },
    Rainbow,
    RainbowFull,
    Starlight,
    ReactiveRipple,
    Breathing,
    Aurora,
    Heatmap,
    Scanner,
}

impl From<LedMode> for LedModeDto {
    fn from(mode: LedMode) -> Self {
        match mode {
            LedMode::Static(r, g, b) => Self::Static { r, g, b },
            LedMode::Rainbow => Self::Rainbow,
            LedMode::RainbowFull => Self::RainbowFull,
            LedMode::Starlight => Self::Starlight,
            LedMode::ReactiveRipple => Self::ReactiveRipple,
            LedMode::Breathing => Self::Breathing,
            LedMode::Aurora => Self::Aurora,
            LedMode::Heatmap => Self::Heatmap,
            LedMode::Scanner => Self::Scanner,
        }
    }
}

impl From<LedModeDto> for LedMode {
    fn from(dto: LedModeDto) -> Self {
        match dto {
            LedModeDto::Static { r, g, b } => Self::Static(r, g, b),
            LedModeDto::Rainbow => Self::Rainbow,
            LedModeDto::RainbowFull => Self::RainbowFull,
            LedModeDto::Starlight => Self::Starlight,
            LedModeDto::ReactiveRipple => Self::ReactiveRipple,
            LedModeDto::Breathing => Self::Breathing,
            LedModeDto::Aurora => Self::Aurora,
            LedModeDto::Heatmap => Self::Heatmap,
            LedModeDto::Scanner => Self::Scanner,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectParamsDto {
    pub brightness: u8,
    pub gamma_correction: bool,
    pub direction: WaveDirection,
    pub wave_width: f32,
    pub starlight_bg_mode: StarlightLayerMode,
    pub starlight_bg_color: RgbColorDto,
    pub starlight_star_mode: StarlightLayerMode,
    pub starlight_star_color: RgbColorDto,
    pub starlight_count: u8,
    pub starlight_fade_ms: u16,
    pub ripple_color_mode: RippleColorMode,
    pub ripple_color: RgbColorDto,
    pub ripple_bg_color: RgbColorDto,
    pub ripple_fade_ms: u16,
    pub ripple_speed: f32,
    pub breathing_color_mode: BreathingColorMode,
    pub breathing_color_a: RgbColorDto,
    pub breathing_color_b: RgbColorDto,
    pub breathing_speed: f32,
    pub breathing_bar_sync: BreathingBarSync,
    pub aurora_palette: AuroraPalette,
    pub aurora_color_a: RgbColorDto,
    pub aurora_color_b: RgbColorDto,
    pub aurora_color_c: RgbColorDto,
    pub aurora_speed: f32,
    pub aurora_scale: f32,
    pub heatmap_palette: HeatmapPalette,
    pub heatmap_cold_color: RgbColorDto,
    pub heatmap_hot_color: RgbColorDto,
    pub heatmap_decay_secs: f32,
    pub heatmap_spread: f32,
    pub scanner_mode: ScannerMode,
    pub scanner_color: RgbColorDto,
    pub scanner_bg_color: RgbColorDto,
    pub scanner_speed: f32,
    pub scanner_width: f32,
}

impl From<EffectParams> for EffectParamsDto {
    fn from(p: EffectParams) -> Self {
        Self {
            brightness: p.brightness,
            gamma_correction: p.gamma_correction,
            direction: p.direction,
            wave_width: p.wave_width,
            starlight_bg_mode: p.starlight_bg_mode,
            starlight_bg_color: RgbColorDto(p.starlight_bg_color),
            starlight_star_mode: p.starlight_star_mode,
            starlight_star_color: RgbColorDto(p.starlight_star_color),
            starlight_count: p.starlight_count,
            starlight_fade_ms: p.starlight_fade_ms,
            ripple_color_mode: p.ripple_color_mode,
            ripple_color: RgbColorDto(p.ripple_color),
            ripple_bg_color: RgbColorDto(p.ripple_bg_color),
            ripple_fade_ms: p.ripple_fade_ms,
            ripple_speed: p.ripple_speed,
            breathing_color_mode: p.breathing_color_mode,
            breathing_color_a: RgbColorDto(p.breathing_color_a),
            breathing_color_b: RgbColorDto(p.breathing_color_b),
            breathing_speed: p.breathing_speed,
            breathing_bar_sync: p.breathing_bar_sync,
            aurora_palette: p.aurora_palette,
            aurora_color_a: RgbColorDto(p.aurora_color_a),
            aurora_color_b: RgbColorDto(p.aurora_color_b),
            aurora_color_c: RgbColorDto(p.aurora_color_c),
            aurora_speed: p.aurora_speed,
            aurora_scale: p.aurora_scale,
            heatmap_palette: p.heatmap_palette,
            heatmap_cold_color: RgbColorDto(p.heatmap_cold_color),
            heatmap_hot_color: RgbColorDto(p.heatmap_hot_color),
            heatmap_decay_secs: p.heatmap_decay_secs,
            heatmap_spread: p.heatmap_spread,
            scanner_mode: p.scanner_mode,
            scanner_color: RgbColorDto(p.scanner_color),
            scanner_bg_color: RgbColorDto(p.scanner_bg_color),
            scanner_speed: p.scanner_speed,
            scanner_width: p.scanner_width,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectParamsPatchDto {
    pub brightness: Option<u8>,
    pub gamma_correction: Option<bool>,
    pub direction: Option<WaveDirection>,
    pub wave_width: Option<f32>,
    pub starlight_bg_mode: Option<StarlightLayerMode>,
    pub starlight_bg_color: Option<RgbColorDto>,
    pub starlight_star_mode: Option<StarlightLayerMode>,
    pub starlight_star_color: Option<RgbColorDto>,
    pub starlight_count: Option<u8>,
    pub starlight_fade_ms: Option<u16>,
    pub ripple_color_mode: Option<RippleColorMode>,
    pub ripple_color: Option<RgbColorDto>,
    pub ripple_bg_color: Option<RgbColorDto>,
    pub ripple_fade_ms: Option<u16>,
    pub ripple_speed: Option<f32>,
    pub breathing_color_mode: Option<BreathingColorMode>,
    pub breathing_color_a: Option<RgbColorDto>,
    pub breathing_color_b: Option<RgbColorDto>,
    pub breathing_speed: Option<f32>,
    pub breathing_bar_sync: Option<BreathingBarSync>,
    pub aurora_palette: Option<AuroraPalette>,
    pub aurora_color_a: Option<RgbColorDto>,
    pub aurora_color_b: Option<RgbColorDto>,
    pub aurora_color_c: Option<RgbColorDto>,
    pub aurora_speed: Option<f32>,
    pub aurora_scale: Option<f32>,
    pub heatmap_palette: Option<HeatmapPalette>,
    pub heatmap_cold_color: Option<RgbColorDto>,
    pub heatmap_hot_color: Option<RgbColorDto>,
    pub heatmap_decay_secs: Option<f32>,
    pub heatmap_spread: Option<f32>,
    pub scanner_mode: Option<ScannerMode>,
    pub scanner_color: Option<RgbColorDto>,
    pub scanner_bg_color: Option<RgbColorDto>,
    pub scanner_speed: Option<f32>,
    pub scanner_width: Option<f32>,
}

impl EffectParamsPatchDto {
    fn apply_to(&self, params: &mut EffectParams) -> bool {
        let mut discrete_change = false;
        if let Some(b) = self.brightness {
            params.brightness = b;
        }
        if let Some(g) = self.gamma_correction {
            params.gamma_correction = g;
            discrete_change = true;
        }
        if let Some(d) = self.direction {
            params.direction = d;
            discrete_change = true;
        }
        if let Some(w) = self.wave_width {
            params.wave_width = w;
        }
        if let Some(m) = self.starlight_bg_mode {
            params.starlight_bg_mode = m;
            discrete_change = true;
        }
        if let Some(c) = self.starlight_bg_color {
            params.starlight_bg_color = c.0;
        }
        if let Some(m) = self.starlight_star_mode {
            params.starlight_star_mode = m;
            discrete_change = true;
        }
        if let Some(c) = self.starlight_star_color {
            params.starlight_star_color = c.0;
        }
        if let Some(n) = self.starlight_count {
            params.starlight_count = n;
        }
        if let Some(ms) = self.starlight_fade_ms {
            params.starlight_fade_ms = ms;
        }
        if let Some(m) = self.ripple_color_mode {
            params.ripple_color_mode = m;
            discrete_change = true;
        }
        if let Some(c) = self.ripple_color {
            params.ripple_color = c.0;
        }
        if let Some(c) = self.ripple_bg_color {
            params.ripple_bg_color = c.0;
        }
        if let Some(ms) = self.ripple_fade_ms {
            params.ripple_fade_ms = ms;
        }
        if let Some(sp) = self.ripple_speed {
            params.ripple_speed = sp;
        }
        if let Some(m) = self.breathing_color_mode {
            params.breathing_color_mode = m;
            discrete_change = true;
        }
        if let Some(c) = self.breathing_color_a {
            params.breathing_color_a = c.0;
        }
        if let Some(c) = self.breathing_color_b {
            params.breathing_color_b = c.0;
        }
        if let Some(sp) = self.breathing_speed {
            params.breathing_speed = sp;
        }
        if let Some(s) = self.breathing_bar_sync {
            params.breathing_bar_sync = s;
            discrete_change = true;
        }
        if let Some(p) = self.aurora_palette {
            params.aurora_palette = p;
            discrete_change = true;
        }
        if let Some(c) = self.aurora_color_a {
            params.aurora_color_a = c.0;
        }
        if let Some(c) = self.aurora_color_b {
            params.aurora_color_b = c.0;
        }
        if let Some(c) = self.aurora_color_c {
            params.aurora_color_c = c.0;
        }
        if let Some(sp) = self.aurora_speed {
            params.aurora_speed = sp;
        }
        if let Some(sc) = self.aurora_scale {
            params.aurora_scale = sc;
        }
        if let Some(p) = self.heatmap_palette {
            params.heatmap_palette = p;
            discrete_change = true;
        }
        if let Some(c) = self.heatmap_cold_color {
            params.heatmap_cold_color = c.0;
        }
        if let Some(c) = self.heatmap_hot_color {
            params.heatmap_hot_color = c.0;
        }
        if let Some(d) = self.heatmap_decay_secs {
            params.heatmap_decay_secs = d;
        }
        if let Some(sp) = self.heatmap_spread {
            params.heatmap_spread = sp;
        }
        if let Some(m) = self.scanner_mode {
            params.scanner_mode = m;
            discrete_change = true;
        }
        if let Some(c) = self.scanner_color {
            params.scanner_color = c.0;
        }
        if let Some(c) = self.scanner_bg_color {
            params.scanner_bg_color = c.0;
        }
        if let Some(sp) = self.scanner_speed {
            params.scanner_speed = sp;
        }
        if let Some(w) = self.scanner_width {
            params.scanner_width = w;
        }
        discrete_change
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeCountsDto {
    pub key_static: usize,
    pub key_rainbow: usize,
    pub bar_static: usize,
    pub bar_rainbow: usize,
    pub key_by_mode: BTreeMap<&'static str, usize>,
    pub bar_by_mode: BTreeMap<&'static str, usize>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionDto {
    pub connected: bool,
    pub status_message: String,
    pub last_error: Option<String>,
    pub conflict_warning: Option<String>,
    pub frames_sent: u64,
    pub is_afk: bool,
    pub idle_secs: u64,
    pub backend_mode: &'static str,
    pub backend_preference: BackendPreference,
    pub lightbar_supported: bool,
    pub lamparray_unavailable: bool,
    pub actual_fps: f32,
    pub target_fps: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FramePayload<'a> {
    pub seq: u64,
    pub fps: f32,
    pub frames_sent: u64,
    pub is_afk: bool,
    pub keys: &'a [u32],
    pub bar: &'a [u32],
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFeedbackDto {
    pub last_saved_path: Option<String>,
    pub last_saved_time: Option<String>,
    pub last_message: Option<String>,
    pub last_is_error: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticeDto {
    pub id: u64,
    pub text: String,
    pub is_error: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutostartDto {
    pub enabled: bool,
    pub error: Option<String>,
    pub registry_key: String,
    pub value_name: String,
    pub argument: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataDto {
    pub version: &'static str,
    pub developer: &'static str,
    pub github_url: &'static str,
    pub hardware: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatePayload {
    pub key_modes: Vec<LedModeDto>,
    pub key_colors: Vec<[u8; 3]>,
    pub bar_modes: Vec<LedModeDto>,
    pub bar_colors: Vec<[u8; 3]>,
    pub counts: ModeCountsDto,
    pub language: String,
    pub rainbow_speed: f32,
    pub effect_params: EffectParamsDto,
    pub afk_enabled: bool,
    pub afk_timeout_secs: u16,
    pub connection: ConnectionDto,
    pub config_path: String,
    pub config_feedback: ConfigFeedbackDto,
    pub file_op_busy: bool,
    pub notice: Option<NoticeDto>,
    pub autostart: AutostartDto,
    pub metadata: MetadataDto,
}

// ---------------------------------------------------------------------------
// JS -> Rust Commands
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LedTargetDto {
    Key { index: usize },
    LightBar { index: usize },
}

impl From<LedTargetDto> for LedIndex {
    fn from(target: LedTargetDto) -> Self {
        match target {
            LedTargetDto::Key { index } => Self::Key(index),
            LedTargetDto::LightBar { index } => Self::LightBar(index),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActiveTab {
    Dashboard,
    Lights,
    Settings,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum IpcCommand {
    Ready,
    SetActiveTab {
        tab: ActiveTab,
    },
    SetBackendPreference {
        preference: BackendPreference,
    },
    SetLanguage {
        language: String,
    },
    SetModes {
        targets: Vec<LedTargetDto>,
        mode: LedModeDto,
    },
    SetAllRainbow,
    SetAllMode {
        mode: LedModeDto,
    },
    SetEffectParams {
        params: EffectParamsPatchDto,
    },
    TriggerRippleKey {
        index: usize,
    },
    SetRainbowSpeed {
        speed: f32,
    },
    SetAfkEnabled {
        enabled: bool,
    },
    SetAfkTimeoutSecs {
        secs: u16,
    },
    RequestReconnect,
    SaveJsonDefault,
    SaveJsonAs,
    LoadJsonDefault,
    LoadJsonDialog,
    SetAutostart {
        enabled: bool,
    },
    MinimizeToTray,
    ExitApp,
    OpenExternalUrl {
        url: String,
    },
    LogUiEvent {
        message: String,
    },
}

// ---------------------------------------------------------------------------
// Controller
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpcSideEffect {
    None,
    PushLayout,
    MinimizeToTray,
    ExitApp,
    SwitchBackend(BackendPreference),
}

pub struct IpcController {
    state: Arc<Mutex<KeyboardState>>,
    telemetry: Arc<RenderTelemetry>,
    config_path: PathBuf,
    auto_save_path: PathBuf,
    dirty_since: Option<Instant>,
    last_saved_revision: u64,
    wake_fn: Arc<dyn Fn() + Send + Sync>,
    pending_file_dialog: Option<Receiver<FileDialogOutcome>>,
    config_feedback: ConfigFeedbackDto,
    notice: Option<NoticeDto>,
    next_notice_id: u64,
    autostart_enabled: bool,
    autostart_error: Option<String>,
    active_tab: ActiveTab,
    prev_ui_keys: [u32; KEY_COUNT],
    prev_ui_bar: [u32; LIGHT_BAR_COUNT],
    frame_seq: u64,
}

impl IpcController {
    pub fn new(
        state: Arc<Mutex<KeyboardState>>,
        telemetry: Arc<RenderTelemetry>,
        config_path: PathBuf,
        startup_notice: Option<String>,
        wake_fn: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self::create(
            state,
            telemetry,
            config_path,
            KeyboardState::default_config_path(),
            startup_notice,
            wake_fn,
        )
    }

    #[cfg(test)]
    pub fn new_with_auto_save_path(
        state: Arc<Mutex<KeyboardState>>,
        config_path: PathBuf,
        auto_save_path: PathBuf,
        startup_notice: Option<String>,
        wake_fn: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self::create(
            state,
            Arc::new(RenderTelemetry::new(60)),
            config_path,
            auto_save_path,
            startup_notice,
            wake_fn,
        )
    }

    fn create(
        state: Arc<Mutex<KeyboardState>>,
        telemetry: Arc<RenderTelemetry>,
        config_path: PathBuf,
        auto_save_path: PathBuf,
        startup_notice: Option<String>,
        wake_fn: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let initial_revision = match state.lock() {
            Ok(g) => g.config_revision(),
            Err(poisoned) => poisoned.into_inner().config_revision(),
        };
        let (autostart_enabled, autostart_error) = match autostart::is_autostart_enabled() {
            Ok(enabled) => (enabled, None),
            Err(err) => {
                logger::warn(
                    LOG_TAG,
                    &format!("Impossibile leggere lo stato di avvio automatico: {err}"),
                );
                (false, Some(err))
            }
        };

        let mut controller = Self {
            state,
            telemetry,
            config_path,
            auto_save_path,
            dirty_since: None,
            last_saved_revision: initial_revision,
            wake_fn,
            pending_file_dialog: None,
            config_feedback: ConfigFeedbackDto::default(),
            notice: None,
            next_notice_id: 1,
            autostart_enabled,
            autostart_error,
            active_tab: ActiveTab::Dashboard,
            prev_ui_keys: [u32::MAX; KEY_COUNT],
            prev_ui_bar: [u32::MAX; LIGHT_BAR_COUNT],
            frame_seq: 0,
        };

        if let Some(msg) = startup_notice {
            controller.set_notice(msg, false);
        }

        controller
    }

    pub fn needs_live_frames(&self) -> bool {
        !matches!(self.active_tab, ActiveTab::Settings)
    }

    pub fn build_frame_json_if_changed(&mut self, force: bool) -> Option<String> {
        if !force && !self.needs_live_frames() {
            return None;
        }
        let (changed, is_afk) = {
            let guard = self.state.lock().unwrap_or_else(|p| p.into_inner());
            let changed = guard.fill_packed_ui_frame(&mut self.prev_ui_keys, &mut self.prev_ui_bar);
            (changed, guard.connection().is_afk)
        };
        if !force && !changed {
            return None;
        }
        self.frame_seq = self.frame_seq.saturating_add(1);
        let payload = FramePayload {
            seq: self.frame_seq,
            fps: self.telemetry.actual_fps(),
            frames_sent: self.telemetry.frames_sent(),
            is_afk,
            keys: &self.prev_ui_keys,
            bar: &self.prev_ui_bar,
        };
        serde_json::to_string(&payload).ok()
    }

    pub fn build_layout_json() -> String {
        let keys = KEYS
            .iter()
            .map(|k| KeyLayoutDto {
                index: k.index,
                id: k.id,
                name: k.name,
                short_label: k.short_label,
                ui_rect: [k.ui_rect.0, k.ui_rect.1, k.ui_rect.2, k.ui_rect.3],
            })
            .collect();

        let light_bar = LIGHT_BAR_ZONES
            .iter()
            .map(|z| LightBarLayoutDto {
                zone_index: z.zone_index,
                id: z.id,
                name: z.name,
                canvas_x: z.canvas_x,
            })
            .collect();

        let payload = LayoutPayload {
            grid_width: layout::UI_GRID_WIDTH,
            grid_height: layout::UI_GRID_HEIGHT,
            light_bar_position: "top",
            keys,
            light_bar,
        };

        serde_json::to_string(&payload).unwrap_or_else(|err| {
            logger::error(
                LOG_TAG,
                &format!("Errore serializzazione LayoutPayload: {err}"),
            );
            "{}".to_string()
        })
    }

    pub fn build_state_json(&self) -> String {
        let (
            key_modes,
            key_colors,
            bar_modes,
            bar_colors,
            counts,
            language,
            rainbow_speed,
            effect_params,
            afk_enabled,
            afk_timeout_secs,
            connection,
        ) = {
            let guard = self.lock_state("build_state_json");
            let fallback_mode = LedMode::Static(0, 0, 0);

            let key_modes: Vec<LedModeDto> = (0..KEY_COUNT)
                .map(|i| {
                    LedModeDto::from(guard.get_mode(LedIndex::Key(i)).unwrap_or(fallback_mode))
                })
                .collect();
            let bar_modes: Vec<LedModeDto> = (0..LIGHT_BAR_COUNT)
                .map(|i| {
                    LedModeDto::from(
                        guard
                            .get_mode(LedIndex::LightBar(i))
                            .unwrap_or(fallback_mode),
                    )
                })
                .collect();

            let (key_updates, bar_updates) = {
                let mut ku = Vec::with_capacity(KEY_COUNT);
                let mut bu = Vec::with_capacity(LIGHT_BAR_COUNT);
                for idx in 0..KEY_COUNT {
                    let c = guard.resolve_color(LedIndex::Key(idx));
                    ku.push([c.r, c.g, c.b]);
                }
                for idx in 0..LIGHT_BAR_COUNT {
                    let c = guard.resolve_color(LedIndex::LightBar(idx));
                    bu.push([c.r, c.g, c.b]);
                }
                (ku, bu)
            };
            let key_colors = key_updates;
            let bar_colors = bar_updates;

            let raw_counts = guard.mode_counts();
            let (key_by_mode, bar_by_mode) = guard.mode_counts_by_key();
            let counts = ModeCountsDto {
                key_static: raw_counts.key_static,
                key_rainbow: raw_counts.key_rainbow,
                bar_static: raw_counts.bar_static,
                bar_rainbow: raw_counts.bar_rainbow,
                key_by_mode,
                bar_by_mode,
            };

            let conn = guard.connection();
            let connection = ConnectionDto {
                connected: conn.connected,
                status_message: conn.status_message.clone(),
                last_error: conn.last_error.clone(),
                conflict_warning: conn.conflict_warning.clone(),
                frames_sent: self.telemetry.frames_sent(),
                is_afk: conn.is_afk,
                idle_secs: conn.idle_secs,
                backend_mode: conn.backend_kind.as_str(),
                backend_preference: guard.backend_preference(),
                lightbar_supported: conn.backend_kind.lightbar_supported(),
                lamparray_unavailable: conn.lamparray_unavailable,
                actual_fps: self.telemetry.actual_fps(),
                target_fps: self.telemetry.target_fps(),
            };

            (
                key_modes,
                key_colors,
                bar_modes,
                bar_colors,
                counts,
                guard.language().to_string(),
                guard.rainbow_speed(),
                EffectParamsDto::from(guard.effect_params()),
                guard.afk_enabled(),
                guard.afk_timeout_secs(),
                connection,
            )
        };

        let payload = AppStatePayload {
            key_modes,
            key_colors,
            bar_modes,
            bar_colors,
            counts,
            language,
            rainbow_speed,
            effect_params,
            afk_enabled,
            afk_timeout_secs,
            connection,
            config_path: self.config_path.display().to_string(),
            config_feedback: self.config_feedback.clone(),
            file_op_busy: self.is_file_op_busy(),
            notice: self.notice.clone(),
            autostart: AutostartDto {
                enabled: self.autostart_enabled,
                error: self.autostart_error.clone(),
                registry_key: format!(r"HKCU\{}", autostart::RUN_KEY_PATH),
                value_name: autostart::RUN_VALUE_NAME.to_string(),
                argument: autostart::AUTOSTART_ARG.to_string(),
            },
            metadata: MetadataDto {
                version: autostart::APP_VERSION,
                developer: autostart::APP_DEVELOPER,
                github_url: autostart::GITHUB_REPO_URL,
                hardware: HARDWARE_LABEL,
            },
        };

        serde_json::to_string(&payload).unwrap_or_else(|err| {
            logger::error(
                LOG_TAG,
                &format!("Errore serializzazione AppStatePayload: {err}"),
            );
            "{}".to_string()
        })
    }

    pub fn handle_raw_message(&mut self, raw: &str) -> IpcSideEffect {
        let cmd: IpcCommand = match serde_json::from_str(raw) {
            Ok(cmd) => cmd,
            Err(err) => {
                logger::warn(
                    LOG_TAG,
                    &format!("Comando IPC JSON non valido: {err} | raw={raw}"),
                );
                return IpcSideEffect::None;
            }
        };

        match cmd {
            IpcCommand::Ready => {
                self.refresh_autostart_status();
                logger::info(LOG_TAG, "Frontend pronto (ready): invio layout e stato.");
                IpcSideEffect::PushLayout
            }
            IpcCommand::SetActiveTab { tab } => {
                self.active_tab = tab;
                self.prev_ui_keys = [u32::MAX; KEY_COUNT];
                self.prev_ui_bar = [u32::MAX; LIGHT_BAR_COUNT];
                IpcSideEffect::None
            }
            IpcCommand::SetBackendPreference { preference } => {
                logger::info(
                    LOG_TAG,
                    &format!("Richiesta cambio backend RGB: {preference:?}"),
                );
                {
                    let mut guard = self.lock_state("set_backend_preference");
                    guard.set_backend_preference(preference);
                }
                self.save_auto_config_now();
                IpcSideEffect::SwitchBackend(preference)
            }
            IpcCommand::SetLanguage { language } => {
                let normalized = {
                    let mut guard = self.lock_state("set_language");
                    guard.set_language(&language);
                    guard.language().to_string()
                };
                tray::set_tray_language(&normalized);
                self.save_auto_config_now();
                IpcSideEffect::None
            }
            IpcCommand::SetModes { targets, mode } => {
                let led_mode: LedMode = mode.into();
                let indices: Vec<LedIndex> = targets.into_iter().map(LedIndex::from).collect();
                if !indices.is_empty() {
                    let mut guard = self.lock_state("set_modes");
                    guard.set_mode_for_many(&indices, led_mode);
                }
                self.mark_dirty();
                IpcSideEffect::None
            }
            IpcCommand::SetAllRainbow => {
                logger::info(LOG_TAG, "Impostazione modalita Rainbow su tutti i LED.");
                {
                    let mut guard = self.lock_state("set_all_rainbow");
                    guard.set_all_rainbow();
                }
                self.save_auto_config_now();
                IpcSideEffect::None
            }
            IpcCommand::SetAllMode { mode } => {
                let led_mode: LedMode = mode.into();
                logger::info(
                    LOG_TAG,
                    &format!("Applying mode {led_mode:?} to all LEDs."),
                );
                {
                    let mut guard = self.lock_state("set_all_mode");
                    guard.set_all_mode(led_mode);
                }
                self.save_auto_config_now();
                IpcSideEffect::None
            }
            IpcCommand::SetEffectParams { params } => {
                let discrete = {
                    let mut guard = self.lock_state("set_effect_params");
                    let mut next = guard.effect_params();
                    let discrete = params.apply_to(&mut next);
                    guard.set_effect_params(next);
                    discrete
                };
                if discrete {
                    self.save_auto_config_now();
                } else {
                    self.mark_dirty();
                }
                IpcSideEffect::None
            }
            IpcCommand::TriggerRippleKey { index } => {
                let mut guard = self.lock_state("trigger_ripple_key");
                guard.trigger_ripple_key(index);
                IpcSideEffect::None
            }
            IpcCommand::SetRainbowSpeed { speed } => {
                {
                    let mut guard = self.lock_state("set_rainbow_speed");
                    guard.set_rainbow_speed(speed);
                }
                self.mark_dirty();
                IpcSideEffect::None
            }
            IpcCommand::SetAfkEnabled { enabled } => {
                {
                    let mut guard = self.lock_state("set_afk_enabled");
                    guard.set_afk_enabled(enabled);
                }
                self.save_auto_config_now();
                IpcSideEffect::None
            }
            IpcCommand::SetAfkTimeoutSecs { secs } => {
                {
                    let mut guard = self.lock_state("set_afk_timeout_secs");
                    guard.set_afk_timeout_secs(secs);
                }
                self.mark_dirty();
                IpcSideEffect::None
            }
            IpcCommand::RequestReconnect => {
                logger::info(LOG_TAG, "Richiesta riconnessione HID++ dal frontend.");
                let mut guard = self.lock_state("request_reconnect");
                guard.request_reconnect();
                IpcSideEffect::None
            }
            IpcCommand::SaveJsonDefault => {
                self.save_json_default();
                IpcSideEffect::None
            }
            IpcCommand::SaveJsonAs => {
                self.spawn_save_as_dialog();
                IpcSideEffect::None
            }
            IpcCommand::LoadJsonDefault => {
                self.load_json_default();
                IpcSideEffect::None
            }
            IpcCommand::LoadJsonDialog => {
                self.spawn_load_dialog();
                IpcSideEffect::None
            }
            IpcCommand::SetAutostart { enabled } => {
                self.set_autostart(enabled);
                IpcSideEffect::None
            }
            IpcCommand::MinimizeToTray => {
                logger::info(LOG_TAG, "Richiesta minimizzazione in tray dal frontend.");
                IpcSideEffect::MinimizeToTray
            }
            IpcCommand::ExitApp => {
                logger::info(LOG_TAG, "Richiesta uscita applicazione dal frontend.");
                IpcSideEffect::ExitApp
            }
            IpcCommand::OpenExternalUrl { url } => {
                logger::info(LOG_TAG, &format!("Apertura URL esterno: {url}"));
                if let Err(err) = win_platform::open_external_url(&url) {
                    logger::error(LOG_TAG, &format!("Errore apertura URL esterno: {err}"));
                    self.set_notice(err, true);
                }
                IpcSideEffect::None
            }
            IpcCommand::LogUiEvent { message } => {
                logger::info(LOG_TAG, &format!("[UI] {message}"));
                IpcSideEffect::None
            }
        }
    }

    pub fn poll_file_dialog(&mut self) -> bool {
        let rx = match self.pending_file_dialog.as_ref() {
            Some(rx) => rx,
            None => return false,
        };

        match rx.try_recv() {
            Ok(outcome) => {
                self.pending_file_dialog = None;
                self.apply_file_dialog_outcome(outcome);
                true
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.pending_file_dialog = None;
                let msg = "Operazione file interrotta inaspettatamente.".to_string();
                logger::error(LOG_TAG, &msg);
                self.record_config_error(msg);
                true
            }
        }
    }

    pub fn is_file_op_busy(&self) -> bool {
        self.pending_file_dialog.is_some()
    }

    pub fn poll_auto_save(&mut self) {
        if let Some(dirty_since) = self.dirty_since {
            if dirty_since.elapsed() >= AUTO_SAVE_DEBOUNCE {
                self.save_auto_config_now();
            }
        }
    }

    pub fn flush_auto_save(&mut self) {
        let current_rev = self.lock_state("flush_auto_save").config_revision();
        if current_rev != self.last_saved_revision
            || self.dirty_since.is_some()
            || !self.auto_save_path.exists()
        {
            self.save_auto_config_now();
        }
    }

    fn mark_dirty(&mut self) {
        self.dirty_since.get_or_insert_with(Instant::now);
    }

    fn save_auto_config_now(&mut self) {
        let path = self.auto_save_path.clone();
        let (rev, json_res) = {
            let guard = self.lock_state("auto_save");
            let rev = guard.config_revision();
            let json_res = guard.to_json_pretty();
            (rev, json_res)
        };
        let write_res = json_res.and_then(|json| win_platform::write_file_atomic(&path, json.as_bytes()));
        match write_res {
            Ok(()) => {
                self.last_saved_revision = rev;
                self.dirty_since = None;
            }
            Err(err) => {
                self.dirty_since = None;
                logger::warn(
                    LOG_TAG,
                    &format!("Auto-save to '{}' failed: {err}", path.display()),
                );
            }
        }
    }

    // -----------------------------------------------------------------------
    // Internal helpers
    // -----------------------------------------------------------------------

    fn lock_state(&self, op: &str) -> MutexGuard<'_, KeyboardState> {
        let started = Instant::now();
        let guard = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => {
                logger::warn(
                    LOG_TAG,
                    &format!("Mutex KeyboardState avvelenato durante '{op}'; recupero stato."),
                );
                poisoned.into_inner()
            }
        };
        let elapsed = started.elapsed();
        if elapsed > SLOW_LOCK_THRESHOLD {
            logger::warn(
                LOG_TAG,
                &format!(
                    "Lock lento su KeyboardState durante '{op}': {:.2} ms",
                    elapsed.as_secs_f64() * 1000.0
                ),
            );
        }
        guard
    }

    fn set_notice(&mut self, text: String, is_error: bool) {
        let id = self.next_notice_id;
        self.next_notice_id = self.next_notice_id.saturating_add(1);
        self.notice = Some(NoticeDto { id, text, is_error });
    }

    fn record_config_saved(&mut self, path: &std::path::Path) {
        let path_str = path.display().to_string();
        let now = win_platform::local_time_hms();
        self.config_feedback = ConfigFeedbackDto {
            last_saved_path: Some(path_str.clone()),
            last_saved_time: Some(now),
            last_message: Some("Salvato!".to_string()),
            last_is_error: false,
        };
        self.set_notice(format!("Configurazione salvata in '{path_str}'."), false);
    }

    fn record_config_loaded(&mut self, path: &std::path::Path) {
        let path_str = path.display().to_string();
        let now = win_platform::local_time_hms();
        self.config_feedback = ConfigFeedbackDto {
            last_saved_path: Some(path_str.clone()),
            last_saved_time: Some(now),
            last_message: Some("Caricato!".to_string()),
            last_is_error: false,
        };
        self.set_notice(format!("Configurazione caricata da '{path_str}'."), false);
    }

    fn record_config_error(&mut self, msg: String) {
        self.config_feedback.last_message = Some(msg.clone());
        self.config_feedback.last_is_error = true;
        self.set_notice(msg, true);
    }

    fn save_json_default(&mut self) {
        let json = {
            let guard = self.lock_state("save_json_default");
            guard.to_json_pretty()
        };

        let json_content = match json {
            Ok(content) => content,
            Err(err) => {
                logger::error(LOG_TAG, &err);
                self.record_config_error(err);
                return;
            }
        };

        let path = self.config_path.clone();
        match win_platform::write_file_atomic(&path, json_content.as_bytes()) {
            Ok(()) => {
                logger::info(
                    LOG_TAG,
                    &format!("Configurazione salvata in '{}'.", path.display()),
                );
                self.record_config_saved(&path);
            }
            Err(err) => {
                let msg = format!("Errore scrittura file '{}': {err}", path.display());
                logger::error(LOG_TAG, &msg);
                self.record_config_error(msg);
            }
        }
    }

    fn load_json_default(&mut self) {
        let path = self.config_path.clone();
        let raw = match fs::read_to_string(&path) {
            Ok(content) => content,
            Err(err) => {
                let msg = format!("Errore lettura file '{}': {err}", path.display());
                logger::error(LOG_TAG, &msg);
                self.record_config_error(msg);
                return;
            }
        };

        let path_label = path.display().to_string();
        let load_res = {
            let mut guard = self.lock_state("load_json_default");
            guard.load_from_json_str(&raw, &path_label)
        };

        match load_res {
            Ok(()) => {
                logger::info(
                    LOG_TAG,
                    &format!("Configurazione caricata da '{path_label}'."),
                );
                self.record_config_loaded(&path);
                self.save_auto_config_now();
            }
            Err(err) => {
                logger::error(LOG_TAG, &err);
                self.record_config_error(err);
            }
        }
    }

    fn spawn_save_as_dialog(&mut self) {
        if self.pending_file_dialog.is_some() {
            logger::warn(
                LOG_TAG,
                "Dialogo file gia attivo: ignoro richiesta SaveJsonAs.",
            );
            return;
        }

        let json = {
            let guard = self.lock_state("save_json_as");
            guard.to_json_pretty()
        };

        let json_content = match json {
            Ok(content) => content,
            Err(err) => {
                logger::error(LOG_TAG, &err);
                self.record_config_error(err);
                return;
            }
        };

        logger::info(LOG_TAG, "Apertura dialogo Salva JSON con nome...");
        let wake = Arc::clone(&self.wake_fn);
        let rx = file_dialog::spawn_save_as_dialog_with_wake(
            self.config_path.clone(),
            json_content,
            Some(Box::new(move || wake())),
        );
        self.pending_file_dialog = Some(rx);
    }

    fn spawn_load_dialog(&mut self) {
        if self.pending_file_dialog.is_some() {
            logger::warn(
                LOG_TAG,
                "Dialogo file gia attivo: ignoro richiesta LoadJsonDialog.",
            );
            return;
        }

        logger::info(LOG_TAG, "Apertura dialogo Carica JSON...");
        let wake = Arc::clone(&self.wake_fn);
        let rx = file_dialog::spawn_open_dialog_with_wake(
            self.config_path.clone(),
            Some(Box::new(move || wake())),
        );
        self.pending_file_dialog = Some(rx);
    }

    fn apply_file_dialog_outcome(&mut self, outcome: FileDialogOutcome) {
        match outcome {
            FileDialogOutcome::Saved(path) => {
                self.config_path = path.clone();
                logger::info(
                    LOG_TAG,
                    &format!("Dialogo salvataggio completato: '{}'.", path.display()),
                );
                self.record_config_saved(&path);
            }
            FileDialogOutcome::Loaded { path, content } => {
                let path_label = path.display().to_string();
                let load_res = {
                    let mut guard = self.lock_state("load_json_dialog");
                    guard.load_from_json_str(&content, &path_label)
                };
                match load_res {
                    Ok(()) => {
                        self.config_path = path.clone();
                        logger::info(
                            LOG_TAG,
                            &format!("Dialogo caricamento completato: '{path_label}'."),
                        );
                        self.record_config_loaded(&path);
                        self.save_auto_config_now();
                    }
                    Err(err) => {
                        logger::error(LOG_TAG, &err);
                        self.record_config_error(err);
                    }
                }
            }
            FileDialogOutcome::Cancelled => {
                logger::info(LOG_TAG, "Dialogo file annullato dall'utente.");
            }
            FileDialogOutcome::Error(err) => {
                logger::error(LOG_TAG, &err);
                self.record_config_error(err);
            }
        }
    }

    fn refresh_autostart_status(&mut self) {
        match autostart::is_autostart_enabled() {
            Ok(enabled) => {
                self.autostart_enabled = enabled;
                self.autostart_error = None;
            }
            Err(err) => {
                logger::warn(
                    LOG_TAG,
                    &format!("Impossibile leggere lo stato di avvio automatico: {err}"),
                );
                self.autostart_error = Some(err);
            }
        }
    }

    fn set_autostart(&mut self, enabled: bool) {
        logger::info(
            LOG_TAG,
            &format!("Richiesta modifica avvio automatico: enabled={enabled}"),
        );
        match autostart::set_autostart_enabled(enabled) {
            Ok(()) => {
                self.refresh_autostart_status();
                let msg = if self.autostart_enabled {
                    "Avvio automatico Windows abilitato.".to_string()
                } else {
                    "Avvio automatico Windows disabilitato.".to_string()
                };
                self.set_notice(msg, false);
            }
            Err(err) => {
                logger::error(
                    LOG_TAG,
                    &format!("Errore modifica avvio automatico: {err}"),
                );
                self.autostart_error = Some(err.clone());
                if let Ok(actual) = autostart::is_autostart_enabled() {
                    self.autostart_enabled = actual;
                }
                self.set_notice(err, true);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn make_controller() -> (IpcController, Arc<Mutex<KeyboardState>>) {
        let state = Arc::new(Mutex::new(KeyboardState::new()));
        let config_path = std::env::temp_dir().join("g316x_ipc_test_config.json");
        let auto_save_path = std::env::temp_dir().join("g316x_ipc_test_autosave.json");
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        let controller = IpcController::new_with_auto_save_path(
            Arc::clone(&state),
            config_path,
            auto_save_path,
            None,
            wake,
        );
        (controller, state)
    }

    #[test]
    fn test_layout_payload_counts_and_ids() {
        let raw = IpcController::build_layout_json();
        let parsed: Value = serde_json::from_str(&raw).expect("valid layout JSON");

        assert_eq!(parsed["gridWidth"].as_f64(), Some(layout::UI_GRID_WIDTH as f64));
        assert_eq!(parsed["gridHeight"].as_f64(), Some(layout::UI_GRID_HEIGHT as f64));

        let keys = parsed["keys"].as_array().expect("keys array");
        assert_eq!(keys.len(), KEY_COUNT);
        for (i, expected) in KEYS.iter().enumerate() {
            assert_eq!(keys[i]["index"].as_u64(), Some(expected.index as u64));
            assert_eq!(keys[i]["id"].as_u64(), Some(expected.id as u64));
            assert_eq!(keys[i]["name"].as_str(), Some(expected.name));
            assert_eq!(keys[i]["shortLabel"].as_str(), Some(expected.short_label));
            let rect = keys[i]["uiRect"].as_array().expect("uiRect array");
            assert_eq!(rect.len(), 4);
        }

        let bar = parsed["lightBar"].as_array().expect("lightBar array");
        assert_eq!(bar.len(), LIGHT_BAR_COUNT);
        for (i, expected) in LIGHT_BAR_ZONES.iter().enumerate() {
            assert_eq!(bar[i]["zoneIndex"].as_u64(), Some(expected.zone_index as u64));
            assert_eq!(bar[i]["id"].as_u64(), Some(expected.id as u64));
            assert_eq!(bar[i]["name"].as_str(), Some(expected.name));
            assert_eq!(bar[i]["canvasX"].as_u64(), Some(expected.canvas_x as u64));
        }
    }

    #[test]
    fn test_ipc_set_modes_and_all_rainbow() {
        let (mut controller, state) = make_controller();

        let msg = r#"{
            "type": "setModes",
            "targets": [
                { "kind": "key", "index": 0 },
                { "kind": "lightBar", "index": 5 }
            ],
            "mode": { "type": "static", "r": 12, "g": 34, "b": 56 }
        }"#;
        assert_eq!(controller.handle_raw_message(msg), IpcSideEffect::None);
        {
            let guard = state.lock().expect("lock");
            assert_eq!(guard.get_mode(LedIndex::Key(0)), Some(LedMode::Static(12, 34, 56)));
            assert_eq!(guard.get_mode(LedIndex::LightBar(5)), Some(LedMode::Static(12, 34, 56)));
        }

        let rainbow_msg = r#"{ "type": "setAllRainbow" }"#;
        assert_eq!(controller.handle_raw_message(rainbow_msg), IpcSideEffect::None);
        {
            let guard = state.lock().expect("lock");
            let counts = guard.mode_counts();
            assert_eq!(counts.key_static, 0);
            assert_eq!(counts.key_rainbow, KEY_COUNT);
            assert_eq!(counts.bar_static, 0);
            assert_eq!(counts.bar_rainbow, LIGHT_BAR_COUNT);
        }
    }

    #[test]
    fn test_ipc_settings_and_side_effects() {
        let (mut controller, state) = make_controller();

        assert_eq!(
            controller.handle_raw_message(r#"{ "type": "ready" }"#),
            IpcSideEffect::PushLayout
        );
        assert_eq!(
            controller.handle_raw_message(r#"{ "type": "minimizeToTray" }"#),
            IpcSideEffect::MinimizeToTray
        );
        assert_eq!(
            controller.handle_raw_message(r#"{ "type": "exitApp" }"#),
            IpcSideEffect::ExitApp
        );
        assert_eq!(
            controller.handle_raw_message(r#"{ "type": "setRainbowSpeed", "speed": 180.0 }"#),
            IpcSideEffect::None
        );
        assert_eq!(
            controller.handle_raw_message(r#"{ "type": "setAfkEnabled", "enabled": false }"#),
            IpcSideEffect::None
        );
        assert_eq!(
            controller.handle_raw_message(r#"{ "type": "setAfkTimeoutSecs", "secs": 120 }"#),
            IpcSideEffect::None
        );
        assert_eq!(
            controller.handle_raw_message(r#"{ "type": "requestReconnect" }"#),
            IpcSideEffect::None
        );
        assert_eq!(
            controller.handle_raw_message(r#"not valid json"#),
            IpcSideEffect::None
        );

        let mut guard = state.lock().expect("lock");
        assert!((guard.rainbow_speed() - 180.0).abs() < 0.01);
        assert!(!guard.afk_enabled());
        assert_eq!(guard.afk_timeout_secs(), 120);
        assert!(guard.take_reconnect_request());
    }

    #[test]
    fn test_state_payload_json_contract() {
        let (controller, _state) = make_controller();
        let raw = controller.build_state_json();
        let parsed: Value = serde_json::from_str(&raw).expect("valid state JSON");

        for required_key in [
            "keyModes",
            "keyColors",
            "barModes",
            "barColors",
            "counts",
            "language",
            "rainbowSpeed",
            "afkEnabled",
            "afkTimeoutSecs",
            "connection",
            "configPath",
            "configFeedback",
            "fileOpBusy",
            "notice",
            "autostart",
            "metadata",
        ] {
            assert!(
                parsed.get(required_key).is_some(),
                "missing camelCase key '{required_key}'"
            );
        }

        assert_eq!(parsed["keyModes"].as_array().expect("keyModes").len(), KEY_COUNT);
        assert_eq!(parsed["keyColors"].as_array().expect("keyColors").len(), KEY_COUNT);
        assert_eq!(parsed["barModes"].as_array().expect("barModes").len(), LIGHT_BAR_COUNT);
        assert_eq!(parsed["barColors"].as_array().expect("barColors").len(), LIGHT_BAR_COUNT);

        assert_eq!(parsed["keyModes"][0]["type"].as_str(), Some("static"));
        assert!(parsed["keyModes"][0].get("r").is_some());
        assert!(parsed["keyModes"][0].get("g").is_some());
        assert!(parsed["keyModes"][0].get("b").is_some());

        for key in ["keyStatic", "keyRainbow", "barStatic", "barRainbow"] {
            assert!(parsed["counts"].get(key).is_some(), "missing counts.{key}");
        }
        for key in [
            "connected",
            "statusMessage",
            "lastError",
            "conflictWarning",
            "framesSent",
            "isAfk",
            "idleSecs",
        ] {
            assert!(
                parsed["connection"].get(key).is_some(),
                "missing connection.{key}"
            );
        }
        for key in ["lastSavedPath", "lastSavedTime", "lastMessage", "lastIsError"] {
            assert!(
                parsed["configFeedback"].get(key).is_some(),
                "missing configFeedback.{key}"
            );
        }
        for key in ["enabled", "error", "registryKey", "valueName", "argument"] {
            assert!(
                parsed["autostart"].get(key).is_some(),
                "missing autostart.{key}"
            );
        }
        assert_eq!(
            parsed["autostart"]["registryKey"].as_str(),
            Some(format!(r"HKCU\{}", autostart::RUN_KEY_PATH).as_str())
        );
        for key in ["version", "developer", "githubUrl", "hardware"] {
            assert!(
                parsed["metadata"].get(key).is_some(),
                "missing metadata.{key}"
            );
        }
        assert_eq!(parsed["metadata"]["hardware"].as_str(), Some(HARDWARE_LABEL));
    }

    #[test]
    fn test_ipc_rapid_set_modes_then_all_rainbow() {
        let (mut controller, state) = make_controller();

        let static_msg_1 = r#"{
            "type": "setModes",
            "targets": [
                { "kind": "key", "index": 0 },
                { "kind": "key", "index": 1 },
                { "kind": "lightBar", "index": 0 }
            ],
            "mode": { "type": "static", "r": 255, "g": 0, "b": 128 }
        }"#;
        let static_msg_2 = r#"{
            "type": "setModes",
            "targets": [
                { "kind": "key", "index": 2 },
                { "kind": "lightBar", "index": 3 }
            ],
            "mode": { "type": "static", "r": 0, "g": 255, "b": 64 }
        }"#;
        let rainbow_msg = r#"{ "type": "setAllRainbow" }"#;

        assert_eq!(controller.handle_raw_message(static_msg_1), IpcSideEffect::None);
        assert_eq!(controller.handle_raw_message(static_msg_2), IpcSideEffect::None);
        assert_eq!(controller.handle_raw_message(rainbow_msg), IpcSideEffect::None);

        {
            let guard = state.lock().expect("lock");
            for i in 0..KEY_COUNT {
                assert_eq!(guard.get_mode(LedIndex::Key(i)), Some(LedMode::Rainbow));
            }
            for i in 0..LIGHT_BAR_COUNT {
                assert_eq!(guard.get_mode(LedIndex::LightBar(i)), Some(LedMode::Rainbow));
            }
            let counts = guard.mode_counts();
            assert_eq!(counts.key_static, 0);
            assert_eq!(counts.key_rainbow, KEY_COUNT);
            assert_eq!(counts.bar_static, 0);
            assert_eq!(counts.bar_rainbow, LIGHT_BAR_COUNT);
        }

        let raw = controller.build_state_json();
        let parsed: Value = serde_json::from_str(&raw).expect("valid state JSON");
        assert_eq!(parsed["counts"]["keyStatic"].as_u64(), Some(0));
        assert_eq!(parsed["counts"]["keyRainbow"].as_u64(), Some(KEY_COUNT as u64));
        assert_eq!(parsed["counts"]["barStatic"].as_u64(), Some(0));
        assert_eq!(parsed["counts"]["barRainbow"].as_u64(), Some(LIGHT_BAR_COUNT as u64));
    }

    #[test]
    fn test_ipc_log_ui_event() {
        let (mut controller, state) = make_controller();

        let before = {
            let guard = state.lock().expect("lock");
            let counts = guard.mode_counts();
            (
                guard.get_mode(LedIndex::Key(0)),
                guard.get_mode(LedIndex::LightBar(0)),
                counts.key_static,
                counts.key_rainbow,
                counts.bar_static,
                counts.bar_rainbow,
            )
        };

        let msg = r#"{ "type": "logUiEvent", "message": "test evento UI" }"#;
        assert_eq!(controller.handle_raw_message(msg), IpcSideEffect::None);

        let after = {
            let guard = state.lock().expect("lock");
            let counts = guard.mode_counts();
            (
                guard.get_mode(LedIndex::Key(0)),
                guard.get_mode(LedIndex::LightBar(0)),
                counts.key_static,
                counts.key_rainbow,
                counts.bar_static,
                counts.bar_rainbow,
            )
        };

        assert_eq!(before, after);
    }

    #[test]
    fn test_apply_file_dialog_outcome_updates_config_path() {
        let (mut controller, state) = make_controller();

        let saved_path = std::env::temp_dir().join("g316x_saved_custom.json");
        controller.apply_file_dialog_outcome(FileDialogOutcome::Saved(saved_path.clone()));
        assert_eq!(controller.config_path, saved_path);

        let valid_json = {
            let guard = state.lock().expect("lock");
            guard.to_json_pretty().expect("serialize valid state JSON")
        };
        let loaded_path = std::env::temp_dir().join("g316x_loaded_custom.json");
        controller.apply_file_dialog_outcome(FileDialogOutcome::Loaded {
            path: loaded_path.clone(),
            content: valid_json,
        });
        assert_eq!(controller.config_path, loaded_path);

        let bad_path = std::env::temp_dir().join("g316x_bad_custom.json");
        controller.apply_file_dialog_outcome(FileDialogOutcome::Loaded {
            path: bad_path,
            content: "{ invalid json".to_string(),
        });
        assert_eq!(controller.config_path, loaded_path);
    }

    #[test]
    fn test_ipc_set_language_and_normalization() {
        let (mut controller, state) = make_controller();
        assert_eq!(
            controller.handle_raw_message(r#"{ "type": "setLanguage", "language": "de" }"#),
            IpcSideEffect::None
        );
        {
            let guard = state.lock().expect("lock");
            assert_eq!(guard.language(), "de");
        }
        let parsed: Value =
            serde_json::from_str(&controller.build_state_json()).expect("valid state JSON");
        assert_eq!(parsed["language"].as_str(), Some("de"));

        assert_eq!(
            controller.handle_raw_message(r#"{ "type": "setLanguage", "language": "xx" }"#),
            IpcSideEffect::None
        );
        {
            let guard = state.lock().expect("lock");
            assert_eq!(guard.language(), "en");
        }
    }

    #[test]
    fn test_ipc_reactive_ripple_and_starlight_reapply_notifies() {
        let (mut controller, state) = make_controller();
        let signal = state.lock().expect("lock").render_signal();

        for mode_json in [
            r#"{ "type": "reactiveRipple" }"#,
            r#"{ "type": "starlight" }"#,
        ] {
            let set_all = format!(r#"{{ "type": "setAllMode", "mode": {mode_json} }}"#);
            let set_many = format!(
                r#"{{ "type": "setModes", "targets": [{{ "kind": "key", "index": 0 }}], "mode": {mode_json} }}"#
            );

            assert_eq!(controller.handle_raw_message(&set_all), IpcSideEffect::None);
            let (rev1, seq1) = (
                state.lock().expect("lock").config_revision(),
                signal.current_seq(),
            );

            // Re-apply via setAllMode
            assert_eq!(controller.handle_raw_message(&set_all), IpcSideEffect::None);
            let (rev2, seq2) = (
                state.lock().expect("lock").config_revision(),
                signal.current_seq(),
            );
            assert!(rev2 > rev1);
            assert!(seq2 > seq1);

            // Re-apply via setModes
            assert_eq!(controller.handle_raw_message(&set_many), IpcSideEffect::None);
            let (rev3, seq3) = (
                state.lock().expect("lock").config_revision(),
                signal.current_seq(),
            );
            assert!(rev3 > rev2);
            assert!(seq3 > seq2);
        }
    }
}
