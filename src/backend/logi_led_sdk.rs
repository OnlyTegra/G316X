//! Logitech G LED Illumination SDK backend via dynamic FFI (`libloading`).
//!
//! Dynamically loads `sdk_legacy_led_x64.dll` (bundled with Logitech G HUB) or
//! `LogitechLedEnginesWrapper.dll` without crashing if G HUB is closed or the
//! DLL is unavailable.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::backend::RenderTelemetry;
use crate::effects::reactive_ripple::GlobalKeyListener;
use crate::layout::{KEY_COUNT, LIGHT_BAR_COUNT};
use crate::logger;
use crate::state::{KeyboardState, LedColorUpdate, RenderSignal};
use crate::win_platform;

pub const LOGI_LED_BITMAP_WIDTH: usize = 21;
pub const LOGI_LED_BITMAP_HEIGHT: usize = 6;
pub const LOGI_LED_BITMAP_BYTES_PER_KEY: usize = 4;
pub const LOGI_LED_BITMAP_SIZE: usize =
    LOGI_LED_BITMAP_WIDTH * LOGI_LED_BITMAP_HEIGHT * LOGI_LED_BITMAP_BYTES_PER_KEY;

#[allow(dead_code)]
const LOGI_DEVICETYPE_MONOCHROME: i32 = 1 << 0;
#[allow(dead_code)]
const LOGI_DEVICETYPE_RGB: i32 = 1 << 1;
const LOGI_DEVICETYPE_PERKEY_RGB: i32 = 1 << 2;
/// Target exclusively per-key RGB keyboards (excludes `LOGI_DEVICETYPE_RGB`
/// mice/headsets/mousepads per `LogitechLEDLib.h`).
const LOGI_TARGET_DEVICES: i32 = LOGI_DEVICETYPE_PERKEY_RGB;

const TARGET_DYNAMIC_INTERVAL: Duration = Duration::from_micros(16_667); // 60 FPS
const STATIC_IDLE_POLL_INTERVAL: Duration = Duration::from_millis(250);
const AFK_POLL_INTERVAL: Duration = Duration::from_millis(100);
const RECONNECT_RETRY_INTERVAL: Duration = Duration::from_secs(2);
const INIT_SETTLE_DELAY: Duration = Duration::from_millis(100);
const SPIN_THRESHOLD: Duration = Duration::from_millis(2);
const MAX_FRAME_DT_SECS: f32 = 0.25;
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(5);
const SHUTDOWN_JOIN_TIMEOUT: Duration = Duration::from_millis(2000);
const SHUTDOWN_POLL_STEP: Duration = Duration::from_millis(20);

/// Maps each of the 97 `KEYS` indices in `src/layout.rs` to one or more
/// `(col, row)` cells in Logitech's 21×6 BGRA bitmap.
pub const LOGI_BITMAP_CELLS: [&[(usize, usize)]; KEY_COUNT] = [
    // A-Z (indices 0..=25)
    &[(1, 3)],  // 0: A
    &[(6, 4)],  // 1: B
    &[(4, 4)],  // 2: C
    &[(3, 3)],  // 3: D
    &[(3, 2)],  // 4: E
    &[(4, 3)],  // 5: F
    &[(5, 3)],  // 6: G
    &[(6, 3)],  // 7: H
    &[(8, 2)],  // 8: I
    &[(7, 3)],  // 9: J
    &[(8, 3)],  // 10: K
    &[(9, 3)],  // 11: L
    &[(8, 4)],  // 12: M
    &[(7, 4)],  // 13: N
    &[(9, 2)],  // 14: O
    &[(10, 2)], // 15: P
    &[(1, 2)],  // 16: Q
    &[(4, 2)],  // 17: R
    &[(2, 3)],  // 18: S
    &[(5, 2)],  // 19: T
    &[(7, 2)],  // 20: U
    &[(5, 4)],  // 21: V
    &[(2, 2)],  // 22: W
    &[(3, 4)],  // 23: X
    &[(6, 2)],  // 24: Y
    &[(2, 4)],  // 25: Z

    // Number row 1-0 (indices 26..=35)
    &[(1, 1)],  // 26: 1
    &[(2, 1)],  // 27: 2
    &[(3, 1)],  // 28: 3
    &[(4, 1)],  // 29: 4
    &[(5, 1)],  // 30: 5
    &[(6, 1)],  // 31: 6
    &[(7, 1)],  // 32: 7
    &[(8, 1)],  // 33: 8
    &[(9, 1)],  // 34: 9
    &[(10, 1)], // 35: 0

    // Main block (indices 36..=52)
    &[(13, 3)],          // 36: Enter
    &[(0, 0)],           // 37: Escape
    &[(13, 1)],          // 38: Backspace
    &[(0, 2)],           // 39: Tab
    &[(3, 5), (4, 5), (5, 5), (6, 5), (7, 5), (8, 5), (9, 5)], // 40: Space
    &[(11, 1)],          // 41: Minus
    &[(12, 1)],          // 42: Equal
    &[(11, 2)],          // 43: Left Bracket
    &[(12, 2)],          // 44: Right Bracket
    &[(13, 2), (12, 3)], // 45: Backslash / ISO hash
    &[(10, 3)],          // 46: Semicolon
    &[(11, 3)],          // 47: Quote
    &[(0, 1)],           // 48: Grave
    &[(9, 4)],           // 49: Comma
    &[(10, 4)],          // 50: Period
    &[(11, 4)],          // 51: Slash
    &[(0, 3)],           // 52: Caps Lock

    // F1-F12 (indices 53..=64)
    &[(1, 0)],  // 53: F1
    &[(2, 0)],  // 54: F2
    &[(3, 0)],  // 55: F3
    &[(4, 0)],  // 56: F4
    &[(5, 0)],  // 57: F5
    &[(6, 0)],  // 58: F6
    &[(7, 0)],  // 59: F7
    &[(8, 0)],  // 60: F8
    &[(9, 0)],  // 61: F9
    &[(10, 0)], // 62: F10
    &[(11, 0)], // 63: F11
    &[(12, 0)], // 64: F12

    // Navigation (indices 65..=69)
    &[(15, 0)], // 65: Delete
    &[(16, 5)], // 66: Arrow Right
    &[(14, 5)], // 67: Arrow Left
    &[(15, 5)], // 68: Arrow Down
    &[(15, 4)], // 69: Arrow Up

    // Numpad (indices 70..=86)
    &[(17, 1)],           // 70: Num Lock
    &[(18, 1)],           // 71: Numpad Divide
    &[(19, 1)],           // 72: Numpad Multiply
    &[(20, 1)],           // 73: Numpad Minus
    &[(20, 2), (20, 3)],  // 74: Numpad Plus
    &[(20, 4), (20, 5)],  // 75: Numpad Enter
    &[(17, 4)],           // 76: Numpad 1
    &[(18, 4)],           // 77: Numpad 2
    &[(19, 4)],           // 78: Numpad 3
    &[(17, 3)],           // 79: Numpad 4
    &[(18, 3)],           // 80: Numpad 5
    &[(19, 3)],           // 81: Numpad 6
    &[(17, 2)],           // 82: Numpad 7
    &[(18, 2)],           // 83: Numpad 8
    &[(19, 2)],           // 84: Numpad 9
    &[(17, 5), (18, 5)],  // 85: Numpad 0
    &[(19, 5)],           // 86: Numpad Decimal

    // ISO / Turkish special keys (indices 87..=88)
    &[(1, 4)],  // 87: ISO Key Left Of Z
    &[(12, 4)], // 88: Turkish Key Above Right Shift

    // Modifiers (indices 89..=96)
    &[(0, 5)],           // 89: Left Ctrl
    &[(0, 4)],           // 90: Left Shift
    &[(2, 5)],           // 91: Left Alt
    &[(1, 5)],           // 92: Left Win
    &[(13, 5)],          // 93: Right Ctrl
    &[(13, 4)],          // 94: Right Shift
    &[(10, 5)],          // 95: Right Alt
    &[(11, 5), (12, 5)], // 96: Fn
];

