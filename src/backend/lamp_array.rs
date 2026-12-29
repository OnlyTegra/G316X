//! Native Windows Dynamic Lighting (`Windows.Devices.Lights.LampArray`) backend.
//!
//! Uses Logitech G HUB's own `logi_lamparray_service` VHF endpoint (`0x046D:0xC36B`)
//! so Windows and G HUB serialize USB writes cleanly with zero packet collisions.
//! Exposes 125 lamps on G316 X 98 ANSI (95 `Control` keys + 30 `Accent` top-bar zones).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::backend::RenderTelemetry;
use crate::effects::reactive_ripple::GlobalKeyListener;
use crate::layout::{KEYS, KEY_COUNT, LIGHT_BAR_COUNT, UI_GRID_HEIGHT, UI_GRID_WIDTH};
use crate::logger;
use crate::state::{KeyboardState, LedColorUpdate, RenderSignal};
use crate::win_platform;

const SHUTDOWN_JOIN_TIMEOUT: Duration = Duration::from_millis(2000);
const SHUTDOWN_POLL_STEP: Duration = Duration::from_millis(20);
const UNAVAILABLE_POLL_INTERVAL: Duration = Duration::from_millis(500);
const RECONNECT_RETRY_INTERVAL: Duration = Duration::from_secs(2);
const STATIC_IDLE_POLL_INTERVAL: Duration = Duration::from_millis(250);
const AFK_POLL_INTERVAL: Duration = Duration::from_millis(100);
const MAX_FRAME_DT_SECS: f32 = 0.25;

/// Semantic target in our G316 X 98 layout for a single hardware `LampArray` index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LampTarget {
    Key(usize),
    LightBar(usize),
    Unmapped,
}

/// Hardware-independent descriptor of a single lamp inside a `LampArray`.
#[derive(Debug, Clone, Copy)]
pub struct LampDescriptor {
    pub index: i32,
    pub pos_x: f32,
    pub pos_y: f32,
    pub is_accent: bool,
    pub is_control: bool,
}

/// Precomputed `LampArray` index -> layout target mapping.
#[derive(Debug, Clone)]
pub struct LampMapping {
    pub entries: Vec<(i32, LampTarget)>,
}

