//! Output backend selector for RGB keyboard control.
//!
//! Defaults to the official Logitech G LED Illumination SDK (`sdk_legacy_led_x64.dll`
//! / `LogitechLedEnginesWrapper.dll` installed with G HUB). The legacy raw HID++
//! backend remains available as an optional fallback via `G316X_BACKEND=hid` or
//! `G316X_BACKEND=auto`.

pub mod lamp_array;
pub mod logi_led_sdk;
pub mod sdk_probe;

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Deserializer, Serialize};

use crate::hid_backend::HidRenderService;
use crate::logger;
use crate::state::KeyboardState;

use self::lamp_array::LampArrayService;
use self::logi_led_sdk::LogiLedSdkService;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendPreference {
    #[default]
    Sdk,
    LampArray,
    Hid,
    Auto,
}

impl<'de> Deserialize<'de> for BackendPreference {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer).unwrap_or_default();
        Ok(match raw.trim().to_ascii_lowercase().as_str() {
            "lamp_array" | "lamparray" => Self::LampArray,
            "hid" | "hidpp" | "raw" => Self::Hid,
            "auto" => Self::Auto,
            // Legacy "hybrid" and unknown values safely fall back to pure G HUB SDK.
            "sdk" | "hybrid" | _ => Self::Sdk,
        })
    }
}

/// Lock-free telemetry shared between the active render/output backend and the UI/IPC layer.
pub struct RenderTelemetry {
    frames_sent: AtomicU64,
    actual_fps_x100: AtomicU32,
    target_fps: AtomicU32,
}

impl RenderTelemetry {
    pub fn new(target_fps: u32) -> Self {
        Self {
            frames_sent: AtomicU64::new(0),
            actual_fps_x100: AtomicU32::new(0),
            target_fps: AtomicU32::new(target_fps.max(1)),
        }
    }

    #[inline]
    pub fn record_frame(&self, fps: f32) {
        self.frames_sent.fetch_add(1, Ordering::Relaxed);
        let scaled = if fps.is_finite() && fps >= 0.0 {
            (fps * 100.0).round().min(u32::MAX as f32) as u32
        } else {
            0
        };
        self.actual_fps_x100.store(scaled, Ordering::Relaxed);
    }

    #[inline]
    pub fn frames_sent(&self) -> u64 {
        self.frames_sent.load(Ordering::Relaxed)
    }

    #[inline]
    pub fn actual_fps(&self) -> f32 {
        self.actual_fps_x100.load(Ordering::Relaxed) as f32 / 100.0
    }

    #[inline]
    pub fn target_fps(&self) -> u32 {
        self.target_fps.load(Ordering::Relaxed)
    }

    #[inline]
    pub fn set_target_fps(&self, fps: u32) {
        self.target_fps.store(fps.max(1), Ordering::Relaxed);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    LogiLedSdk,
    LampArray,
    HidRaw,
}

impl BackendKind {
    pub fn resolve(pref: BackendPreference) -> Self {
        let env_val = std::env::var("G316X_BACKEND")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if !env_val.is_empty() {
            return match env_val.as_str() {
                "lamp_array" | "lamparray" => Self::LampArray,
                "hid" | "hidpp" | "raw" => Self::HidRaw,
                "auto" => {
                    if logi_led_sdk::is_sdk_dll_available() {
                        Self::LogiLedSdk
                    } else {
                        Self::HidRaw
                    }
                }
                // "sdk", legacy "hybrid", or unknown -> safe SDK default
                _ => Self::LogiLedSdk,
            };
        }
        match pref {
            BackendPreference::Sdk => Self::LogiLedSdk,
            BackendPreference::LampArray => Self::LampArray,
            BackendPreference::Hid => Self::HidRaw,
            BackendPreference::Auto => {
                if logi_led_sdk::is_sdk_dll_available() {
                    Self::LogiLedSdk
                } else {
                    Self::HidRaw
                }
            }
        }
    }

    pub fn from_env() -> Self {
        Self::resolve(BackendPreference::Sdk)
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::LogiLedSdk => "sdk",
            Self::LampArray => "lamp_array",
            Self::HidRaw => "hid",
        }
    }

    pub fn lightbar_supported(&self) -> bool {
        matches!(self, Self::LampArray | Self::HidRaw)
    }
}

pub enum RgbBackendService {
    LogiSdk(LogiLedSdkService),
    LampArray(LampArrayService),
    Hid(HidRenderService),
}

impl RgbBackendService {
    pub fn start(state: Arc<Mutex<KeyboardState>>) -> Self {
        Self::start_with_preference(
            state,
            BackendPreference::Sdk,
            Arc::new(RenderTelemetry::new(60)),
        )
    }

    pub fn start_with_preference(
        state: Arc<Mutex<KeyboardState>>,
        pref: BackendPreference,
        telemetry: Arc<RenderTelemetry>,
    ) -> Self {
        match BackendKind::resolve(pref) {
            BackendKind::LogiLedSdk => {
                logger::info(
                    "backend",
                    "Backend RGB selezionato: Logitech G LED Illumination SDK.",
                );
                Self::LogiSdk(LogiLedSdkService::start_with_telemetry(state, telemetry))
            }
            BackendKind::LampArray => {
                logger::info(
                    "backend",
                    "Backend RGB selezionato: Windows LampArray (Dynamic Lighting).",
                );
                Self::LampArray(LampArrayService::start_with_telemetry(state, telemetry))
            }
            BackendKind::HidRaw => {
                logger::info(
                    "backend",
                    "Backend RGB selezionato: HID++ grezzo.",
                );
                Self::Hid(HidRenderService::start_with_telemetry(state, telemetry))
            }
        }
    }

    pub fn backend_kind(&self) -> BackendKind {
        match self {
            Self::LogiSdk(_) => BackendKind::LogiLedSdk,
            Self::LampArray(_) => BackendKind::LampArray,
            Self::Hid(_) => BackendKind::HidRaw,
        }
    }

    pub fn signal_handles(&self) -> (Arc<AtomicBool>, Arc<AtomicBool>) {
        match self {
            Self::LogiSdk(svc) => svc.signal_handles(),
            Self::LampArray(svc) => svc.signal_handles(),
            Self::Hid(svc) => svc.signal_handles(),
        }
    }

    pub fn shutdown(&mut self) {
        match self {
            Self::LogiSdk(svc) => svc.shutdown(),
            Self::LampArray(svc) => svc.shutdown(),
            Self::Hid(svc) => svc.shutdown(),
        }
    }
}