/// Maps each of the 97 `KEYS` indices to the official Logitech LED SDK
/// `KeyName` enum value (from `LogitechLEDLib.h`) for fallback per-key calls.
pub const LOGI_KEY_NAMES: [Option<i32>; KEY_COUNT] = [
    // A-Z (indices 0..=25)
    Some(0x1E), // A
    Some(0x30), // B
    Some(0x2E), // C
    Some(0x20), // D
    Some(0x12), // E
    Some(0x21), // F
    Some(0x22), // G
    Some(0x23), // H
    Some(0x17), // I
    Some(0x24), // J
    Some(0x25), // K
    Some(0x26), // L
    Some(0x32), // M
    Some(0x31), // N
    Some(0x18), // O
    Some(0x19), // P
    Some(0x10), // Q
    Some(0x13), // R
    Some(0x1F), // S
    Some(0x14), // T
    Some(0x16), // U
    Some(0x2F), // V
    Some(0x11), // W
    Some(0x2D), // X
    Some(0x15), // Y
    Some(0x2C), // Z

    // Number row 1-0 (indices 26..=35)
    Some(0x02), // 1
    Some(0x03), // 2
    Some(0x04), // 3
    Some(0x05), // 4
    Some(0x06), // 5
    Some(0x07), // 6
    Some(0x08), // 7
    Some(0x09), // 8
    Some(0x0A), // 9
    Some(0x0B), // 0

    // Main block (indices 36..=52)
    Some(0x1C), // Enter
    Some(0x01), // Escape
    Some(0x0E), // Backspace
    Some(0x0F), // Tab
    Some(0x39), // Space
    Some(0x0C), // Minus
    Some(0x0D), // Equal
    Some(0x1A), // Left Bracket
    Some(0x1B), // Right Bracket
    Some(0x2B), // Backslash
    Some(0x27), // Semicolon
    Some(0x28), // Quote
    Some(0x29), // Grave / Tilde
    Some(0x33), // Comma
    Some(0x34), // Period
    Some(0x35), // Slash
    Some(0x3A), // Caps Lock

    // F1-F12 (indices 53..=64)
    Some(0x3B), // F1
    Some(0x3C), // F2
    Some(0x3D), // F3
    Some(0x3E), // F4
    Some(0x3F), // F5
    Some(0x40), // F6
    Some(0x41), // F7
    Some(0x42), // F8
    Some(0x43), // F9
    Some(0x44), // F10
    Some(0x57), // F11
    Some(0x58), // F12

    // Navigation (indices 65..=69)
    Some(0x153), // Delete
    Some(0x14D), // Arrow Right
    Some(0x14B), // Arrow Left
    Some(0x150), // Arrow Down
    Some(0x148), // Arrow Up

    // Numpad (indices 70..=86)
    Some(0x45),  // Num Lock
    Some(0x135), // Numpad Divide
    Some(0x37),  // Numpad Multiply
    Some(0x4A),  // Numpad Minus
    Some(0x4E),  // Numpad Plus
    Some(0x11C), // Numpad Enter
    Some(0x4F),  // Numpad 1
    Some(0x50),  // Numpad 2
    Some(0x51),  // Numpad 3
    Some(0x4B),  // Numpad 4
    Some(0x4C),  // Numpad 5
    Some(0x4D),  // Numpad 6
    Some(0x47),  // Numpad 7
    Some(0x48),  // Numpad 8
    Some(0x49),  // Numpad 9
    Some(0x52),  // Numpad 0
    Some(0x53),  // Numpad Decimal

    // ISO / Turkish special keys (indices 87..=88)
    Some(0x56), // ISO Key Left Of Z
    None,       // Turkish Key Above Right Shift

    // Modifiers (indices 89..=96)
    Some(0x1D),  // Left Ctrl
    Some(0x2A),  // Left Shift
    Some(0x38),  // Left Alt
    Some(0x15B), // Left Win
    Some(0x11D), // Right Ctrl
    Some(0x36),  // Right Shift
    Some(0x138), // Right Alt
    None,        // Fn
];