/// Maps Windows `VirtualKey` codes to one or two `KEYS` indices (ordered left -> right).
/// When a VK maps to two indices (e.g. `Enter` / `Numpad Enter`, `Delete` / `Numpad Decimal`),
/// the caller sorts the returned lamp indices by `pos_x` so leftmost maps to the main key
/// and rightmost maps to the numpad key.
pub const VK_TO_KEY_INDICES: &[(i32, &[usize])] = &[
    // A-Z
    (0x41, &[0]),  // A
    (0x42, &[1]),  // B
    (0x43, &[2]),  // C
    (0x44, &[3]),  // D
    (0x45, &[4]),  // E
    (0x46, &[5]),  // F
    (0x47, &[6]),  // G
    (0x48, &[7]),  // H
    (0x49, &[8]),  // I
    (0x4A, &[9]),  // J
    (0x4B, &[10]), // K
    (0x4C, &[11]), // L
    (0x4D, &[12]), // M
    (0x4E, &[13]), // N
    (0x4F, &[14]), // O
    (0x50, &[15]), // P
    (0x51, &[16]), // Q
    (0x52, &[17]), // R
    (0x53, &[18]), // S
    (0x54, &[19]), // T
    (0x55, &[20]), // U
    (0x56, &[21]), // V
    (0x57, &[22]), // W
    (0x58, &[23]), // X
    (0x59, &[24]), // Y
    (0x5A, &[25]), // Z
    // Number row 1-0
    (0x31, &[26]),
    (0x32, &[27]),
    (0x33, &[28]),
    (0x34, &[29]),
    (0x35, &[30]),
    (0x36, &[31]),
    (0x37, &[32]),
    (0x38, &[33]),
    (0x39, &[34]),
    (0x30, &[35]),
    // Main block
    (0x0D, &[36, 75]), // Enter, Numpad Enter
    (0x1B, &[37]),     // Escape
    (0x08, &[38]),     // Backspace
    (0x09, &[39]),     // Tab
    (0x20, &[40]),     // Space
    (0xBD, &[41]),     // Minus
    (0xBB, &[42]),     // Equal
    (0xDB, &[43]),     // Left Bracket
    (0xDD, &[44]),     // Right Bracket
    (0xDC, &[45]),     // Backslash
    (0xBA, &[46]),     // Semicolon
    (0xDE, &[47]),     // Quote
    (0xC0, &[48]),     // Grave
    (0xBC, &[49]),     // Comma
    (0xBE, &[50]),     // Period
    (0xBF, &[51]),     // Slash
    (0x14, &[52]),     // Caps Lock
    // F1-F12
    (0x70, &[53]),
    (0x71, &[54]),
    (0x72, &[55]),
    (0x73, &[56]),
    (0x74, &[57]),
    (0x75, &[58]),
    (0x76, &[59]),
    (0x77, &[60]),
    (0x78, &[61]),
    (0x79, &[62]),
    (0x7A, &[63]),
    (0x7B, &[64]),
    // Navigation
    (0x2E, &[65, 86]), // Delete, Numpad Decimal
    (0x27, &[66]),     // Arrow Right
    (0x25, &[67]),     // Arrow Left
    (0x28, &[68]),     // Arrow Down
    (0x26, &[69]),     // Arrow Up
    // Numpad
    (0x90, &[70]), // Num Lock
    (0x6F, &[71]), // Numpad Divide
    (0x6A, &[72]), // Numpad Multiply
    (0x6D, &[73]), // Numpad Minus
    (0x6B, &[74]), // Numpad Plus
    (0x61, &[76]), // Numpad 1
    (0x62, &[77]), // Numpad 2
    (0x63, &[78]), // Numpad 3
    (0x64, &[79]), // Numpad 4
    (0x65, &[80]), // Numpad 5
    (0x66, &[81]), // Numpad 6
    (0x67, &[82]), // Numpad 7
    (0x68, &[83]), // Numpad 8
    (0x69, &[84]), // Numpad 9
    (0x60, &[85]), // Numpad 0
    (0x6E, &[86]), // Numpad Decimal (explicit VK)
    // Modifiers
    (0xA2, &[89]), // Left Ctrl
    (0xA0, &[90]), // Left Shift
    (0xA4, &[91]), // Left Alt
    (0x5B, &[92]), // Left Win
    (0xA3, &[93]), // Right Ctrl
    (0xA1, &[94]), // Right Shift
    (0xA5, &[95]), // Right Alt
    // ISO OEM 102
    (0xE2, &[87]),
];

