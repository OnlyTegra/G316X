//! Output backend selector for RGB keyboard control.
//!
//! Defaults to the official Logitech G LED Illumination SDK (`sdk_legacy_led_x64.dll`
//! / `LogitechLedEnginesWrapper.dll` installed with G HUB). The legacy raw HID++
//! backend remains available as an optional fallback via `G316X_BACKEND=hid` or
//! `G316X_BACKEND=auto`.

pub mod logi_led_sdk;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use crate::hid_backend::HidRenderService;
use crate::logger;
use crate::state::KeyboardState;

use self::logi_led_sdk::LogiLedSdkService;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    LogiLedSdk,
    HidRaw,
}

impl BackendKind {
    pub fn from_env() -> Self {
        match std::env::var("G316X_BACKEND")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "hid" | "hidpp" | "raw" => Self::HidRaw,
            "auto" => {
                if logi_led_sdk::is_sdk_dll_available() {
                    Self::LogiLedSdk
                } else {
                    Self::HidRaw
                }
            }
            _ => Self::LogiLedSdk,
        }
    }
}

pub enum RgbBackendService {
    LogiSdk(LogiLedSdkService),
    Hid(HidRenderService),
}

impl RgbBackendService {
    pub fn start(state: Arc<Mutex<KeyboardState>>) -> Self {
        match BackendKind::from_env() {
            BackendKind::LogiLedSdk => {
                logger::info(
                    "backend",
                    "Backend RGB selezionato: Logitech G LED Illumination SDK (predefinito).",
                );
                Self::LogiSdk(LogiLedSdkService::start(state))
            }
            BackendKind::HidRaw => {
                logger::info(
                    "backend",
                    "Backend RGB selezionato: HID++ grezzo (fallback G316X_BACKEND=hid).",
                );
                Self::Hid(HidRenderService::start(state))
            }
        }
    }

    pub fn signal_handles(&self) -> (Arc<AtomicBool>, Arc<AtomicBool>) {
        match self {
            Self::LogiSdk(svc) => svc.signal_handles(),
            Self::Hid(svc) => svc.signal_handles(),
        }
    }

    pub fn shutdown(&mut self) {
        match self {
            Self::LogiSdk(svc) => svc.shutdown(),
            Self::Hid(svc) => svc.shutdown(),
        }
    }
}