/// Converts an `0..=255` RGB byte into a rounded `0..=100` percentage expected
/// by `LogiLedSetLightingForKeyWithKeyName`.
#[inline]
pub fn u8_to_pct(value: u8) -> i32 {
    ((value as u32 * 100 + 127) / 255) as i32
}

/// Encodes all 97 per-key colors into Logitech's 504-byte (21×6×4) **BGRA** bitmap
/// with zero heap allocations.
pub fn fill_logi_bitmap(
    key_updates: &[LedColorUpdate],
    bitmap: &mut [u8; LOGI_LED_BITMAP_SIZE],
) {
    bitmap.fill(0);
    for (idx, update) in key_updates.iter().enumerate() {
        let Some(&cells) = LOGI_BITMAP_CELLS.get(idx) else {
            continue;
        };
        for &(col, row) in cells {
            if col < LOGI_LED_BITMAP_WIDTH && row < LOGI_LED_BITMAP_HEIGHT {
                let offset = (row * LOGI_LED_BITMAP_WIDTH + col) * LOGI_LED_BITMAP_BYTES_PER_KEY;
                bitmap[offset] = update.b;
                bitmap[offset + 1] = update.g;
                bitmap[offset + 2] = update.r;
                bitmap[offset + 3] = 255;
            }
        }
    }
}

#[cfg(windows)]
#[link(name = "winmm")]
extern "system" {
    fn timeBeginPeriod(uPeriod: u32) -> u32;
    fn timeEndPeriod(uPeriod: u32) -> u32;
}

struct HighResTimerGuard(bool);

impl HighResTimerGuard {
    fn new() -> Self {
        #[cfg(windows)]
        {
            let active = unsafe { timeBeginPeriod(1) == 0 };
            if active {
                logger::info("SDK", "Timer di sistema Windows impostato a 1 ms (timeBeginPeriod).");
            }
            Self(active)
        }
        #[cfg(not(windows))]
        {
            Self(false)
        }
    }
}

impl Drop for HighResTimerGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        if self.0 {
            unsafe {
                let _ = timeEndPeriod(1);
            }
        }
    }
}

fn wait_until_hybrid(signal: &RenderSignal, seen_seq: u64, target: Instant) -> u64 {
    loop {
        let now = Instant::now();
        let current = signal.current_seq();
        if current != seen_seq || now >= target {
            return current;
        }
        let remaining = target.saturating_duration_since(now);
        if remaining > SPIN_THRESHOLD {
            let wait = remaining - SPIN_THRESHOLD;
            let new_seq = signal.wait_timeout_since(seen_seq, wait);
            if new_seq != seen_seq {
                return new_seq;
            }
        } else {
            std::hint::spin_loop();
        }
    }
}

struct ExitFlagGuard(Arc<AtomicBool>);

impl Drop for ExitFlagGuard {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

#[cfg(windows)]
mod ffi {
    use super::*;
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int, c_uchar};
    use std::path::PathBuf;

    use libloading::Library;

    type FnInit = unsafe extern "C" fn() -> bool;
    type FnInitWithName = unsafe extern "C" fn(*const c_char) -> bool;
    type FnGetSdkVersion = unsafe extern "C" fn(*mut c_int, *mut c_int, *mut c_int) -> bool;
    type FnSetTargetDevice = unsafe extern "C" fn(c_int) -> bool;
    type FnSetLightingFromBitmap = unsafe extern "C" fn(*mut c_uchar) -> bool;
    type FnSetLightingForKeyWithKeyName =
        unsafe extern "C" fn(c_int, c_int, c_int, c_int) -> bool;
    type FnSaveCurrentLighting = unsafe extern "C" fn() -> bool;
    type FnRestoreLighting = unsafe extern "C" fn() -> bool;
    type FnShutdown = unsafe extern "C" fn();