/// Builds a panic-free, layout-resilient mapping from `LampArray` indices to our
/// 97-key + 30-zone lightbar model:
/// - `Accent` lamps are sorted ascending by physical `pos_x` and mapped across `LightBar(0..30)`.
/// - `Control` lamps match first by exact `VirtualKey` (disambiguating shared VKs by `pos_x`),
///   then remaining unclaimed `Control` lamps (e.g. `Fn`, ISO/Turkish keys) match by normalized
///   physical `(pos_x, pos_y)` nearest neighbor against unclaimed `KEYS`.
pub fn build_lamp_mapping(
    descriptors: &[LampDescriptor],
    vk_pairs: &[(i32, Vec<i32>)],
) -> LampMapping {
    use std::collections::HashMap;

    let mut assigned: HashMap<i32, LampTarget> = HashMap::with_capacity(descriptors.len());
    let mut by_index: HashMap<i32, &LampDescriptor> = HashMap::with_capacity(descriptors.len());
    for d in descriptors {
        by_index.insert(d.index, d);
    }

    // 1. Accent lamps -> 30-zone top lightbar sorted left-to-right by X position.
    let mut accents: Vec<&LampDescriptor> =
        descriptors.iter().filter(|d| d.is_accent).collect();
    accents.sort_by(|a, b| a.pos_x.total_cmp(&b.pos_x));
    let accent_count = accents.len();
    for (i, d) in accents.iter().enumerate() {
        let zone = ((i * LIGHT_BAR_COUNT) / accent_count.max(1)).min(LIGHT_BAR_COUNT - 1);
        assigned.insert(d.index, LampTarget::LightBar(zone));
    }

    // 2. Control lamps Tier 1: VirtualKey exact match.
    let mut key_claimed = [false; KEY_COUNT];
    for (vk, key_targets) in vk_pairs {
        let Some(&(_, layout_indices)) = VK_TO_KEY_INDICES.iter().find(|&&(v, _)| v == *vk) else {
            continue;
        };
        let mut lamp_indices: Vec<i32> = key_targets
            .iter()
            .copied()
            .filter(|idx| {
                by_index
                    .get(idx)
                    .map_or(false, |d| d.is_control && !assigned.contains_key(&d.index))
            })
            .collect();
        if lamp_indices.is_empty() {
            continue;
        }
        lamp_indices.sort_by(|a, b| {
            let ax = by_index.get(a).map_or(0.0, |d| d.pos_x);
            let bx = by_index.get(b).map_or(0.0, |d| d.pos_x);
            ax.total_cmp(&bx)
        });
        for (i, lamp_idx) in lamp_indices.into_iter().enumerate() {
            if let Some(&key_idx) = layout_indices.get(i) {
                if key_idx < KEY_COUNT && !key_claimed[key_idx] {
                    assigned.insert(lamp_idx, LampTarget::Key(key_idx));
                    key_claimed[key_idx] = true;
                }
            }
        }
    }

    // 3. Control lamps Tier 2: Normalized physical Position nearest-neighbor fallback.
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for d in descriptors.iter().filter(|d| d.is_control) {
        if d.pos_x.is_finite() {
            min_x = min_x.min(d.pos_x);
            max_x = max_x.max(d.pos_x);
        }
        if d.pos_y.is_finite() {
            min_y = min_y.min(d.pos_y);
            max_y = max_y.max(d.pos_y);
        }
    }
    let span_x = (max_x - min_x).max(1e-5);
    let span_y = (max_y - min_y).max(1e-5);

    for d in descriptors.iter().filter(|d| d.is_control) {
        if assigned.contains_key(&d.index) {
            continue;
        }
        let nx = ((d.pos_x - min_x) / span_x).clamp(0.0, 1.0);
        let ny = ((d.pos_y - min_y) / span_y).clamp(0.0, 1.0);
        let mut best_key: Option<(usize, f32)> = None;
        for (k_idx, k_def) in KEYS.iter().enumerate() {
            if key_claimed[k_idx] {
                continue;
            }
            let (rx, ry, rw, rh) = k_def.ui_rect;
            let kx = ((rx + rw * 0.5) / UI_GRID_WIDTH).clamp(0.0, 1.0);
            let ky = ((ry + rh * 0.5) / UI_GRID_HEIGHT).clamp(0.0, 1.0);
            let dx = nx - kx;
            let dy = ny - ky;
            let dist_sq = dx * dx + dy * dy;
            if best_key.map_or(true, |(_, bd)| dist_sq < bd) {
                best_key = Some((k_idx, dist_sq));
            }
        }
        if let Some((k_idx, _)) = best_key {
            assigned.insert(d.index, LampTarget::Key(k_idx));
            key_claimed[k_idx] = true;
        } else {
            assigned.insert(d.index, LampTarget::Unmapped);
        }
    }

    let mut entries: Vec<(i32, LampTarget)> = descriptors
        .iter()
        .filter_map(|d| {
            let target = assigned.get(&d.index).copied().unwrap_or(LampTarget::Unmapped);
            if matches!(target, LampTarget::Unmapped) {
                None
            } else {
                Some((d.index, target))
            }
        })
        .collect();
    entries.sort_by_key(|(idx, _)| *idx);

    LampMapping { entries }
}