    const CANDIDATE_CACHE_TTL: Duration = Duration::from_secs(60);
    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
    const KEY_READ: u32 = 0x0002_0019;
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;
    const ERROR_SUCCESS: i32 = 0;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            h_key: isize,
            lp_sub_key: *const u16,
            ul_options: u32,
            sam_desired: u32,
            phk_result: *mut isize,
        ) -> i32;

        fn RegQueryValueExW(
            h_key: isize,
            lp_value_name: *const u16,
            lp_reserved: *const u32,
            lp_type: *mut u32,
            lp_data: *mut u8,
            lpcb_data: *mut u32,
        ) -> i32;

        fn RegCloseKey(h_key: isize) -> i32;
    }

    struct RegKey(isize);

    impl Drop for RegKey {
        fn drop(&mut self) {
            if self.0 != 0 {
                unsafe {
                    let _ = RegCloseKey(self.0);
                }
            }
        }
    }

    static CANDIDATE_CACHE: Mutex<Option<(Instant, Vec<PathBuf>)>> = Mutex::new(None);

    pub fn invalidate_candidate_cache() {
        let mut guard = CANDIDATE_CACHE.lock().unwrap_or_else(|p| p.into_inner());
        *guard = None;
    }

    pub fn candidate_dll_paths() -> Vec<PathBuf> {
        {
            let guard = CANDIDATE_CACHE.lock().unwrap_or_else(|p| p.into_inner());
            if let Some((cached_at, ref paths)) = *guard {
                if cached_at.elapsed() < CANDIDATE_CACHE_TTL {
                    return paths.clone();
                }
            }
        }

        let mut paths = Vec::new();

        if let Ok(custom) = std::env::var("G316X_LOGI_LED_DLL") {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                paths.push(PathBuf::from(trimmed));
            }
        }

        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                paths.push(dir.join("LogitechLedEnginesWrapper.dll"));
                paths.push(dir.join("sdk_legacy_led_x64.dll"));
            }
        }

        if let Some(reg_path) = query_registry_dll_path() {
            paths.push(reg_path);
        }

        paths.push(PathBuf::from(
            r"C:\Program Files\LGHUB\sdks\sdk_legacy_led_x64.dll",
        ));
        paths.push(PathBuf::from(
            r"C:\Program Files\LGHUB\LogitechLedEnginesWrapper.dll",
        ));
        paths.push(PathBuf::from(
            r"C:\Program Files\Logitech Gaming Software\SDK\LED\x64\LogitechLedEnginesWrapper.dll",
        ));
        paths.push(PathBuf::from("LogitechLedEnginesWrapper.dll"));
        paths.push(PathBuf::from("sdk_legacy_led_x64.dll"));

        let mut guard = CANDIDATE_CACHE.lock().unwrap_or_else(|p| p.into_inner());
        *guard = Some((Instant::now(), paths.clone()));
        paths
    }

    fn query_registry_dll_path() -> Option<PathBuf> {
        use std::ptr;

        let subkey: Vec<u16> = r"SOFTWARE\Classes\CLSID\{a6519e67-7632-4375-afdf-caa889744403}\ServerBinary"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        let mut hkey: isize = 0;
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                subkey.as_ptr(),
                0,
                KEY_READ,
                &mut hkey,
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let key = RegKey(hkey);

        let mut value_type: u32 = 0;
        let mut data_len: u32 = 0;
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                ptr::null(),
                ptr::null(),
                &mut value_type,
                ptr::null_mut(),
                &mut data_len,
            )
        };
        if status != ERROR_SUCCESS || data_len == 0 || (value_type != REG_SZ && value_type != REG_EXPAND_SZ) {
            return None;
        }

        let word_count = (data_len as usize).div_ceil(2);
        let mut buffer = vec![0u16; word_count];
        let mut actual_bytes = (buffer.len() * 2) as u32;
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                ptr::null(),
                ptr::null(),
                &mut value_type,
                buffer.as_mut_ptr() as *mut u8,
                &mut actual_bytes,
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }

        let valid_words = (actual_bytes as usize / 2).min(buffer.len());
        let slice = &buffer[..valid_words];
        let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        let decoded = String::from_utf16_lossy(&slice[..end]);
        let trimmed = decoded.trim().trim_matches('"');
        if trimmed.is_empty() {
            None
        } else {
            Some(PathBuf::from(trimmed))
        }
    }

    pub fn is_sdk_dll_available() -> bool {
        candidate_dll_paths().into_iter().any(|p| p.exists())
    }

    pub struct LogiLedLibrary {
        _lib: Library,
        pub dll_path: PathBuf,
        init: FnInit,
        init_with_name: Option<FnInitWithName>,
        get_sdk_version: Option<FnGetSdkVersion>,
        set_target_device: Option<FnSetTargetDevice>,
        set_lighting_from_bitmap: Option<FnSetLightingFromBitmap>,
        set_lighting_for_key_name: Option<FnSetLightingForKeyWithKeyName>,
        save_current_lighting: Option<FnSaveCurrentLighting>,
        restore_lighting: Option<FnRestoreLighting>,
        shutdown: FnShutdown,
        initialized: bool,
    }

    // SAFETY: Logitech SDK functions are called exclusively from the single SDK worker thread.
    unsafe impl Send for LogiLedLibrary {}

    impl LogiLedLibrary {
        pub fn load_from_path(path: &std::path::Path) -> Result<Self, String> {
            // SAFETY: Dynamic loading of a native DLL; symbol signatures match LogitechLEDLib.h.
            let lib = unsafe { Library::new(path) }
                .map_err(|err| format!("Impossibile caricare '{}': {err}", path.display()))?;

            unsafe {
                let init: FnInit = *lib
                    .get(b"LogiLedInit\0")
                    .map_err(|e| format!("Simbolo LogiLedInit mancante: {e}"))?;
                let shutdown: FnShutdown = *lib
                    .get(b"LogiLedShutdown\0")
                    .map_err(|e| format!("Simbolo LogiLedShutdown mancante: {e}"))?;
                let init_with_name: Option<FnInitWithName> = lib
                    .get(b"LogiLedInitWithName\0")
                    .ok()
                    .map(|s| *s);
                let get_sdk_version: Option<FnGetSdkVersion> = lib
                    .get(b"LogiLedGetSdkVersion\0")
                    .ok()
                    .map(|s| *s);
                let set_target_device: Option<FnSetTargetDevice> = lib
                    .get(b"LogiLedSetTargetDevice\0")
                    .ok()
                    .map(|s| *s);
                let set_lighting_from_bitmap: Option<FnSetLightingFromBitmap> = lib
                    .get(b"LogiLedSetLightingFromBitmap\0")
                    .ok()
                    .map(|s| *s);
                let set_lighting_for_key_name: Option<FnSetLightingForKeyWithKeyName> = lib
                    .get(b"LogiLedSetLightingForKeyWithKeyName\0")
                    .ok()
                    .map(|s| *s);
                let save_current_lighting: Option<FnSaveCurrentLighting> = lib
                    .get(b"LogiLedSaveCurrentLighting\0")
                    .ok()
                    .map(|s| *s);
                let restore_lighting: Option<FnRestoreLighting> = lib
                    .get(b"LogiLedRestoreLighting\0")
                    .ok()
                    .map(|s| *s);

                Ok(Self {
                    _lib: lib,
                    dll_path: path.to_path_buf(),
                    init,
                    init_with_name,
                    get_sdk_version,
                    set_target_device,
                    set_lighting_from_bitmap,
                    set_lighting_for_key_name,
                    save_current_lighting,
                    restore_lighting,
                    shutdown,
                    initialized: false,
                })
            }
        }

        pub fn load_default() -> Result<Self, String> {
            let mut last_err = "Nessuna DLL Logitech LED SDK trovata.".to_string();
            for candidate in candidate_dll_paths() {
                if candidate.is_absolute() && !candidate.exists() {
                    continue;
                }
                match Self::load_from_path(&candidate) {
                    Ok(lib) => return Ok(lib),
                    Err(err) => last_err = err,
                }
            }
            Err(format!(
                "Logitech LED SDK DLL non disponibile (verificare che Logitech G HUB sia installato): {last_err}"
            ))
        }

        pub fn init_sdk(&mut self, app_name: &str) -> Result<Option<(i32, i32, i32)>, String> {
            let ok = if let Some(init_with_name) = self.init_with_name {
                if let Ok(cname) = CString::new(app_name) {
                    unsafe { init_with_name(cname.as_ptr()) }
                } else {
                    unsafe { (self.init)() }
                }
            } else {
                unsafe { (self.init)() }
            };

            if !ok {
                return Err(
                    "LogiLedInit ha restituito false: assicurarsi che Logitech G HUB sia in esecuzione."
                        .to_string(),
                );
            }

            self.initialized = true;
            thread::sleep(INIT_SETTLE_DELAY);

            if let Some(set_target) = self.set_target_device {
                let target_ok = unsafe { set_target(LOGI_TARGET_DEVICES) };
                if !target_ok {
                    logger::warn(
                        "SDK",
                        &format!(
                            "LogiLedSetTargetDevice(0x{LOGI_TARGET_DEVICES:02X}) ha restituito false."
                        ),
                    );
                }
            } else {
                logger::warn("SDK", "Simbolo LogiLedSetTargetDevice non trovato nella DLL.");
            }
            if let Some(save) = self.save_current_lighting {
                let _ = unsafe { save() };
            }

            let version = self.get_sdk_version.and_then(|get_ver| {
                let mut maj = 0;
                let mut min = 0;
                let mut build = 0;
                if unsafe { get_ver(&mut maj, &mut min, &mut build) } {
                    Some((maj, min, build))
                } else {
                    None
                }
            });

            Ok(version)
        }

        pub fn set_lighting_from_bitmap(
            &self,
            bitmap: &mut [u8; LOGI_LED_BITMAP_SIZE],
        ) -> bool {
            match self.set_lighting_from_bitmap {
                Some(f) => unsafe { f(bitmap.as_mut_ptr()) },
                None => false,
            }
        }

        pub fn reassert_target_and_save(&self) -> bool {
            let mut ok = true;
            if let Some(set_target) = self.set_target_device {
                if !unsafe { set_target(LOGI_TARGET_DEVICES) } {
                    ok = false;
                }
            }
            if let Some(save) = self.save_current_lighting {
                if !unsafe { save() } {
                    ok = false;
                }
            }
            ok
        }

        pub fn set_lighting_for_keys_by_name(
            &self,
            prev_keys: &[LedColorUpdate],
            curr_keys: &[LedColorUpdate],
            force_all: bool,
        ) -> Result<bool, ()> {
            let Some(set_key) = self.set_lighting_for_key_name else {
                return Err(());
            };
            let mut attempted = 0usize;
            let mut any_ok = false;
            for (idx, update) in curr_keys.iter().enumerate() {
                if !force_all && prev_keys.get(idx) == Some(update) {
                    continue;
                }
                if let Some(Some(key_name)) = LOGI_KEY_NAMES.get(idx) {
                    attempted += 1;
                    let ok = unsafe {
                        set_key(
                            *key_name,
                            u8_to_pct(update.r),
                            u8_to_pct(update.g),
                            u8_to_pct(update.b),
                        )
                    };
                    if ok {
                        any_ok = true;
                    }
                }
            }
            if attempted == 0 {
                Ok(false)
            } else if any_ok {
                Ok(true)
            } else {
                Err(())
            }
        }

        pub fn restore_lighting(&self) {
            if self.initialized {
                if let Some(restore) = self.restore_lighting {
                    let _ = unsafe { restore() };
                }
            }
        }

        pub fn shutdown_sdk(&mut self) {
            if self.initialized {
                self.restore_lighting();
                unsafe { (self.shutdown)() };
                self.initialized = false;
            }
        }
    }

    impl Drop for LogiLedLibrary {
        fn drop(&mut self) {
            self.shutdown_sdk();
        }
    }
}

#[cfg(not(windows))]
mod ffi {
    use super::*;
    use std::path::Path;

    pub fn invalidate_candidate_cache() {}

    pub fn is_sdk_dll_available() -> bool {
        false
    }

    pub struct LogiLedLibrary;

    impl LogiLedLibrary {
        pub fn load_from_path(_path: &Path) -> Result<Self, String> {
            Err("Logitech G LED SDK e' supportato solo su Windows.".to_string())
        }

        pub fn load_default() -> Result<Self, String> {
            Err("Logitech G LED SDK e' supportato solo su Windows.".to_string())
        }

        pub fn init_sdk(&mut self, _app_name: &str) -> Result<Option<(i32, i32, i32)>, String> {
            Err("Logitech G LED SDK e' supportato solo su Windows.".to_string())
        }

        pub fn reassert_target_and_save(&self) -> bool {
            false
        }

        pub fn set_lighting_from_bitmap(
            &self,
            _bitmap: &mut [u8; LOGI_LED_BITMAP_SIZE],
        ) -> bool {
            false
        }

        pub fn set_lighting_for_keys_by_name(
            &self,
            _prev_keys: &[LedColorUpdate],
            _curr_keys: &[LedColorUpdate],
            _force_all: bool,
        ) -> Result<bool, ()> {
            Err(())
        }