struct ExitFlagGuard(Arc<AtomicBool>);

impl Drop for ExitFlagGuard {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use crate::layout::{PRODUCT_ID, VENDOR_ID};
    use windows::core::Result as WinResult;
    use windows::Devices::Enumeration::DeviceInformation;
    use windows::Devices::Lights::{LampArray, LampPurposes};
    use windows::System::VirtualKey;
    use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
    use windows::UI::Color;

    struct RoInitGuard(bool);

    impl RoInitGuard {
        fn new() -> Self {
            let hr = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
            // S_OK or S_FALSE (already initialized) -> safe to balance with RoUninitialize.
            Self(hr.is_ok())
        }
    }

    impl Drop for RoInitGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe {
                    RoUninitialize();
                }
            }
        }
    }

    fn find_g316x_lamp_array() -> WinResult<Option<LampArray>> {
        let selector = LampArray::GetDeviceSelector()?;
        let devs = DeviceInformation::FindAllAsyncAqsFilter(&selector)?.join()?;
        let count = devs.Size()?;
        for i in 0..count {
            let info = devs.GetAt(i)?;
            let id = info.Id()?;
            let la = match LampArray::FromIdAsync(&id)?.join() {
                Ok(v) => v,
                Err(_) => continue,
            };
            if la.HardwareVendorId()? == VENDOR_ID && la.HardwareProductId()? == PRODUCT_ID {
                return Ok(Some(la));
            }
        }
        Ok(None)
    }

    fn build_mapping_for_device(la: &LampArray) -> WinResult<LampMapping> {
        let count = la.LampCount()?;
        let mut descriptors = Vec::with_capacity(count.max(0) as usize);
        for i in 0..count {
            let info = la.GetLampInfo(i)?;
            let pos = info.Position()?;
            let purp = info.Purposes()?;
            descriptors.push(LampDescriptor {
                index: i,
                pos_x: pos.X,
                pos_y: pos.Y,
                is_accent: (purp.0 & LampPurposes::Accent.0) != 0,
                is_control: (purp.0 & LampPurposes::Control.0) != 0,
            });
        }

        let mut vk_pairs: Vec<(i32, Vec<i32>)> = Vec::with_capacity(VK_TO_KEY_INDICES.len());
        if la.SupportsVirtualKeys()? {
            for &(vk, _) in VK_TO_KEY_INDICES {
                if let Ok(arr) = la.GetIndicesForKey(VirtualKey(vk)) {
                    let indices: Vec<i32> = arr.iter().copied().collect();
                    if !indices.is_empty() {
                        vk_pairs.push((vk, indices));
                    }
                }
            }
        }

        Ok(build_lamp_mapping(&descriptors, &vk_pairs))
    }

    fn resolve_target_color(
        target: LampTarget,
        curr_keys: &[LedColorUpdate],
        curr_bar: &[LedColorUpdate],
    ) -> Color {
        let (r, g, b) = match target {
            LampTarget::Key(idx) => curr_keys.get(idx).map_or((0, 0, 0), |u| (u.r, u.g, u.b)),
            LampTarget::LightBar(idx) => curr_bar.get(idx).map_or((0, 0, 0), |u| (u.r, u.g, u.b)),
            LampTarget::Unmapped => (0, 0, 0),
        };
        Color { A: 255, R: r, G: g, B: b }
    }

    pub fn run_lamp_array_thread(
        state: Arc<Mutex<KeyboardState>>,
        running: Arc<AtomicBool>,
        exited: Arc<AtomicBool>,
        signal: Arc<RenderSignal>,
        telemetry: Arc<RenderTelemetry>,
    ) {
        let _exit_guard = ExitFlagGuard(exited);
        let _ro = RoInitGuard::new();
        logger::info(
            "LAMPARRAY",
            "Thread Windows LampArray avviato (Dynamic Lighting).",
        );

        let mut lamp_array: Option<LampArray> = None;
        let mut mapping: Option<LampMapping> = None;
        let mut indices: Vec<i32> = Vec::with_capacity(128);
        let mut colors_buf: Vec<Color> = Vec::with_capacity(128);
        let mut prev_colors: Vec<Color> = Vec::with_capacity(128);
        let mut curr_keys: Vec<LedColorUpdate> = Vec::with_capacity(KEY_COUNT);
        let mut curr_bar: Vec<LedColorUpdate> = Vec::with_capacity(LIGHT_BAR_COUNT);
        let mut pressed_buf: Vec<usize> = Vec::with_capacity(32);
        let mut key_listener: Option<GlobalKeyListener> = None;

        let mut min_interval = Duration::from_millis(34);
        let mut retry_after: Option<Instant> = None;
        let mut last_tick = Instant::now();
        let mut next_frame = Instant::now();
        let mut is_afk = false;
        let mut was_active_dynamic = false;
        let mut needs_full_sync = true;
        let mut last_pushed_revision: Option<u64> = None;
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
                let active_dynamic =
                    guard.has_any_continuous_effect() || guard.has_active_ripples();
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
                logger::info("LAMPARRAY", "Riconnessione manuale LampArray richiesta.");
                lamp_array = None;
                mapping = None;
                prev_colors.clear();
                retry_after = None;
                needs_full_sync = true;
            }

            if !is_afk && should_be_afk {
                logger::info("LAMPARRAY", "AFK attivo: rilascio temporaneo LampArray.");
                if let Some(la) = lamp_array.as_ref() {
                    let _ = la.SetIsEnabled(false);
                }
                is_afk = true;
                needs_full_sync = true;
                prev_colors.clear();
            } else if is_afk && !should_be_afk {
                logger::info("LAMPARRAY", "Risveglio da AFK: ripresa LampArray.");
                if let Some(la) = lamp_array.as_ref() {
                    let _ = la.SetIsEnabled(true);
                }
                is_afk = false;
                needs_full_sync = true;
                prev_colors.clear();
            }

            // Discover / reconnect device when missing.
            let can_retry = retry_after.map_or(true, |t| Instant::now() >= t);
            if lamp_array.is_none() && can_retry {
                match find_g316x_lamp_array() {
                    Ok(Some(la)) => {
                        let connected = la.IsConnected().unwrap_or(false);
                        let available = la.IsAvailable().unwrap_or(false);
                        if !connected {
                            retry_after = Some(Instant::now() + RECONNECT_RETRY_INTERVAL);
                            let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
                            guard.set_connection_status(
                                false,
                                "G316 X 98 LampArray disconnessa".to_string(),
                                None,
                            );
                            guard.set_lamparray_unavailable(false);
                        } else if !available {
                            retry_after = Some(Instant::now() + UNAVAILABLE_POLL_INTERVAL);
                            let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
                            guard.set_connection_status(
                                false,
                                "Dynamic Lighting non disponibile — abilitalo in Impostazioni Windows"
                                    .to_string(),
                                Some(
                                    "Windows LampArray rilevato (125 LED) ma IsAvailable=false."
                                        .to_string(),
                                ),
                            );
                            guard.set_lamparray_unavailable(true);
                        } else {
                            match build_mapping_for_device(&la) {
                                Ok(map) => {
                                    let _ = la.SetIsEnabled(true);
                                    if let Ok(ts) = la.MinUpdateInterval() {
                                        let ms = (ts.Duration / 10_000).max(16) as u64;
                                        min_interval = Duration::from_millis(ms);
                                        let target_fps = (1000.0 / ms as f32).round().max(1.0) as u32;
                                        telemetry.set_target_fps(target_fps);
                                    }
                                    indices.clear();
                                    colors_buf.clear();
                                    prev_colors.clear();
                                    for &(idx, _) in &map.entries {
                                        indices.push(idx);
                                    }
                                    let mapped_count = map.entries.len();
                                    logger::info(
                                        "LAMPARRAY",
                                        &format!(
                                            "LampArray connesso: {mapped_count} LED mappati, min_interval={} ms",
                                            min_interval.as_millis()
                                        ),
                                    );
                                    lamp_array = Some(la);
                                    mapping = Some(map);
                                    retry_after = None;
                                    needs_full_sync = true;
                                    let mut guard =
                                        state.lock().unwrap_or_else(|p| p.into_inner());
                                    guard.set_connection_status(
                                        true,
                                        format!("Connessa (Windows LampArray · {mapped_count} LED)"),
                                        None,
                                    );
                                    guard.set_conflict_warning(None);
                                    guard.set_lamparray_unavailable(false);
                                }
                                Err(err) => {
                                    retry_after = Some(Instant::now() + RECONNECT_RETRY_INTERVAL);
                                    logger::warn(
                                        "LAMPARRAY",
                                        &format!("Errore mapping LampArray: {err}"),
                                    );
                                }
                            }
                        }
                    }
                    Ok(None) => {
                        retry_after = Some(Instant::now() + RECONNECT_RETRY_INTERVAL);
                        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
                        guard.set_connection_status(
                            false,
                            "In attesa di Windows LampArray (G316 X 98)".to_string(),
                            Some("Dispositivo LampArray 046D:C36B non trovato.".to_string()),
                        );
                        guard.set_lamparray_unavailable(true);
                    }
                    Err(err) => {
                        retry_after = Some(Instant::now() + RECONNECT_RETRY_INTERVAL);
                        logger::warn("LAMPARRAY", &format!("Errore enumerazione LampArray: {err}"));
                        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
                        guard.set_connection_status(
                            false,
                            "Errore enumerazione Windows LampArray".to_string(),
                            Some(err.to_string()),
                        );
                        guard.set_lamparray_unavailable(true);
                    }
                }
            }

            // Push frame if active and changed.
            if let (Some(la), Some(map)) = (lamp_array.as_ref(), mapping.as_ref()) {
                let still_ok = la.IsConnected().unwrap_or(false) && la.IsAvailable().unwrap_or(false);
                if !still_ok {
                    logger::warn(
                        "LAMPARRAY",
                        "LampArray non piu' disponibile o disconnesso; riconnessione tra 500 ms.",
                    );
                    let unavailable = la.IsConnected().unwrap_or(false);
                    lamp_array = None;
                    mapping = None;
                    prev_colors.clear();
                    retry_after = Some(Instant::now() + UNAVAILABLE_POLL_INTERVAL);
                    let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
                    guard.set_connection_status(
                        false,
                        if unavailable {
                            "Dynamic Lighting non disponibile — abilitalo in Impostazioni Windows"
                                .to_string()
                        } else {
                            "G316 X 98 LampArray disconnessa".to_string()
                        },
                        None,
                    );
                    guard.set_lamparray_unavailable(unavailable);
                } else if !is_afk && snapshot_taken {
                    colors_buf.clear();
                    for &(_, target) in &map.entries {
                        colors_buf.push(resolve_target_color(target, &curr_keys, &curr_bar));
                    }
                    let dirty = needs_full_sync || colors_buf != prev_colors;
                    if dirty {
                        match la.SetColorsForIndices(&colors_buf, &indices) {
                            Ok(()) => {
                                prev_colors.clear();
                                prev_colors.extend_from_slice(&colors_buf);
                                needs_full_sync = false;
                                last_pushed_revision = Some(config_revision);
                                fps_window_frames = fps_window_frames.saturating_add(1);
                                let win_secs = fps_window_start.elapsed().as_secs_f32();
                                if win_secs >= 0.5 {
                                    last_actual_fps = fps_window_frames as f32 / win_secs;
                                    fps_window_start = Instant::now();
                                    fps_window_frames = 0;
                                }
                                telemetry.record_frame(last_actual_fps);
                            }
                            Err(err) => {
                                logger::warn(
                                    "LAMPARRAY",
                                    &format!("SetColorsForIndices fallito: {err}"),
                                );
                                lamp_array = None;
                                mapping = None;
                                prev_colors.clear();
                                retry_after = Some(Instant::now() + RECONNECT_RETRY_INTERVAL);
                            }
                        }
                    } else {
                        needs_full_sync = false;
                        last_pushed_revision = Some(config_revision);
                    }
                }
            }

            if reconnect_requested || !pressed_buf.is_empty() {
                next_frame = tick_start;
            }

            if is_afk {
                signal.wait_timeout_since(seen_seq, AFK_POLL_INTERVAL);
                next_frame = Instant::now();
            } else if lamp_array.is_none() {
                signal.wait_timeout_since(seen_seq, UNAVAILABLE_POLL_INTERVAL);
                next_frame = Instant::now();
            } else if active_dynamic {
                next_frame += min_interval;
                let now = Instant::now();
                if next_frame < now {
                    next_frame = now;
                }
                let remaining = next_frame.saturating_duration_since(now);
                if !remaining.is_zero() {
                    let new_seq = signal.wait_timeout_since(seen_seq, remaining);
                    if new_seq != seen_seq {
                        next_frame = Instant::now();
                    }
                }
            } else {
                signal.wait_timeout_since(seen_seq, STATIC_IDLE_POLL_INTERVAL);
                next_frame = Instant::now();
            }
        }

        if let Some(mut listener) = key_listener.take() {
            listener.shutdown();
        }
        if let Some(la) = lamp_array.as_ref() {
            let _ = la.SetIsEnabled(false);
        }
        logger::info("LAMPARRAY", "Thread Windows LampArray terminato.");
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    pub fn run_lamp_array_thread(
        state: Arc<Mutex<KeyboardState>>,
        _running: Arc<AtomicBool>,
        exited: Arc<AtomicBool>,
        _signal: Arc<RenderSignal>,
        _telemetry: Arc<RenderTelemetry>,
    ) {
        let _exit_guard = ExitFlagGuard(exited);
        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
        guard.set_connection_status(
            false,
            "Windows LampArray non supportato su questo OS".to_string(),
            None,
        );
        guard.set_lamparray_unavailable(true);
    }
}