        pub fn restore_lighting(&self) {}

        pub fn shutdown_sdk(&mut self) {}
    }
}

pub use ffi::is_sdk_dll_available;

enum SendOutcome {
    Sent,
    Unchanged,
    Failed,
}

fn run_sdk_thread(
    state: Arc<Mutex<KeyboardState>>,
    running: Arc<AtomicBool>,
    exited: Arc<AtomicBool>,
    signal: Arc<RenderSignal>,
    telemetry: Arc<RenderTelemetry>,
) {
    let _exit_guard = ExitFlagGuard(exited);
    let mut timer_guard: Option<HighResTimerGuard> = None;
    logger::info("SDK", "Thread Logitech G LED SDK avviato (target 60 FPS).");

    let use_keyname_mode = std::env::var("G316X_LOGI_MODE")
        .map(|v| v.eq_ignore_ascii_case("keyname"))
        .unwrap_or(false);

    let mut sdk: Option<ffi::LogiLedLibrary> = None;
    let mut retry_after: Option<Instant> = None;
    let mut last_tick = Instant::now();
    let mut next_frame = Instant::now();
    let mut was_active_dynamic = false;
    let mut is_afk = false;
    let mut needs_full_sync = true;
    let mut last_pushed_revision: Option<u64> = None;
    let mut last_bitmap = [0u8; LOGI_LED_BITMAP_SIZE];
    let mut curr_bitmap = [0u8; LOGI_LED_BITMAP_SIZE];
    let mut curr_keys: Vec<LedColorUpdate> = Vec::with_capacity(KEY_COUNT);
    let mut prev_keys: Vec<LedColorUpdate> = Vec::with_capacity(KEY_COUNT);
    let mut curr_bar: Vec<LedColorUpdate> = Vec::with_capacity(LIGHT_BAR_COUNT);
    let mut pressed_buf: Vec<usize> = Vec::with_capacity(32);
    let mut key_listener: Option<GlobalKeyListener> = None;
    let mut last_heartbeat = Instant::now();
    let mut heartbeat_frames: u64 = 0;
    let mut fps_window_start = Instant::now();
    let mut fps_window_frames: u64 = 0;
    let mut last_actual_fps: f32 = 0.0;

    while running.load(Ordering::Acquire) {
        let tick_start = Instant::now();
        let dt_secs = tick_start
            .saturating_duration_since(last_tick)
            .as_secs_f32()
            .min(MAX_FRAME_DT_SECS);
        last_tick = tick_start;

        let idle_dur = win_platform::system_idle_duration().unwrap_or(Duration::ZERO);
        let idle_secs = idle_dur.as_secs();

        pressed_buf.clear();
        if let Some(listener) = key_listener.as_ref() {
            listener.drain_pressed_keys(&mut pressed_buf);
        }

        let (
            snapshot_taken,
            config_revision,
            active_dynamic,
            should_be_afk,
            reconnect_requested,
            want_key_listener,
            seen_seq,
        ) = {
            let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
            guard.advance_effects(dt_secs);
            for &key_idx in &pressed_buf {
                guard.trigger_ripple_key(key_idx);
            }
            let reconnect_requested = guard.take_reconnect_request();
            let afk_enabled = guard.afk_enabled();
            let afk_timeout_secs = guard.afk_timeout_secs();
            let want_ripple = guard.has_any_reactive_ripple();
            let active_dynamic = guard.has_any_continuous_effect() || guard.has_active_ripples();
            let config_revision = guard.config_revision();
            let should_be_afk =
                afk_enabled && idle_dur >= Duration::from_secs(afk_timeout_secs as u64);
            guard.set_activity_status(should_be_afk, idle_secs);

            let just_went_idle = was_active_dynamic && !active_dynamic;
            was_active_dynamic = if should_be_afk { false } else { active_dynamic };

            let needs_push = active_dynamic
                || just_went_idle
                || needs_full_sync
                || reconnect_requested
                || last_pushed_revision != Some(config_revision);

            let take_snapshot = !should_be_afk && needs_push;
            if take_snapshot {
                guard.fill_frame_snapshot(&mut curr_keys, &mut curr_bar);
            }
            let seen_seq = signal.current_seq();
            (
                take_snapshot,
                config_revision,
                active_dynamic,
                should_be_afk,
                reconnect_requested,
                want_ripple && !should_be_afk,
                seen_seq,
            )
        };

        if want_key_listener && key_listener.is_none() {
            key_listener = Some(GlobalKeyListener::start(Arc::clone(&signal)));
        } else if !want_key_listener && key_listener.is_some() {
            if let Some(mut listener) = key_listener.take() {
                listener.shutdown();
            }
        }

        if reconnect_requested {
            logger::info("SDK", "Riconnessione manuale Logitech LED SDK richiesta.");
            ffi::invalidate_candidate_cache();
            if let Some(mut lib) = sdk.take() {
                lib.shutdown_sdk();
            }
            retry_after = None;
            needs_full_sync = true;
            prev_keys.clear();
        }

        if !is_afk && should_be_afk {
            logger::info("SDK", "AFK attivo: ripristino illuminazione G HUB.");
            if let Some(lib) = sdk.as_ref() {
                lib.restore_lighting();
            }
            is_afk = true;
            needs_full_sync = true;
        } else if is_afk && !should_be_afk {
            logger::info("SDK", "Risveglio da AFK: ripresa illuminazione SDK.");
            is_afk = false;
            needs_full_sync = true;
            prev_keys.clear();
            let reassert_ok = sdk
                .as_ref()
                .map_or(true, |lib| lib.reassert_target_and_save());
            if !reassert_ok {
                logger::warn(
                    "SDK",
                    "Risveglio da AFK: reassert target/save fallito; pianifico riconnessione SDK.",
                );
                if let Some(mut old) = sdk.take() {
                    old.shutdown_sdk();
                }
                retry_after = None;
            }
        }

        let can_connect_now = retry_after.map_or(true, |t| Instant::now() >= t);
        if sdk.is_none() && can_connect_now {
            match ffi::LogiLedLibrary::load_default().and_then(|mut lib| {
                let ver = lib.init_sdk("Logitech G316 X 98")?;
                Ok((lib, ver))
            }) {
                Ok((lib, ver)) => {
                    let ver_str = ver
                        .map(|(a, b, c)| format!("{a}.{b}.{c}"))
                        .unwrap_or_else(|| "n/d".to_string());
                    logger::info(
                        "SDK",
                        &format!(
                            "Logitech G LED SDK inizializzato (versione {ver_str}, DLL='{}').",
                            lib.dll_path.display()
                        ),
                    );
                    sdk = Some(lib);
                    retry_after = None;
                    needs_full_sync = true;
                    prev_keys.clear();
                    let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
                    guard.set_connection_status(
                        true,
                        format!("Connessa (Logitech G LED SDK {ver_str})"),
                        None,
                    );
                    guard.set_conflict_warning(None);
                    guard.set_lamparray_unavailable(false);
                }
                Err(err_msg) => {
                    retry_after = Some(Instant::now() + RECONNECT_RETRY_INTERVAL);
                    logger::warn("SDK", &format!("Connessione SDK non riuscita: {err_msg}"));
                    let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
                    guard.set_connection_status(
                        false,
                        "In attesa di Logitech G HUB (SDK)".to_string(),
                        Some(err_msg),
                    );
                }
            }
        }

        if let Some(lib) = sdk.as_ref() {
            if !is_afk && snapshot_taken {
                let outcome = if use_keyname_mode {
                    let force = needs_full_sync || prev_keys.len() != curr_keys.len();
                    match lib.set_lighting_for_keys_by_name(&prev_keys, &curr_keys, force) {
                        Ok(true) => SendOutcome::Sent,
                        Ok(false) => SendOutcome::Unchanged,
                        Err(()) => SendOutcome::Failed,
                    }
                } else {
                    fill_logi_bitmap(&curr_keys, &mut curr_bitmap);
                    if !needs_full_sync && curr_bitmap == last_bitmap {
                        SendOutcome::Unchanged
                    } else if lib.set_lighting_from_bitmap(&mut curr_bitmap) {
                        last_bitmap = curr_bitmap;
                        SendOutcome::Sent
                    } else {
                        let force = needs_full_sync || prev_keys.len() != curr_keys.len();
                        match lib.set_lighting_for_keys_by_name(&prev_keys, &curr_keys, force) {
                            Ok(true) => SendOutcome::Sent,
                            Ok(false) => SendOutcome::Unchanged,
                            Err(()) => SendOutcome::Failed,
                        }
                    }
                };

                match outcome {
                    SendOutcome::Sent => {
                        prev_keys.clear();
                        prev_keys.extend_from_slice(&curr_keys);
                        needs_full_sync = false;
                        last_pushed_revision = Some(config_revision);
                        heartbeat_frames = heartbeat_frames.saturating_add(1);
                        fps_window_frames = fps_window_frames.saturating_add(1);
                        let win_secs = fps_window_start.elapsed().as_secs_f32();
                        if win_secs >= 0.5 {
                            last_actual_fps = fps_window_frames as f32 / win_secs;
                            fps_window_start = Instant::now();
                            fps_window_frames = 0;
                        }
                        telemetry.record_frame(last_actual_fps);
                    }
                    SendOutcome::Unchanged => {
                        needs_full_sync = false;
                        last_pushed_revision = Some(config_revision);
                    }
                    SendOutcome::Failed => {
                        logger::warn(
                            "SDK",
                            "Invio frame Logitech LED SDK fallito; nuovo tentativo di init tra 2s.",
                        );
                        if let Some(mut old) = sdk.take() {
                            old.shutdown_sdk();
                        }
                        retry_after = Some(Instant::now() + RECONNECT_RETRY_INTERVAL);
                    }
                }
            }
        }

        if last_heartbeat.elapsed() >= HEARTBEAT_INTERVAL {
            let secs = last_heartbeat.elapsed().as_secs_f64();
            logger::info(
                "SDK",
                &format!(
                    "Heartbeat SDK: connected={} | afk={is_afk} | {heartbeat_frames} frame in {secs:.2}s",
                    sdk.is_some()
                ),
            );
            last_heartbeat = Instant::now();
            heartbeat_frames = 0;
        }

        if reconnect_requested || !pressed_buf.is_empty() {
            next_frame = tick_start;
        }

        if is_afk {
            timer_guard = None;
            signal.wait_timeout_since(seen_seq, AFK_POLL_INTERVAL);
            next_frame = Instant::now();
        } else if active_dynamic && sdk.is_some() {
            if timer_guard.is_none() {
                timer_guard = Some(HighResTimerGuard::new());
            }
            next_frame += TARGET_DYNAMIC_INTERVAL;
            let now = Instant::now();
            if next_frame < now {
                next_frame = now;
            }
            let new_seq = wait_until_hybrid(&signal, seen_seq, next_frame);
            if new_seq != seen_seq {
                next_frame = Instant::now();
            }
        } else {
            timer_guard = None;
            signal.wait_timeout_since(seen_seq, STATIC_IDLE_POLL_INTERVAL);
            next_frame = Instant::now();
        }
    }

    if let Some(mut listener) = key_listener.take() {
        listener.shutdown();
    }
    if let Some(mut lib) = sdk.take() {
        lib.shutdown_sdk();
    }
    logger::info("SDK", "Thread Logitech G LED SDK terminato (LogiLedShutdown completato).");
}