pub struct LampArrayService {
    running: Arc<AtomicBool>,
    exited: Arc<AtomicBool>,
    signal: Arc<RenderSignal>,
    handle: Option<JoinHandle<()>>,
}

impl LampArrayService {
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
            .name("g316x-lamparray".to_string())
            .spawn(move || {
                platform::run_lamp_array_thread(
                    t_state,
                    t_running,
                    t_exited,
                    t_signal,
                    t_telemetry,
                );
            }) {
            Ok(h) => Some(h),
            Err(err) => {
                running.store(false, Ordering::Release);
                exited.store(true, Ordering::Release);
                logger::error(
                    "LAMPARRAY",
                    &format!("Impossibile avviare thread g316x-lamparray: {err}"),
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
                logger::warn("LAMPARRAY", "Timeout join thread g316x-lamparray; detach.");
                drop(handle);
            }
        }
    }
}

impl Drop for LampArrayService {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find_target(map: &LampMapping, lamp_idx: i32) -> Option<LampTarget> {
        map.entries
            .iter()
            .find(|(idx, _)| *idx == lamp_idx)
            .map(|(_, t)| *t)
    }

    #[test]
    fn test_accent_lamps_sorted_by_x_position() {
        let mut descs = Vec::new();
        // Push 30 accent lamps in reverse X order to prove sorting doesn't rely on index order.
        for i in 0..30 {
            let x = 0.356 - (i as f32) * 0.011;
            descs.push(LampDescriptor {
                index: 95 + i,
                pos_x: x,
                pos_y: 0.054,
                is_accent: true,
                is_control: false,
            });
        }
        let map = build_lamp_mapping(&descs, &[]);
        assert_eq!(map.entries.len(), 30);
        // Lamp 124 has smallest X -> zone 0; lamp 95 has largest X -> zone 29.
        assert_eq!(find_target(&map, 124), Some(LampTarget::LightBar(0)));
        assert_eq!(find_target(&map, 95), Some(LampTarget::LightBar(29)));
    }