pub struct LogiLedSdkService {
    running: Arc<AtomicBool>,
    exited: Arc<AtomicBool>,
    signal: Arc<RenderSignal>,
    handle: Option<JoinHandle<()>>,
}

impl LogiLedSdkService {
    pub fn start(state: Arc<Mutex<KeyboardState>>) -> Self {
        Self::start_with_telemetry(state, Arc::new(RenderTelemetry::new(60)))
    }

    pub fn start_with_telemetry(
        state: Arc<Mutex<KeyboardState>>,
        telemetry: Arc<RenderTelemetry>,
    ) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let exited = Arc::new(AtomicBool::new(false));
        let signal = state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .render_signal();

        let t_running = Arc::clone(&running);
        let t_exited = Arc::clone(&exited);
        let t_state = Arc::clone(&state);
        let t_signal = Arc::clone(&signal);
        let t_telemetry = Arc::clone(&telemetry);

        let handle = match thread::Builder::new()
            .name("g316x-logi-sdk".to_string())
            .spawn(move || {
                run_sdk_thread(t_state, t_running, t_exited, t_signal, t_telemetry);
            }) {
            Ok(h) => Some(h),
            Err(err) => {
                running.store(false, Ordering::Release);
                exited.store(true, Ordering::Release);
                logger::error(
                    "SDK",
                    &format!("Impossibile avviare thread g316x-logi-sdk: {err}"),
                );
                None
            }
        };

        Self {
            running,
            exited,
            signal,
            handle,
        }
    }

    pub fn signal_handles(&self) -> (Arc<AtomicBool>, Arc<AtomicBool>) {
        (Arc::clone(&self.running), Arc::clone(&self.exited))
    }

    pub fn shutdown(&mut self) {
        self.running.store(false, Ordering::Release);
        self.signal.notify();
        if let Some(handle) = self.handle.take() {
            let start = Instant::now();
            while !self.exited.load(Ordering::Acquire) && start.elapsed() < SHUTDOWN_JOIN_TIMEOUT {
                thread::sleep(SHUTDOWN_POLL_STEP);
            }
            if self.exited.load(Ordering::Acquire) {
                let _ = handle.join();
            } else {
                logger::warn("SDK", "Timeout join thread g316x-logi-sdk; detach.");
                drop(handle);
            }
        }
    }
}

impl Drop for LogiLedSdkService {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::KEYS;

    #[test]
    fn test_u8_to_pct_rounding() {
        assert_eq!(u8_to_pct(0), 0);
        assert_eq!(u8_to_pct(128), 50);
        assert_eq!(u8_to_pct(255), 100);
    }

    #[test]
    fn test_all_keys_have_valid_bitmap_bounds() {
        assert_eq!(LOGI_BITMAP_CELLS.len(), KEY_COUNT);
        assert_eq!(LOGI_KEY_NAMES.len(), KEY_COUNT);
        for (idx, cells) in LOGI_BITMAP_CELLS.iter().enumerate() {
            assert!(!cells.is_empty(), "key index {idx} has empty bitmap cells");
            for &(col, row) in *cells {
                assert!(
                    col < LOGI_LED_BITMAP_WIDTH && row < LOGI_LED_BITMAP_HEIGHT,
                    "key {idx} ({}) out of bitmap bounds: ({col}, {row})",
                    KEYS[idx].name
                );
            }
        }
    }

    #[test]
    fn test_bitmap_bgra_encoding_and_layout() {
        let mut keys: Vec<LedColorUpdate> = KEYS
            .iter()
            .map(|k| LedColorUpdate {
                id: k.id,
                r: 0,
                g: 0,
                b: 0,
            })
            .collect();

        // Esc (index 37 -> col 0, row 0) = pure red
        keys[37].r = 255;
        // A (index 0 -> col 1, row 3) = RGB(10, 20, 30)
        keys[0].r = 10;
        keys[0].g = 20;
        keys[0].b = 30;
        // Space (index 40 -> cols 3..=9, row 5) = pure blue
        keys[40].b = 200;

        let mut bitmap = [0u8; LOGI_LED_BITMAP_SIZE];
        fill_logi_bitmap(&keys, &mut bitmap);

        // Esc: offset 0 -> BGRA = [0, 0, 255, 255]
        assert_eq!(&bitmap[0..4], &[0, 0, 255, 255]);

        // A: row 3, col 1 -> BGRA = [30, 20, 10, 255]
        let a_off = (3 * LOGI_LED_BITMAP_WIDTH + 1) * 4;
        assert_eq!(&bitmap[a_off..a_off + 4], &[30, 20, 10, 255]);

        // Space center: row 5, col 6 -> BGRA = [200, 0, 0, 255]
        let sp_off = (5 * LOGI_LED_BITMAP_WIDTH + 6) * 4;
        assert_eq!(&bitmap[sp_off..sp_off + 4], &[200, 0, 0, 255]);
    }

    #[test]
    fn test_target_device_excludes_mouse_rgb() {
        assert_eq!(LOGI_DEVICETYPE_PERKEY_RGB, 0x04);
        assert_eq!(LOGI_TARGET_DEVICES, LOGI_DEVICETYPE_PERKEY_RGB);
        assert_eq!(LOGI_TARGET_DEVICES & LOGI_DEVICETYPE_RGB, 0);
    }

    #[test]
    fn test_missing_dll_returns_err_without_panic() {
        let res = ffi::LogiLedLibrary::load_from_path(std::path::Path::new(
            r"C:\nonexistent\does_not_exist_logi_led.dll",
        ));
        assert!(res.is_err());
    }
}