    #[test]
    fn test_control_ansi_95_missing_iso_does_not_shift_modifiers_and_disambiguates_dual_vks() {
        let mut descs = Vec::new();
        // Create 95 Control lamps matching KEYS skipping indices 87 (ISO) and 88 (Turkish).
        let mut lamp_idx = 0i32;
        let mut vk_map: Vec<(i32, Vec<i32>)> = Vec::new();
        for (k_idx, k_def) in KEYS.iter().enumerate() {
            if k_idx == 87 || k_idx == 88 {
                continue;
            }
            let (rx, ry, rw, rh) = k_def.ui_rect;
            descs.push(LampDescriptor {
                index: lamp_idx,
                pos_x: (rx + rw * 0.5) * 0.016,
                pos_y: (ry + rh * 0.5) * 0.016 + 0.04,
                is_accent: false,
                is_control: true,
            });
            for &(vk, targets) in VK_TO_KEY_INDICES {
                if targets.contains(&k_idx) {
                    if let Some((_, list)) = vk_map.iter_mut().find(|(v, _)| *v == vk) {
                        list.push(lamp_idx);
                    } else {
                        vk_map.push((vk, vec![lamp_idx]));
                    }
                }
            }
            lamp_idx += 1;
        }
        assert_eq!(descs.len(), 95);

        let map = build_lamp_mapping(&descs, &vk_map);
        assert_eq!(map.entries.len(), 95);

        // Dual VKs: Enter (36) vs Numpad Enter (75), Delete (65) vs Numpad Decimal (86)
        assert_eq!(find_target(&map, 36), Some(LampTarget::Key(36)));
        assert_eq!(find_target(&map, 75), Some(LampTarget::Key(75)));
        assert_eq!(find_target(&map, 65), Some(LampTarget::Key(65)));
        assert_eq!(find_target(&map, 86), Some(LampTarget::Key(86))); // before skipped ISO/TR keys 87..88

        // Modifiers (lamp indices 87..=93) must map to KEYS[89..=95], NOT shifted!
        assert_eq!(find_target(&map, 87), Some(LampTarget::Key(89))); // LCtrl
        assert_eq!(find_target(&map, 88), Some(LampTarget::Key(90))); // LShift
        assert_eq!(find_target(&map, 94), Some(LampTarget::Key(96))); // Fn via nearest-neighbor fallback
    }

    #[test]
    fn test_edge_cases_do_not_panic() {
        let empty = build_lamp_mapping(&[], &[]);
        assert!(empty.entries.is_empty());

        let partial: Vec<LampDescriptor> = (0..29)
            .map(|i| LampDescriptor {
                index: i,
                pos_x: i as f32 * 0.01,
                pos_y: 0.05,
                is_accent: true,
                is_control: false,
            })
            .collect();
        let map = build_lamp_mapping(&partial, &[]);
        assert_eq!(map.entries.len(), 29);
        assert!(map
            .entries
            .iter()
            .all(|(_, t)| matches!(t, LampTarget::LightBar(z) if *z < LIGHT_BAR_COUNT)));
    }
}
