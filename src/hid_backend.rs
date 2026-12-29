use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use hidapi::{HidApi, HidDevice};

use crate::backend::RenderTelemetry;
use crate::effects::reactive_ripple::GlobalKeyListener;
use crate::layout::{
    HID_INTERFACE, HID_USAGE_LONG, HID_USAGE_PAGE, HID_USAGE_SHORT, KEY_COUNT, LIGHT_BAR_COUNT,
    PRODUCT_ID, VENDOR_ID,
};
use crate::logger;
use crate::state::{KeyboardState, LedColorUpdate, RenderSignal, MIN_AFK_TIMEOUT_SECS};
use crate::win_platform;

const STATIC_IDLE_POLL_INTERVAL: Duration = Duration::from_millis(250);
const TARGET_DYNAMIC_INTERVAL: Duration = Duration::from_micros(16_667);
// Safe 40 Hz ceiling so the G316 X 98 MCU reliably latches every 0x08 0x7D commit
// on sparse fixed-group updates (60 Hz / 16 ms causes Starlight & Ripple to drop).
const MIN_USB_FRAME_INTERVAL: Duration = Duration::from_millis(25);
const DATA_PACKET_INTERVAL: Duration = Duration::from_micros(1000);
const COMMIT_SETTLE_DELAY: Duration = Duration::from_millis(2);
const SPIN_THRESHOLD: Duration = Duration::from_millis(2);
const MAX_FRAME_DT_SECS: f32 = 0.5;
const AFK_POLL_INTERVAL: Duration = Duration::from_millis(50);
const RECONNECT_FAST_INTERVAL: Duration = Duration::from_secs(1);
const RECONNECT_MAX_INTERVAL: Duration = Duration::from_secs(2);
const RECONNECT_POLL_STEP: Duration = Duration::from_millis(100);
const HANDSHAKE_STEP_DELAY: Duration = Duration::from_millis(25);
const HANDSHAKE_READ_TIMEOUT_MS: i32 = 25;
const HANDSHAKE_FINAL_DELAY: Duration = Duration::from_millis(100);
const WAKE_SETTLE_DELAY: Duration = Duration::from_millis(50);
const RELEASE_SETTLE_DELAY: Duration = Duration::from_millis(50);
const MAX_DRAIN_READS: usize = 8;
const MAX_COMMIT_DRAIN_READS: usize = 64;
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(2);
const SLOW_IO_THRESHOLD: Duration = Duration::from_millis(50);
const SLOW_FRAME_THRESHOLD: Duration = Duration::from_millis(150);
const SLOW_LOCK_THRESHOLD: Duration = Duration::from_millis(10);
const SHUTDOWN_JOIN_TIMEOUT: Duration = Duration::from_millis(3000);
const SHUTDOWN_POLL_STEP: Duration = Duration::from_millis(20);
const VHF_LAMPARRAY_USAGE_PAGE: u16 = 0x0059;
const DISABLED_AFK_FIRMWARE_IDLE_SECS: u16 = 300;
const DEFAULT_ONBOARD_IDLE_SECS: u16 = 60;
const DEFAULT_ONBOARD_SLEEP_SECS: u16 = 300;
const AFK_FIRMWARE_IDLE_SECS: u16 = 0;
const AFK_FIRMWARE_SLEEP_SECS: u16 = 90;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HidPacket {
    Short([u8; 7]),
    Long([u8; 20]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandshakeStep {
    pub label: &'static str,
    pub packet: HidPacket,
}

/// Builds the `RGB_EFFECTS` (`0x8071`) fn 7 (`0x7D`) power/idle timer packet.
///
/// Matches `Logitech_G316_X_98.js`:
/// - `idle_secs = 60, sleep_secs = 300` -> `RGB HANDSHAKE 4` (`00 3c 01 2c`)
/// - `idle_secs = 0, sleep_secs = 90`   -> `RGB HANDSHAKE 5` (`00 00 00 5a`)
pub fn build_power_config_packet(idle_secs: u16, sleep_secs: u16) -> [u8; 20] {
    let mut pkt = [0u8; 20];
    pkt[0] = 0x11;
    pkt[1] = 0xFF;
    pkt[2] = 0x07;
    pkt[3] = 0x7D;
    pkt[4] = 0x01;
    pkt[5] = 0x00;
    pkt[6] = 0x00;
    pkt[7] = (idle_secs >> 8) as u8;
    pkt[8] = (idle_secs & 0xFF) as u8;
    pkt[9] = (sleep_secs >> 8) as u8;
    pkt[10] = (sleep_secs & 0xFF) as u8;
    pkt[11] = 0x00;
    pkt
}

fn effective_firmware_idle_secs(afk_enabled: bool, afk_timeout_secs: u16) -> u16 {
    if afk_enabled {
        afk_timeout_secs.max(MIN_AFK_TIMEOUT_SECS)
    } else {
        DISABLED_AFK_FIRMWARE_IDLE_SECS
    }
}

fn active_sleep_secs(idle_secs: u16) -> u16 {
    idle_secs.saturating_mul(5).max(DEFAULT_ONBOARD_SLEEP_SECS)
}

/// Builds the active-mode HID++ 2.0 RGB initialization sequence.
///
/// Deliberately omits the JS plugin's `Handshake 5` (`idle_secs = 0`), which
/// overwrote `Handshake 4` (`idle_secs = 60`) and caused the dot-matrix display
/// to snap back to the idle smiley immediately after every key press.
pub fn build_active_handshake_sequence(afk_timeout_secs: u16) -> Vec<HandshakeStep> {
    let idle = afk_timeout_secs.max(MIN_AFK_TIMEOUT_SECS);
    let sleep = active_sleep_secs(idle);
    vec![
        HandshakeStep {
            label: "RGB HANDSHAKE 1",
            packet: HidPacket::Short([0x10, 0xFF, 0x07, 0x3D, 0x00, 0x00, 0x20]),
        },
        HandshakeStep {
            label: "RGB HANDSHAKE 2",
            packet: HidPacket::Short([0x10, 0xFF, 0x07, 0x5D, 0x00, 0x00, 0x00]),
        },
        HandshakeStep {
            label: "RGB HANDSHAKE 3",
            packet: HidPacket::Short([0x10, 0xFF, 0x07, 0x5D, 0x01, 0x03, 0x07]),
        },
        HandshakeStep {
            label: "RGB HANDSHAKE 4 (ACTIVE TIMERS)",
            packet: HidPacket::Long(build_power_config_packet(idle, sleep)),
        },
        HandshakeStep {
            label: "RGB HANDSHAKE 6",
            packet: HidPacket::Short([0x10, 0xFF, 0x07, 0x5D, 0x01, 0x03, 0x05]),
        },
        HandshakeStep {
            label: "RGB HANDSHAKE 7",
            packet: HidPacket::Short([0x10, 0xFF, 0x07, 0x3D, 0x00, 0x00, 0x01]),
        },
    ]
}

/// Restores active idle/sleep timers and software RGB ownership when waking from AFK
/// or when the user changes the AFK timeout setting.
pub fn build_wake_sequence(afk_timeout_secs: u16) -> Vec<HandshakeStep> {
    let idle = afk_timeout_secs.max(MIN_AFK_TIMEOUT_SECS);
    let sleep = active_sleep_secs(idle);
    vec![
        HandshakeStep {
            label: "WAKE UNLOCK",
            packet: HidPacket::Short([0x10, 0xFF, 0x07, 0x5D, 0x01, 0x03, 0x07]),
        },
        HandshakeStep {
            label: "WAKE ACTIVE TIMERS",
            packet: HidPacket::Long(build_power_config_packet(idle, sleep)),
        },
        HandshakeStep {
            label: "WAKE SW MODE",
            packet: HidPacket::Short([0x10, 0xFF, 0x07, 0x5D, 0x01, 0x03, 0x05]),
        },
        HandshakeStep {
            label: "WAKE COMMIT",
            packet: HidPacket::Short([0x10, 0xFF, 0x07, 0x3D, 0x00, 0x00, 0x01]),
        },
    ]
}

/// Lets the firmware enter its native idle animation/power-saving state on AFK.
pub fn build_afk_sequence() -> Vec<HandshakeStep> {
    vec![
        HandshakeStep {
            label: "AFK CONFIG UNLOCK",
            packet: HidPacket::Short([0x10, 0xFF, 0x07, 0x5D, 0x01, 0x03, 0x07]),
        },
        HandshakeStep {
            label: "AFK IDLE TIMERS (HANDSHAKE 5)",
            packet: HidPacket::Long(build_power_config_packet(
                AFK_FIRMWARE_IDLE_SECS,
                AFK_FIRMWARE_SLEEP_SECS,
            )),
        },
        HandshakeStep {
            label: "AFK RELEASE TO ONBOARD IDLE",
            packet: HidPacket::Short([0x10, 0xFF, 0x07, 0x3D, 0x00, 0x00, 0x20]),
        },
        HandshakeStep {
            label: "AFK SW CONTROL IDLE",
            packet: HidPacket::Short([0x10, 0xFF, 0x07, 0x5D, 0x00, 0x00, 0x00]),
        },
    ]
}

/// Explicitly restores default timers and releases HID++ software RGB control
/// so the firmware and Logitech G HUB can immediately take over on exit.
pub fn build_release_sequence() -> Vec<HandshakeStep> {
    vec![
        HandshakeStep {
            label: "RELEASE 1 (UNLOCK TIMERS)",
            packet: HidPacket::Short([0x10, 0xFF, 0x07, 0x5D, 0x01, 0x03, 0x07]),
        },
        HandshakeStep {
            label: "RELEASE 2 (RESTORE DEFAULT 60s/300s TIMERS)",
            packet: HidPacket::Long(build_power_config_packet(
                DEFAULT_ONBOARD_IDLE_SECS,
                DEFAULT_ONBOARD_SLEEP_SECS,
            )),
        },
        HandshakeStep {
            label: "RELEASE 3 (RESET ONBOARD MODE)",
            packet: HidPacket::Short([0x10, 0xFF, 0x07, 0x3D, 0x00, 0x00, 0x20]),
        },
        HandshakeStep {
            label: "RELEASE 4 (RELEASE SW LOCK)",
            packet: HidPacket::Short([0x10, 0xFF, 0x07, 0x5D, 0x00, 0x00, 0x00]),
        },
    ]
}

/// Computes the delta of LEDs whose color or ID changed compared to `prev`.
pub fn compute_led_diff(
    prev: &[LedColorUpdate],
    curr: &[LedColorUpdate],
    out: &mut Vec<LedColorUpdate>,
) {
    out.clear();
    for (i, item) in curr.iter().enumerate() {
        if prev.get(i) != Some(item) {
            out.push(*item);
        }
    }
}

#[cfg(windows)]
#[link(name = "winmm")]
extern "system" {
    fn timeBeginPeriod(uPeriod: u32) -> u32;
    fn timeEndPeriod(uPeriod: u32) -> u32;
}

/// RAII guard requesting 1 ms multimedia timer resolution on Windows so short
/// condvar/sleep waits in the frame pacer do not quantize to ~15.6 ms.
struct HighResTimerGuard(bool);

impl HighResTimerGuard {
    fn new() -> Self {
        #[cfg(windows)]
        {
            let active = unsafe { timeBeginPeriod(1) == 0 };
            if active {
                logger::info("HID", "Timer di sistema Windows impostato a 1 ms (timeBeginPeriod).");
            } else {
                logger::warn("HID", "timeBeginPeriod(1) non riuscito: risoluzione timer predefinita.");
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
            logger::info("HID", "Timer di sistema Windows ripristinato (timeEndPeriod).");
        }
    }
}

fn pace_until(deadline: Instant) {
    const FINE_SPIN_THRESHOLD: Duration = Duration::from_micros(350);
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let remaining = deadline.saturating_duration_since(now);
        if remaining > FINE_SPIN_THRESHOLD {
            thread::sleep(remaining - FINE_SPIN_THRESHOLD);
        } else {
            std::hint::spin_loop();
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

fn hid_debug_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var("G316X_HID_DEBUG")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
    })
}

fn is_special_single_led(id: u8) -> bool {
    matches!(id, 0x61 | 0x65 | 0x68)
}

fn append_per_key_packets(updates: &[LedColorUpdate], out: &mut Vec<[u8; 20]>) {
    let zero = LedColorUpdate {
        id: 0,
        r: 0,
        g: 0,
        b: 0,
    };

    // Pass 1 — Bank A: main keys (id <= 0x60), packed in groups of 3.
    let mut buf = [zero; 3];
    let mut count = 0usize;
    for &u in updates {
        if u.id <= 0x60 {
            buf[count] = u;
            count += 1;
            if count == 3 {
                out.push(pack_led_group(&buf));
                count = 0;
            }
        }
    }
    if count > 0 {
        out.push(pack_led_group(&buf[..count]));
    }

    // Pass 2 — Bank B: special single-LED group (0x61, 0x65, 0x68).
    for &u in updates {
        if is_special_single_led(u.id) {
            let mut pkt = [0u8; 20];
            pkt[0] = 0x11;
            pkt[1] = 0xFF;
            pkt[2] = 0x08;
            pkt[3] = 0x1D;
            pkt[4] = u.id;
            pkt[5] = u.r;
            pkt[6] = u.g;
            pkt[7] = u.b;
            pkt[8] = 0xFF;
            out.push(pkt);
        }
    }

    // Pass 3 — Bank C: modifiers (id >= 0x69), packed in groups of 3 strictly within Bank C.
    count = 0;
    for &u in updates {
        if u.id >= 0x69 {
            buf[count] = u;
            count += 1;
            if count == 3 {
                out.push(pack_led_group(&buf));
                count = 0;
            }
        }
    }
    if count > 0 {
        out.push(pack_led_group(&buf[..count]));
    }
}

fn append_light_bar_packets(updates: &[LedColorUpdate], out: &mut Vec<[u8; 20]>) {
    for chunk in updates.chunks(3) {
        out.push(pack_led_group(chunk));
    }
}

/// Builds the ordered 20-byte HID++ 2.0 packets by walking the original
/// key and light-bar arrays in **exact fixed groups of 3** (matching
/// `Logitech_G316_X_98.js` verbatim), never shifting group boundaries.
///
/// - For each fixed group `offset..min(offset+3, len)`:
///   - Skips the group if `!send_full` and every LED matches `prev`.
///   - If the key group contains any special single-LED (`0x61`, `0x65`, `0x68`),
///     emits each LED in that group as its own single-LED packet.
///   - Otherwise emits `pack_led_group(chunk)` with the exact original triplet.
/// - Appends a single commit packet at the end if any data packet was emitted.
pub fn build_fixed_group_frame_packets_into(
    prev_keys: &[LedColorUpdate],
    curr_keys: &[LedColorUpdate],
    prev_bar: &[LedColorUpdate],
    curr_bar: &[LedColorUpdate],
    send_full: bool,
    out: &mut Vec<[u8; 20]>,
) {
    out.clear();

    let mut offset = 0usize;
    while offset < curr_keys.len() {
        let end = (offset + 3).min(curr_keys.len());
        let chunk = &curr_keys[offset..end];
        let dirty = send_full
            || chunk
                .iter()
                .enumerate()
                .any(|(j, u)| prev_keys.get(offset + j) != Some(u));

        if dirty {
            if chunk.iter().any(|u| is_special_single_led(u.id)) {
                // Keep all 3 single-LED packets of the [0x61, 0x65, 0x68] special group
                // intact verbatim per Logitech_G316_X_98.js.
                for &u in chunk {
                    let mut pkt = [0u8; 20];
                    pkt[0] = 0x11;
                    pkt[1] = 0xFF;
                    pkt[2] = 0x08;
                    pkt[3] = 0x1D;
                    pkt[4] = u.id;
                    pkt[5] = u.r;
                    pkt[6] = u.g;
                    pkt[7] = u.b;
                    pkt[8] = 0xFF;
                    out.push(pkt);
                }
            } else {
                out.push(pack_led_group(chunk));
            }
        }
        offset = end;
    }

    let mut bar_offset = 0usize;
    while bar_offset < curr_bar.len() {
        let end = (bar_offset + 3).min(curr_bar.len());
        let chunk = &curr_bar[bar_offset..end];
        let dirty = send_full
            || chunk
                .iter()
                .enumerate()
                .any(|(j, u)| prev_bar.get(bar_offset + j) != Some(u));

        if dirty {
            out.push(pack_led_group(chunk));
        }
        bar_offset = end;
    }

    if !out.is_empty() {
        out.push(build_commit_packet());
    }
}

/// Builds the ordered 20-byte HID++ 2.0 packets for both per-key LEDs and the
/// 30-zone light bar, followed by a single commit packet at the end.
///
/// If both slices are empty, `out` is cleared and 0 packets are emitted.
/// Special single-LED framing for `0x65` and `0x68` is preserved.
pub fn build_combined_frame_packets_into(
    key_updates: &[LedColorUpdate],
    bar_updates: &[LedColorUpdate],
    out: &mut Vec<[u8; 20]>,
) {
    out.clear();
    if key_updates.is_empty() && bar_updates.is_empty() {
        return;
    }

    if !key_updates.is_empty() {
        append_per_key_packets(key_updates, out);
    }
    if !bar_updates.is_empty() {
        append_light_bar_packets(bar_updates, out);
    }
    out.push(build_commit_packet());
}

/// Builds the ordered 20-byte HID++ 2.0 packets for the per-key frame plus the commit packet
/// into the caller's pre-allocated buffer.
///
/// If `updates` is empty, `out` is cleared and no packets (including commit) are emitted.
/// Original groups of 3 are preserved. Any group containing `0x65` or `0x68` is split into
/// individual single-LED packets with the `[0xFF, 0x00, 0x00, 0x00]` terminator at index 8.
pub fn build_per_key_packets_into(updates: &[LedColorUpdate], out: &mut Vec<[u8; 20]>) {
    out.clear();
    if updates.is_empty() {
        return;
    }

    append_per_key_packets(updates, out);
    out.push(build_commit_packet());
}

/// Builds the ordered 20-byte HID++ 2.0 packets for the per-key frame plus the commit packet.
///
/// Original groups of 3 are preserved. Any group containing `0x65` or `0x68` is split into
/// individual single-LED packets with the `[0xFF, 0x00, 0x00, 0x00]` terminator at index 8.
pub fn build_per_key_packets(updates: &[LedColorUpdate]) -> Vec<[u8; 20]> {
    let mut packets = Vec::with_capacity(updates.len() / 3 + 4);
    build_per_key_packets_into(updates, &mut packets);
    packets
}

/// Builds the ordered 20-byte HID++ 2.0 packets for the 30-zone light bar plus the commit packet
/// into the caller's pre-allocated buffer.
///
/// If `updates` is empty, `out` is cleared and no packets (including commit) are emitted.
pub fn build_light_bar_packets_into(updates: &[LedColorUpdate], out: &mut Vec<[u8; 20]>) {
    out.clear();
    if updates.is_empty() {
        return;
    }

    append_light_bar_packets(updates, out);
    out.push(build_commit_packet());
}

/// Builds the ordered 20-byte HID++ 2.0 packets for the 30-zone light bar plus the commit packet.
pub fn build_light_bar_packets(updates: &[LedColorUpdate]) -> Vec<[u8; 20]> {
    let mut packets = Vec::with_capacity(updates.len() / 3 + 2);
    build_light_bar_packets_into(updates, &mut packets);
    packets
}

fn pack_led_group(chunk: &[LedColorUpdate]) -> [u8; 20] {
    let mut pkt = [0u8; 20];
    pkt[0] = 0x11;
    pkt[1] = 0xFF;
    pkt[2] = 0x08;
    pkt[3] = 0x1D;

    for (j, u) in chunk.iter().enumerate() {
        let base = 4 + j * 4;
        pkt[base] = u.id;
        pkt[base + 1] = u.r;
        pkt[base + 2] = u.g;
        pkt[base + 3] = u.b;
    }

    let end_base = 4 + chunk.len() * 4;
    pkt[end_base] = 0xFF;
    pkt
}

fn build_commit_packet() -> [u8; 20] {
    let mut commit = [0u8; 20];
    commit[0] = 0x11;
    commit[1] = 0xFF;
    commit[2] = 0x08;
    commit[3] = 0x7D;
    commit
}

struct HidEndpoints {
    short_ep: HidDevice,
    long_ep: HidDevice,
}

fn elapsed_ms(dur: Duration) -> f64 {
    dur.as_secs_f64() * 1000.0
}

fn ensure_hid_api(hid_api: &mut Option<HidApi>) -> Result<&mut HidApi, String> {
    if hid_api.is_none() {
        logger::info(
            "HID",
            "Inizializzazione HidApi::new() (singola istanza riusabile)...",
        );
        let api_start = Instant::now();
        let created = HidApi::new().map_err(|err| {
            let msg = format!("Errore inizializzazione libreria HID: {err}");
            logger::error(
                "HID",
                &format!("{msg} (dopo {:.2} ms)", elapsed_ms(api_start.elapsed())),
            );
            msg
        })?;
        logger::info(
            "HID",
            &format!(
                "HidApi::new() completato in {:.2} ms",
                elapsed_ms(api_start.elapsed())
            ),
        );
        *hid_api = Some(created);
    }

    hid_api
        .as_mut()
        .ok_or_else(|| "Errore interno: istanza HidApi non inizializzata".to_string())
}

fn open_pair(
    api: &HidApi,
    short_path: &CString,
    long_path: &CString,
    mode_label: &str,
) -> Result<HidEndpoints, String> {
    logger::info(
        "HID",
        &format!(
            "Apertura endpoint short ({mode_label}, usage 0x{HID_USAGE_SHORT:04X}) path='{}'...",
            short_path.to_string_lossy()
        ),
    );
    let sp_start = Instant::now();
    let short_ep = api.open_path(short_path).map_err(|err| {
        let msg = format!(
            "Impossibile aprire endpoint HID++ corto (usage 0x{HID_USAGE_SHORT:04X}). \
             Chiudere Logitech G HUB o SignalRGB se in esecuzione. Dettagli: {err}"
        );
        logger::error(
            "HID",
            &format!(
                "open_path(short, {mode_label}) FALLITO dopo {:.2} ms: {err}",
                elapsed_ms(sp_start.elapsed())
            ),
        );
        msg
    })?;
    logger::info(
        "HID",
        &format!(
            "open_path(short, {mode_label}) OK in {:.2} ms",
            elapsed_ms(sp_start.elapsed())
        ),
    );

    logger::info(
        "HID",
        &format!(
            "Apertura endpoint long ({mode_label}, usage 0x{HID_USAGE_LONG:04X}) path='{}'...",
            long_path.to_string_lossy()
        ),
    );
    let lp_start = Instant::now();
    let long_ep = api.open_path(long_path).map_err(|err| {
        let msg = format!(
            "Impossibile aprire endpoint HID++ lungo (usage 0x{HID_USAGE_LONG:04X}). \
             Chiudere Logitech G HUB o SignalRGB se in esecuzione. Dettagli: {err}"
        );
        logger::error(
            "HID",
            &format!(
                "open_path(long, {mode_label}) FALLITO dopo {:.2} ms: {err}",
                elapsed_ms(lp_start.elapsed())
            ),
        );
        msg
    })?;
    logger::info(
        "HID",
        &format!(
            "open_path(long, {mode_label}) OK in {:.2} ms",
            elapsed_ms(lp_start.elapsed())
        ),
    );

    Ok(HidEndpoints { short_ep, long_ep })
}

fn open_endpoints(
    api: &mut HidApi,
    cached_paths: &mut Option<(CString, CString)>,
    last_vhf_detected: bool,
) -> Result<(HidEndpoints, bool), String> {
    if let Some((sp, lp)) = cached_paths.clone() {
        logger::info(
            "HID",
            "Fast-open dai path HID in cache (senza enumerazione)...",
        );
        match open_pair(api, &sp, &lp, "cached") {
            Ok(endpoints) => return Ok((endpoints, last_vhf_detected)),
            Err(err) => {
                logger::warn(
                    "HID",
                    &format!("Fast-open fallito, eseguo enumerazione filtrata 046D:C36B: {err}"),
                );
                *cached_paths = None;
            }
        }
    }

    let enum_start = Instant::now();
    api.reset_devices().map_err(|err| {
        let msg = format!("Errore reset lista dispositivi HID: {err}");
        logger::error("HID", &msg);
        msg
    })?;
    api.add_devices(VENDOR_ID, PRODUCT_ID).map_err(|err| {
        let msg = format!(
            "Errore enumerazione filtrata HID ({VENDOR_ID:04X}:{PRODUCT_ID:04X}): {err}"
        );
        logger::error("HID", &msg);
        msg
    })?;

    let mut short_path: Option<CString> = None;
    let mut long_path: Option<CString> = None;
    let mut found_count: usize = 0;
    let mut vhf_detected = false;

    logger::info(
        "HID",
        &format!("Enumerazione filtrata dispositivi {VENDOR_ID:04X}:{PRODUCT_ID:04X}..."),
    );
    for info in api.device_list() {
        found_count += 1;
        logger::info(
            "HID",
            &format!(
                "Dispositivo G316 X #{found_count}: VID=0x{:04X} PID=0x{:04X} iface={} usage_page=0x{:04X} usage=0x{:04X} path='{}'",
                info.vendor_id(),
                info.product_id(),
                info.interface_number(),
                info.usage_page(),
                info.usage(),
                info.path().to_string_lossy()
            ),
        );

        if info.usage_page() == VHF_LAMPARRAY_USAGE_PAGE {
            vhf_detected = true;
        }

        if info.vendor_id() == VENDOR_ID
            && info.product_id() == PRODUCT_ID
            && info.interface_number() == HID_INTERFACE
            && info.usage_page() == HID_USAGE_PAGE
        {
            if info.usage() == HID_USAGE_SHORT && short_path.is_none() {
                short_path = Some(info.path().to_owned());
            } else if info.usage() == HID_USAGE_LONG && long_path.is_none() {
                long_path = Some(info.path().to_owned());
            }
        }
    }

    let sp_summary = short_path
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "<nessuno>".to_string());
    let lp_summary = long_path
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "<nessuno>".to_string());
    logger::info(
        "HID",
        &format!(
            "Enumerazione filtrata completata in {:.2} ms | trovati {found_count} nodi 046D:C36B | vhf_0x0059={vhf_detected} | short='{sp_summary}' | long='{lp_summary}'",
            elapsed_ms(enum_start.elapsed())
        ),
    );

    if vhf_detected {
        logger::warn(
            "HID",
            "Rilevato nodo VHF/LampArray (usage_page 0x0059): Logitech G HUB o Illuminazione Dinamica Windows potrebbe competere per il controllo RGB.",
        );
    }

    match (short_path, long_path) {
        (Some(sp), Some(lp)) => {
            let endpoints = open_pair(api, &sp, &lp, "scan")?;
            *cached_paths = Some((sp, lp));
            Ok((endpoints, vhf_detected))
        }
        (None, None) => {
            let msg = format!(
                "Tastiera Logitech G316 X 98 ({VENDOR_ID:04X}:{PRODUCT_ID:04X}, interfaccia \
                 {HID_INTERFACE}, usage page 0x{HID_USAGE_PAGE:04X}) non trovata. Verificare il \
                 collegamento USB."
            );
            logger::warn("HID", &msg);
            Err(msg)
        }
        (None, Some(_)) => {
            let msg = format!(
                "Endpoint HID++ corto (usage 0x{HID_USAGE_SHORT:04X}) non trovato per Logitech \
                 G316 X 98 ({VENDOR_ID:04X}:{PRODUCT_ID:04X}, interfaccia {HID_INTERFACE}, \
                 usage page 0x{HID_USAGE_PAGE:04X})."
            );
            logger::warn("HID", &msg);
            Err(msg)
        }
        (Some(_), None) => {
            let msg = format!(
                "Endpoint HID++ lungo (usage 0x{HID_USAGE_LONG:04X}) non trovato per Logitech \
                 G316 X 98 ({VENDOR_ID:04X}:{PRODUCT_ID:04X}, interfaccia {HID_INTERFACE}, \
                 usage page 0x{HID_USAGE_PAGE:04X})."
            );
            logger::warn("HID", &msg);
            Err(msg)
        }
    }
}

fn format_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn drain_read_buffer(device: &HidDevice, buf_len: usize, label: &str) {
    let mut buf = [0u8; 20];
    let slice_len = buf_len.min(buf.len());
    let mut drained: usize = 0;

    for iter in 1..=MAX_DRAIN_READS {
        let read_start = Instant::now();
        let read_res = device.read_timeout(&mut buf[..slice_len], 0);
        let read_elapsed = read_start.elapsed();

        if read_elapsed > SLOW_IO_THRESHOLD {
            logger::warn(
                "HID",
                &format!(
                    "Drain read_timeout(0ms) LENTA [{label}] iter={iter}: {:.2} ms",
                    elapsed_ms(read_elapsed)
                ),
            );
        }

        match read_res {
            Ok(n) if n > 0 => {
                drained += 1;
            }
            Ok(_) => break,
            Err(err) => {
                logger::warn(
                    "HID",
                    &format!(
                        "Drain read_timeout(0ms) ERRORE [{label}] dopo {:.2} ms: {err}",
                        elapsed_ms(read_elapsed)
                    ),
                );
                break;
            }
        }
    }

    if drained > 0 {
        logger::trace(
            "HID",
            &format!("Drain completato [{label}]: {drained} pacchetti scartati"),
        );
    }
}

fn drain_long_ack_buffer(long_ep: &HidDevice, context: &str, trace_packets: bool) {
    static LOGGED_ERROR_ACK_ONCE: AtomicBool = AtomicBool::new(false);
    let mut buf = [0u8; 20];
    let mut drained: usize = 0;
    let debug = hid_debug_enabled();

    for iter in 1..=MAX_COMMIT_DRAIN_READS {
        let read_start = Instant::now();
        let read_res = long_ep.read_timeout(&mut buf, 0);
        let read_elapsed = read_start.elapsed();

        if read_elapsed > SLOW_IO_THRESHOLD {
            logger::warn(
                "HID",
                &format!(
                    "Drain ACK post-commit lento [{context}] iter={iter}: {:.2} ms",
                    elapsed_ms(read_elapsed)
                ),
            );
        }

        match read_res {
            Ok(n) if n > 0 => {
                drained += 1;
                if n >= 3 && (buf[2] == 0xFF || buf[3] == 0xFF) {
                    if debug || !LOGGED_ERROR_ACK_ONCE.swap(true, Ordering::Relaxed) {
                        logger::error(
                            "HID",
                            &format!(
                                "HID++ ERROR ACK [{context}] iter={iter} ({n}B): {} (ulteriori duplicati silenziati senza G316X_HID_DEBUG=1)",
                                format_hex(&buf[..n])
                            ),
                        );
                    }
                } else if debug {
                    logger::info(
                        "HID",
                        &format!(
                            "ACK [{context}] iter={iter} ({n}B): {}",
                            format_hex(&buf[..n])
                        ),
                    );
                }
            }
            Ok(_) => break,
            Err(err) => {
                logger::warn(
                    "HID",
                    &format!(
                        "Drain ACK post-commit errore [{context}] dopo {:.2} ms: {err}",
                        elapsed_ms(read_elapsed)
                    ),
                );
                break;
            }
        }
    }

    if trace_packets {
        logger::trace(
            "HID",
            &format!("Drain ACK post-commit [{context}]: {drained} report rimossi"),
        );
    }
}

fn send_control_packet(
    device: &HidDevice,
    packet: &[u8],
    kind: &str,
    label: &str,
    check_error_byte: bool,
) -> Result<(), String> {
    drain_read_buffer(device, packet.len(), label);

    logger::info(
        "HID",
        &format!(
            "BEFORE write {label} ({kind}, {}B): {}",
            packet.len(),
            format_hex(packet)
        ),
    );
    let write_start = Instant::now();
    let written = device.write(packet).map_err(|err| {
        let msg = format!("Errore invio {label} ({kind}): {err}");
        logger::error(
            "HID",
            &format!(
                "AFTER write {label} ({kind}) ERRORE dopo {:.2} ms: {err}",
                elapsed_ms(write_start.elapsed())
            ),
        );
        msg
    })?;
    let write_elapsed = write_start.elapsed();

    if write_elapsed > SLOW_IO_THRESHOLD {
        logger::warn(
            "HID",
            &format!(
                "AFTER write {label} ({kind}) LENTA: scritti {written}/{}B in {:.2} ms",
                packet.len(),
                elapsed_ms(write_elapsed)
            ),
        );
    } else {
        logger::info(
            "HID",
            &format!(
                "AFTER write {label} ({kind}): scritti {written}/{}B in {:.2} ms",
                packet.len(),
                elapsed_ms(write_elapsed)
            ),
        );
    }

    if written < packet.len() {
        let msg = format!(
            "Scrittura incompleta {label} ({kind}): scritti {written} byte su {}",
            packet.len()
        );
        logger::error("HID", &msg);
        return Err(msg);
    }

    thread::sleep(HANDSHAKE_STEP_DELAY);

    let mut resp = [0u8; 20];
    let resp_len = packet.len().min(resp.len());
    let read_start = Instant::now();
    let read_res = device.read_timeout(&mut resp[..resp_len], HANDSHAKE_READ_TIMEOUT_MS);
    let read_elapsed = read_start.elapsed();

    match read_res {
        Ok(n) if n > 0 => {
            let hex = format_hex(&resp[..n]);
            if check_error_byte && n >= 3 && resp[2] == 0xFF {
                logger::error(
                    "HID",
                    &format!(
                        "HID++ ERROR PACKET ({label}) dopo {:.2} ms: {hex}",
                        elapsed_ms(read_elapsed)
                    ),
                );
                eprintln!("!!! HID++ ERROR PACKET ({label}): {hex}");
            } else if read_elapsed > SLOW_IO_THRESHOLD {
                logger::warn(
                    "HID",
                    &format!(
                        "AFTER read_timeout {label} ({kind}) LENTA: {n}B in {:.2} ms | RX: {hex}",
                        elapsed_ms(read_elapsed)
                    ),
                );
            } else {
                logger::info(
                    "HID",
                    &format!(
                        "AFTER read_timeout {label} ({kind}): {n}B in {:.2} ms | RX: {hex}",
                        elapsed_ms(read_elapsed)
                    ),
                );
            }
        }
        Ok(_) => {
            if read_elapsed > SLOW_IO_THRESHOLD {
                logger::warn(
                    "HID",
                    &format!(
                        "AFTER read_timeout {label} ({kind}) LENTA: NO RESPONSE in {:.2} ms",
                        elapsed_ms(read_elapsed)
                    ),
                );
            } else {
                logger::info(
                    "HID",
                    &format!(
                        "AFTER read_timeout {label} ({kind}): NO RESPONSE in {:.2} ms",
                        elapsed_ms(read_elapsed)
                    ),
                );
            }
        }
        Err(err) => {
            logger::error(
                "HID",
                &format!(
                    "AFTER read_timeout {label} ({kind}) ERRORE dopo {:.2} ms: {err}",
                    elapsed_ms(read_elapsed)
                ),
            );
        }
    }

    Ok(())
}

fn run_step_sequence(
    endpoints: &HidEndpoints,
    sequence: &[HandshakeStep],
    seq_name: &str,
    final_delay: Duration,
) -> Result<(), String> {
    logger::info(
        "HID",
        &format!("Avvio sequenza {seq_name} ({} step)...", sequence.len()),
    );
    let seq_start = Instant::now();

    for step in sequence {
        match step.packet {
            HidPacket::Short(bytes) => {
                send_control_packet(&endpoints.short_ep, &bytes, "short", step.label, false)?;
            }
            HidPacket::Long(bytes) => {
                send_control_packet(&endpoints.long_ep, &bytes, "long", step.label, true)?;
            }
        }
    }

    if !final_delay.is_zero() {
        logger::trace(
            "HID",
            &format!("Attesa assestamento {seq_name}: {} ms", final_delay.as_millis()),
        );
        thread::sleep(final_delay);
    }

    logger::info(
        "HID",
        &format!(
            "Sequenza {seq_name} completata in {:.2} ms",
            elapsed_ms(seq_start.elapsed())
        ),
    );
    Ok(())
}

fn connect_and_initialize(
    hid_api: &mut Option<HidApi>,
    cached_paths: &mut Option<(CString, CString)>,
    last_vhf_detected: bool,
    firmware_idle_secs: u16,
) -> Result<(HidEndpoints, bool), String> {
    let api = ensure_hid_api(hid_api)?;
    let (endpoints, vhf_detected) = open_endpoints(api, cached_paths, last_vhf_detected)?;
    let seq = build_active_handshake_sequence(firmware_idle_secs);
    run_step_sequence(
        &endpoints,
        &seq,
        "PER_KEY_LIGHTING_V2 (ACTIVE)",
        HANDSHAKE_FINAL_DELAY,
    )?;
    Ok((endpoints, vhf_detected))
}

fn send_packet_sequence(
    long_ep: &HidDevice,
    packets: &[[u8; 20]],
    context: &str,
    trace_packets: bool,
) -> Result<Duration, String> {
    let total = packets.len();
    let mut max_write_elapsed = Duration::ZERO;

    // Drain any stale ACK reports left over before starting this frame.
    drain_long_ack_buffer(long_ep, "pre-frame", false);

    for (idx, packet) in packets.iter().enumerate() {
        let is_commit = idx + 1 == total;

        if trace_packets {
            logger::trace(
                "HID",
                &format!(
                    "BEFORE write {context} pkt {}/{total}: {}",
                    idx + 1,
                    format_hex(&packet[..8])
                ),
            );
        }

        let pkt_start = Instant::now();
        let write_res = long_ep.write(packet);
        let write_elapsed = pkt_start.elapsed();
        if write_elapsed > max_write_elapsed {
            max_write_elapsed = write_elapsed;
        }

        match write_res {
            Ok(written) if written >= packet.len() => {
                if write_elapsed > SLOW_IO_THRESHOLD {
                    logger::warn(
                        "HID",
                        &format!(
                            "AFTER write LENTA {context} pkt {}/{total}: {written}B in {:.2} ms | head: {}",
                            idx + 1,
                            elapsed_ms(write_elapsed),
                            format_hex(&packet[..8])
                        ),
                    );
                } else if trace_packets {
                    logger::trace(
                        "HID",
                        &format!(
                            "AFTER write {context} pkt {}/{total}: {written}B in {:.2} ms",
                            idx + 1,
                            elapsed_ms(write_elapsed)
                        ),
                    );
                }
                if is_commit {
                    pace_until(pkt_start + COMMIT_SETTLE_DELAY);
                    drain_long_ack_buffer(long_ep, context, trace_packets);
                } else {
                    pace_until(pkt_start + DATA_PACKET_INTERVAL);
                }
            }
            Ok(written) => {
                let msg = format!(
                    "Scrittura incompleta {context} (pacchetto {}/{}): scritti {written} byte su {}",
                    idx + 1,
                    total,
                    packet.len()
                );
                logger::error(
                    "HID",
                    &format!(
                        "AFTER write INCOMPLETA {context} pkt {}/{total} dopo {:.2} ms: {msg}",
                        idx + 1,
                        elapsed_ms(write_elapsed)
                    ),
                );
                return Err(msg);
            }
            Err(err) => {
                let msg = format!(
                    "Errore scrittura HID {context} (pacchetto {}/{}): {err}",
                    idx + 1,
                    total
                );
                logger::error(
                    "HID",
                    &format!(
                        "AFTER write ERRORE {context} pkt {}/{total} dopo {:.2} ms: {msg}",
                        idx + 1,
                        elapsed_ms(write_elapsed)
                    ),
                );
                return Err(msg);
            }
        }
    }

    Ok(max_write_elapsed)
}

fn send_frame(
    endpoints: &HidEndpoints,
    curr_keys: &[LedColorUpdate],
    curr_bar: &[LedColorUpdate],
    send_full: bool,
    packet_buf: &[[u8; 20]],
    trace_packets: bool,
) -> Result<(Duration, usize), String> {
    if packet_buf.is_empty() {
        return Ok((Duration::ZERO, 0));
    }
    let total_packets = packet_buf.len();
    if hid_debug_enabled() {
        let nonzero_rgb = curr_keys
            .iter()
            .chain(curr_bar.iter())
            .filter(|u| u.r != 0 || u.g != 0 || u.b != 0)
            .count();
        logger::info(
            "HID",
            &format!(
                "TX frame: pkt={total_packets} full={send_full} nonzero_leds={nonzero_rgb}"
            ),
        );
    }
    let max_write = send_packet_sequence(&endpoints.long_ep, packet_buf, "frame", trace_packets)?;
    Ok((max_write, total_packets))
}

fn release_hardware_and_handles(
    endpoints: &mut Option<HidEndpoints>,
    hid_api: &mut Option<HidApi>,
) {
    logger::info("HID", "Loop rendering HID++ fermato in modo ordinato.");

    if let Some(ep) = endpoints.take() {
        logger::info(
            "HID",
            "Invio sequenza di rilascio controllo software HID++ (ritorno a modalita on-board / G HUB)...",
        );
        drain_long_ack_buffer(&ep.long_ep, "pre-release", true);
        let release_seq = build_release_sequence();
        if let Err(err) = run_step_sequence(&ep, &release_seq, "RELEASE TO ONBOARD / G HUB", RELEASE_SETTLE_DELAY) {
            logger::warn(
                "HID",
                &format!("Sequenza di rilascio HID++ terminata con avviso: {err}"),
            );
        }
        drop(ep);
        logger::info("HID", "Handle HidDevice (short_ep, long_ep) chiusi e rilasciati.");
    } else {
        logger::info("HID", "Nessun handle HidDevice aperto da rilasciare.");
    }

    if let Some(api) = hid_api.take() {
        drop(api);
        logger::info("HID", "Contesto HidApi chiuso e rilasciato.");
    }

    logger::info(
        "HID",
        "Thread HID++ terminato: tastiera rilasciata correttamente a firmware / Logitech G HUB.",
    );
}

fn lock_state_traced<'a>(
    state: &'a Mutex<KeyboardState>,
    site: &str,
    verbose: bool,
) -> (MutexGuard<'a, KeyboardState>, Instant) {
    if verbose {
        logger::trace("HID", &format!("Acquisizione lock KeyboardState ({site})..."));
    }
    let wait_start = Instant::now();
    let guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => {
            logger::error(
                "HID",
                &format!("Mutex KeyboardState poisoned in {site}, recovery con into_inner()"),
            );
            poisoned.into_inner()
        }
    };
    let wait_elapsed = wait_start.elapsed();
    if wait_elapsed > SLOW_LOCK_THRESHOLD {
        logger::warn(
            "HID",
            &format!(
                "Attesa lock KeyboardState lenta in {site}: {:.2} ms",
                elapsed_ms(wait_elapsed)
            ),
        );
    } else if verbose {
        logger::trace(
            "HID",
            &format!(
                "Lock KeyboardState acquisito ({site}) in {:.2} ms",
                elapsed_ms(wait_elapsed)
            ),
        );
    }
    (guard, Instant::now())
}

fn release_state_lock(
    guard: MutexGuard<'_, KeyboardState>,
    acquired_at: Instant,
    site: &str,
    verbose: bool,
) {
    drop(guard);
    let hold_elapsed = acquired_at.elapsed();
    if hold_elapsed > SLOW_LOCK_THRESHOLD {
        logger::warn(
            "HID",
            &format!(
                "Lock KeyboardState trattenuto a lungo in {site}: {:.2} ms",
                elapsed_ms(hold_elapsed)
            ),
        );
    } else if verbose {
        logger::trace(
            "HID",
            &format!(
                "Lock KeyboardState rilasciato ({site}) dopo {:.2} ms",
                elapsed_ms(hold_elapsed)
            ),
        );
    }
}

struct ExitFlagGuard(Arc<AtomicBool>);

impl Drop for ExitFlagGuard {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

struct FrameSlotState {
    pending_keys: Vec<LedColorUpdate>,
    pending_bar: Vec<LedColorUpdate>,
    pending_revision: u64,
    has_pending: bool,
    active_dynamic: bool,
    should_be_afk: bool,
    afk_enabled: bool,
    afk_timeout_secs: u16,
    idle_secs: u64,
    reconnect_requested: bool,
    sync_epoch: u64,
}

impl FrameSlotState {
    fn new() -> Self {
        Self {
            pending_keys: Vec::with_capacity(KEY_COUNT),
            pending_bar: Vec::with_capacity(LIGHT_BAR_COUNT),
            pending_revision: 0,
            has_pending: false,
            active_dynamic: false,
            should_be_afk: false,
            afk_enabled: false,
            afk_timeout_secs: DEFAULT_ONBOARD_IDLE_SECS,
            idle_secs: 0,
            reconnect_requested: false,
            sync_epoch: 0,
        }
    }
}

/// Single-slot mailbox decoupling the render/pacer thread from blocking USB HID I/O.
///
/// Newer frames overwrite an unconsumed pending frame via zero-allocation `std::mem::swap`,
/// preventing queue lag and ensuring `KeyboardState` is never locked during USB writes.
struct LatestFrameSlot {
    state: Mutex<FrameSlotState>,
    cv: Condvar,
}

struct ConsumedSlot {
    has_frame: bool,
    frame_revision: u64,
    active_dynamic: bool,
    should_be_afk: bool,
    afk_enabled: bool,
    afk_timeout_secs: u16,
    idle_secs: u64,
    reconnect_requested: bool,
}

impl LatestFrameSlot {
    fn new() -> Self {
        Self {
            state: Mutex::new(FrameSlotState::new()),
            cv: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, FrameSlotState> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn sync_epoch(&self) -> u64 {
        self.lock().sync_epoch
    }

    fn bump_sync_epoch(&self) {
        let mut guard = self.lock();
        guard.sync_epoch = guard.sync_epoch.wrapping_add(1);
    }

    fn notify_all(&self) {
        self.cv.notify_all();
    }

    #[allow(clippy::too_many_arguments)]
    fn publish(
        &self,
        keys: Option<&mut Vec<LedColorUpdate>>,
        bar: Option<&mut Vec<LedColorUpdate>>,
        revision: u64,
        active_dynamic: bool,
        should_be_afk: bool,
        afk_enabled: bool,
        afk_timeout_secs: u16,
        idle_secs: u64,
        reconnect_requested: bool,
    ) {
        let mut guard = self.lock();
        if let (Some(k), Some(b)) = (keys, bar) {
            std::mem::swap(&mut guard.pending_keys, k);
            std::mem::swap(&mut guard.pending_bar, b);
            guard.pending_revision = revision;
            guard.has_pending = true;
        }
        guard.active_dynamic = active_dynamic;
        guard.should_be_afk = should_be_afk;
        guard.afk_enabled = afk_enabled;
        guard.afk_timeout_secs = afk_timeout_secs;
        guard.idle_secs = idle_secs;
        if reconnect_requested {
            guard.reconnect_requested = true;
        }
        self.cv.notify_one();
    }

    fn wait_and_take(
        &self,
        running: &AtomicBool,
        frame_keys: &mut Vec<LedColorUpdate>,
        frame_bar: &mut Vec<LedColorUpdate>,
        timeout: Duration,
    ) -> ConsumedSlot {
        let mut guard = self.lock();
        if !guard.has_pending && !guard.reconnect_requested && running.load(Ordering::Acquire) {
            let (new_guard, _) = self
                .cv
                .wait_timeout(guard, timeout)
                .unwrap_or_else(|p| p.into_inner());
            guard = new_guard;
        }

        let has_frame = guard.has_pending;
        if has_frame {
            std::mem::swap(&mut guard.pending_keys, frame_keys);
            std::mem::swap(&mut guard.pending_bar, frame_bar);
            guard.has_pending = false;
        }
        let reconnect_requested = guard.reconnect_requested;
        guard.reconnect_requested = false;

        ConsumedSlot {
            has_frame,
            frame_revision: guard.pending_revision,
            active_dynamic: guard.active_dynamic,
            should_be_afk: guard.should_be_afk,
            afk_enabled: guard.afk_enabled,
            afk_timeout_secs: guard.afk_timeout_secs,
            idle_secs: guard.idle_secs,
            reconnect_requested,
        }
    }
}

fn run_render_thread(
    state: Arc<Mutex<KeyboardState>>,
    running: Arc<AtomicBool>,
    exited: Arc<AtomicBool>,
    signal: Arc<RenderSignal>,
    slot: Arc<LatestFrameSlot>,
) {
    let _exit_guard = ExitFlagGuard(exited);
    let mut timer_guard: Option<HighResTimerGuard> = None;
    logger::info("HID", "Thread render/pacer RGB avviato (60 FPS target).");

    let mut last_tick = Instant::now();
    let mut next_frame = Instant::now();
    let mut last_pushed_revision: Option<u64> = None;
    let mut last_published_meta: Option<(bool, bool, u16)> = None;
    let mut seen_sync_epoch: u64 = slot.sync_epoch();
    let mut was_active_dynamic = false;

    let mut curr_keys: Vec<LedColorUpdate> = Vec::with_capacity(KEY_COUNT);
    let mut curr_bar: Vec<LedColorUpdate> = Vec::with_capacity(LIGHT_BAR_COUNT);
    let mut pressed_buf: Vec<usize> = Vec::with_capacity(32);
    let mut key_listener: Option<GlobalKeyListener> = None;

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

        let current_sync_epoch = slot.sync_epoch();

        let (
            snapshot_taken,
            config_revision,
            active_dynamic,
            should_be_afk,
            afk_enabled,
            afk_timeout_secs,
            reconnect_requested,
            want_key_listener,
            seen_seq,
        ) = {
            let (mut guard, acquired_at) =
                lock_state_traced(&state, "render_snapshot", false);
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
                || reconnect_requested
                || last_pushed_revision != Some(config_revision)
                || current_sync_epoch != seen_sync_epoch;

            let take_snapshot = !should_be_afk && needs_push;
            if take_snapshot {
                guard.fill_frame_snapshot(&mut curr_keys, &mut curr_bar);
            }
            // Capture seq AFTER mutating state (e.g. trigger_ripple_key) so we never self-wake!
            let seen_seq = signal.current_seq();
            release_state_lock(guard, acquired_at, "render_snapshot", false);
            (
                take_snapshot,
                config_revision,
                active_dynamic,
                should_be_afk,
                afk_enabled,
                afk_timeout_secs,
                reconnect_requested,
                want_ripple && !should_be_afk,
                seen_seq,
            )
        };

        // Start/stop the global keyboard hook lazily only when Reactive Ripple is in use.
        if want_key_listener && key_listener.is_none() {
            let listener = GlobalKeyListener::start(Arc::clone(&signal));
            key_listener = Some(listener);
        } else if !want_key_listener && key_listener.is_some() {
            if let Some(mut listener) = key_listener.take() {
                listener.shutdown();
            }
        }

        let current_meta = (should_be_afk, afk_enabled, afk_timeout_secs);
        if snapshot_taken {
            slot.publish(
                Some(&mut curr_keys),
                Some(&mut curr_bar),
                config_revision,
                active_dynamic,
                should_be_afk,
                afk_enabled,
                afk_timeout_secs,
                idle_secs,
                reconnect_requested,
            );
            last_pushed_revision = Some(config_revision);
            seen_sync_epoch = current_sync_epoch;
            last_published_meta = Some(current_meta);
        } else if reconnect_requested || last_published_meta != Some(current_meta) {
            slot.publish(
                None,
                None,
                config_revision,
                active_dynamic,
                should_be_afk,
                afk_enabled,
                afk_timeout_secs,
                idle_secs,
                reconnect_requested,
            );
            last_published_meta = Some(current_meta);
        }

        if reconnect_requested || !pressed_buf.is_empty() {
            next_frame = tick_start;
        }

        // Hybrid high-precision 60 FPS frame pacer (backed by dynamic timeBeginPeriod(1) on Windows):
        // acquires the 1 ms timer only during active animation bursts and releases it when idle/AFK.
        if active_dynamic && !should_be_afk {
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
    slot.notify_all();
    logger::info("HID", "Thread render/pacer RGB terminato.");
}

fn run_io_thread(
    state: Arc<Mutex<KeyboardState>>,
    running: Arc<AtomicBool>,
    exited: Arc<AtomicBool>,
    signal: Arc<RenderSignal>,
    slot: Arc<LatestFrameSlot>,
    telemetry: Arc<RenderTelemetry>,
) {
    let _exit_guard = ExitFlagGuard(exited);
    logger::info("HID", "Thread trasporto USB HID++ avviato.");

    let mut hid_api: Option<HidApi> = None;
    let mut cached_paths: Option<(CString, CString)> = None;
    let mut last_vhf_detected = false;
    let mut endpoints: Option<HidEndpoints> = None;
    let mut retry_after: Option<Instant> = None;
    let mut last_usb_frame_start: Option<Instant> = None;
    let mut consecutive_failures: u32 = 0;
    let mut frames_since_connect: u64 = 0;
    let mut last_heartbeat = Instant::now();
    let mut heartbeat_frames: u64 = 0;
    let mut heartbeat_max_write = Duration::ZERO;
    let mut fps_window_start = Instant::now();
    let mut fps_window_frames: u64 = 0;
    let mut last_actual_fps: f32 = 0.0;
    let mut is_afk = false;
    let mut applied_firmware_idle_secs: u16 = DEFAULT_ONBOARD_IDLE_SECS;
    let mut needs_full_sync = true;
    let mut last_sent_revision: Option<u64> = None;

    let mut frame_keys: Vec<LedColorUpdate> = Vec::with_capacity(KEY_COUNT);
    let mut frame_bar: Vec<LedColorUpdate> = Vec::with_capacity(LIGHT_BAR_COUNT);
    let mut last_sent_keys: Vec<LedColorUpdate> = Vec::with_capacity(KEY_COUNT);
    let mut last_sent_bar: Vec<LedColorUpdate> = Vec::with_capacity(LIGHT_BAR_COUNT);
    let mut packet_buf: Vec<[u8; 20]> = Vec::with_capacity(50);

    while running.load(Ordering::Acquire) {
        let wait_timeout = if is_afk {
            AFK_POLL_INTERVAL
        } else if endpoints.is_none() {
            RECONNECT_POLL_STEP
        } else {
            STATIC_IDLE_POLL_INTERVAL
        };

        let consumed = slot.wait_and_take(&running, &mut frame_keys, &mut frame_bar, wait_timeout);
        if !running.load(Ordering::Acquire) {
            break;
        }

        let tick_start = Instant::now();
        let heartbeat_due = last_heartbeat.elapsed() >= HEARTBEAT_INTERVAL;
        let trace_this_frame =
            (!is_afk && endpoints.is_some() && frames_since_connect == 0) || heartbeat_due;

        let effective_idle =
            effective_firmware_idle_secs(consumed.afk_enabled, consumed.afk_timeout_secs);
        let should_be_afk = consumed.should_be_afk;
        let idle_secs = consumed.idle_secs;

        if consumed.reconnect_requested {
            logger::info("HID", "Riconnessione manuale richiesta dall'utente.");
            endpoints = None;
            needs_full_sync = true;
            last_sent_revision = None;
            last_sent_keys.clear();
            last_sent_bar.clear();
            retry_after = None;
            consecutive_failures = 0;
            slot.bump_sync_epoch();
            signal.notify();
        }

        // Handle ACTIVE <-> AFK transitions explicitly.
        if !is_afk && should_be_afk {
            logger::info(
                "HID",
                &format!(
                    "Transizione stato attivita: ACTIVE -> AFK (inattivo da {idle_secs}s >= soglia {}s)",
                    consumed.afk_timeout_secs
                ),
            );
            if let Some(ep) = endpoints.as_ref() {
                let afk_seq = build_afk_sequence();
                if let Err(err_msg) = run_step_sequence(ep, &afk_seq, "AFK ENTER", Duration::ZERO) {
                    logger::error("HID", &format!("Errore transizione AFK: {err_msg}"));
                    endpoints = None;
                    cached_paths = None;
                    retry_after = Some(Instant::now() + RECONNECT_FAST_INTERVAL);
                }
            }
            is_afk = true;
            needs_full_sync = true;
            last_sent_revision = None;
            last_sent_keys.clear();
            last_sent_bar.clear();
        } else if is_afk && !should_be_afk {
            logger::info(
                "HID",
                &format!(
                    "Transizione stato attivita: AFK -> ACTIVE (input rilevato, idle={idle_secs}s)"
                ),
            );
            is_afk = false;
            needs_full_sync = true;
            last_sent_revision = None;
            last_sent_keys.clear();
            last_sent_bar.clear();
            if let Some(ep) = endpoints.as_ref() {
                let wake_seq = build_wake_sequence(effective_idle);
                match run_step_sequence(ep, &wake_seq, "AFK WAKE", WAKE_SETTLE_DELAY) {
                    Ok(()) => {
                        applied_firmware_idle_secs = effective_idle;
                    }
                    Err(err_msg) => {
                        logger::error("HID", &format!("Errore risveglio da AFK: {err_msg}"));
                        endpoints = None;
                        cached_paths = None;
                        retry_after = Some(Instant::now() + RECONNECT_FAST_INTERVAL);
                    }
                }
            }
            slot.bump_sync_epoch();
            signal.notify();
        }

        if is_afk {
            if heartbeat_due {
                let window_secs = last_heartbeat.elapsed().as_secs_f64();
                logger::info(
                    "HID",
                    &format!(
                        "Heartbeat HID: connected={} | stato=AFK (idle={idle_secs}s, nessun pacchetto inviato) | finestra={window_secs:.2}s",
                        endpoints.is_some()
                    ),
                );
                last_heartbeat = Instant::now();
                heartbeat_frames = 0;
                heartbeat_max_write = Duration::ZERO;
            }
            continue;
        }

        let can_connect_now = retry_after.map_or(true, |t| Instant::now() >= t);
        if endpoints.is_none() && can_connect_now {
            logger::info("HID", "Tentativo connessione e inizializzazione dispositivo...");
            match connect_and_initialize(
                &mut hid_api,
                &mut cached_paths,
                last_vhf_detected,
                effective_idle,
            ) {
                Ok((ep, vhf_detected)) => {
                    endpoints = Some(ep);
                    last_vhf_detected = vhf_detected;
                    applied_firmware_idle_secs = effective_idle;
                    consecutive_failures = 0;
                    frames_since_connect = 0;
                    needs_full_sync = true;
                    last_sent_revision = None;
                    last_sent_keys.clear();
                    last_sent_bar.clear();
                    slot.bump_sync_epoch();
                    signal.notify();
                    let conflict_msg = if vhf_detected {
                        Some(
                            "Logitech G HUB / Illuminazione Dinamica Windows (VHF 0x0059) attivo in background: chiudere G HUB o disattivare Illuminazione Dinamica per evitare conflitti RGB."
                                .to_string(),
                        )
                    } else {
                        None
                    };
                    logger::info("HID", "Connessione HID++ stabilita e inizializzata (ACTIVE).");
                    let (mut guard, acquired_at) =
                        lock_state_traced(&state, "set_connected", true);
                    guard.set_connection_status(
                        true,
                        "Connessa (Logitech G316 X 98)".to_string(),
                        None,
                    );
                    guard.set_conflict_warning(conflict_msg);
                    release_state_lock(guard, acquired_at, "set_connected", true);
                }
                Err(err_msg) => {
                    consecutive_failures = consecutive_failures.saturating_add(1);
                    let delay = if consecutive_failures <= 1 {
                        RECONNECT_FAST_INTERVAL
                    } else {
                        RECONNECT_MAX_INTERVAL
                    };
                    retry_after = Some(Instant::now() + delay);
                    let delay_secs = delay.as_secs();
                    logger::warn(
                        "HID",
                        &format!("Connessione fallita (retry tra {delay_secs}s): {err_msg}"),
                    );
                    let (mut guard, acquired_at) =
                        lock_state_traced(&state, "set_connect_error", true);
                    guard.set_connection_status(
                        false,
                        format!("Disconnessa — nuovo tentativo tra {delay_secs}s"),
                        Some(err_msg),
                    );
                    release_state_lock(guard, acquired_at, "set_connect_error", true);
                }
            }
        }

        // Apply live AFK timeout updates to the firmware when the user edits the setting.
        if let Some(ep) = endpoints.as_ref() {
            if effective_idle != applied_firmware_idle_secs {
                logger::info(
                    "HID",
                    &format!(
                        "Aggiornamento timeout idle firmware: {}s -> {}s",
                        applied_firmware_idle_secs, effective_idle
                    ),
                );
                let timer_seq = build_wake_sequence(effective_idle);
                match run_step_sequence(ep, &timer_seq, "UPDATE IDLE TIMERS", WAKE_SETTLE_DELAY) {
                    Ok(()) => {
                        applied_firmware_idle_secs = effective_idle;
                        needs_full_sync = true;
                        last_sent_revision = None;
                        last_sent_keys.clear();
                        last_sent_bar.clear();
                        slot.bump_sync_epoch();
                        signal.notify();
                    }
                    Err(err_msg) => {
                        logger::error(
                            "HID",
                            &format!("Errore aggiornamento timeout firmware: {err_msg}"),
                        );
                        endpoints = None;
                        cached_paths = None;
                        needs_full_sync = true;
                        last_sent_revision = None;
                        last_sent_keys.clear();
                        last_sent_bar.clear();
                        slot.bump_sync_epoch();
                        signal.notify();
                        retry_after = Some(Instant::now() + RECONNECT_FAST_INTERVAL);
                    }
                }
            }
        }

        let Some(ep) = endpoints.as_ref() else {
            let remaining_cd = retry_after
                .map(|t| t.saturating_duration_since(Instant::now()))
                .unwrap_or(Duration::ZERO);
            if heartbeat_due {
                let window_secs = last_heartbeat.elapsed().as_secs_f64();
                logger::info(
                    "HID",
                    &format!(
                        "Heartbeat HID: connected=false | stato=ACTIVE | retry_cooldown={:.2}s | finestra={window_secs:.2}s",
                        remaining_cd.as_secs_f64()
                    ),
                );
                last_heartbeat = Instant::now();
                heartbeat_frames = 0;
                heartbeat_max_write = Duration::ZERO;
            }
            continue;
        };

        if !consumed.has_frame {
            if heartbeat_due {
                let window_secs = last_heartbeat.elapsed().as_secs_f64();
                logger::info(
                    "HID",
                    &format!(
                        "Heartbeat HID: connected=true | stato=ACTIVE (idle={idle_secs}s, rev={:?}, static invariato, dynamic={}) | {heartbeat_frames} frame in {window_secs:.2}s",
                        last_sent_revision,
                        consumed.active_dynamic
                    ),
                );
                last_heartbeat = Instant::now();
                heartbeat_frames = 0;
                heartbeat_max_write = Duration::ZERO;
            }
            continue;
        }

        let send_full = needs_full_sync
            || last_sent_keys.len() != frame_keys.len()
            || last_sent_bar.len() != frame_bar.len()
            || last_sent_revision != Some(consumed.frame_revision);

        build_fixed_group_frame_packets_into(
            &last_sent_keys,
            &frame_keys,
            &last_sent_bar,
            &frame_bar,
            send_full,
            &mut packet_buf,
        );

        if packet_buf.is_empty() {
            last_sent_revision = Some(consumed.frame_revision);
            if heartbeat_due {
                let window_secs = last_heartbeat.elapsed().as_secs_f64();
                logger::info(
                    "HID",
                    &format!(
                        "Heartbeat HID: connected=true | stato=ACTIVE (idle={idle_secs}s, rev={}, diff vuoto, dynamic={}) | {heartbeat_frames} frame in {window_secs:.2}s",
                        consumed.frame_revision,
                        consumed.active_dynamic
                    ),
                );
                last_heartbeat = Instant::now();
                heartbeat_frames = 0;
                heartbeat_max_write = Duration::ZERO;
            }
            continue;
        }

        if let Some(prev_start) = last_usb_frame_start {
            pace_until(prev_start + MIN_USB_FRAME_INTERVAL);
        }

        let frame_start = Instant::now();
        match send_frame(
            ep,
            &frame_keys,
            &frame_bar,
            send_full,
            &packet_buf,
            trace_this_frame,
        ) {
            Ok((max_write, total_packets)) => {
                last_usb_frame_start = Some(frame_start);
                last_sent_keys.clear();
                last_sent_keys.extend_from_slice(&frame_keys);
                last_sent_bar.clear();
                last_sent_bar.extend_from_slice(&frame_bar);
                needs_full_sync = false;
                last_sent_revision = Some(consumed.frame_revision);
                frames_since_connect = frames_since_connect.saturating_add(1);
                heartbeat_frames = heartbeat_frames.saturating_add(1);
                fps_window_frames = fps_window_frames.saturating_add(1);
                if max_write > heartbeat_max_write {
                    heartbeat_max_write = max_write;
                }
                let win_secs = fps_window_start.elapsed().as_secs_f32();
                if win_secs >= 0.5 {
                    last_actual_fps = fps_window_frames as f32 / win_secs;
                    fps_window_start = Instant::now();
                    fps_window_frames = 0;
                }
                telemetry.record_frame(last_actual_fps);
                let elapsed = tick_start.elapsed();
                if elapsed > SLOW_FRAME_THRESHOLD {
                    logger::warn(
                        "HID",
                        &format!(
                            "Frame HID lento: {:.2} ms (pkt={total_packets}, max write {:.2} ms)",
                            elapsed_ms(elapsed),
                            elapsed_ms(max_write)
                        ),
                    );
                }
                if heartbeat_due {
                    let window_secs = last_heartbeat.elapsed().as_secs_f64();
                    logger::info(
                        "HID",
                        &format!(
                            "Heartbeat HID: connected=true | stato=ACTIVE (idle={idle_secs}s, pkt={total_packets}) | {heartbeat_frames} frame in {window_secs:.2}s | ultimo frame {:.2} ms | max write {:.2} ms",
                            elapsed_ms(elapsed),
                            elapsed_ms(heartbeat_max_write)
                        ),
                    );
                    last_heartbeat = Instant::now();
                    heartbeat_frames = 0;
                    heartbeat_max_write = Duration::ZERO;
                }
            }
            Err(err_msg) => {
                endpoints = None;
                cached_paths = None;
                needs_full_sync = true;
                last_sent_revision = None;
                last_sent_keys.clear();
                last_sent_bar.clear();
                slot.bump_sync_epoch();
                signal.notify();
                consecutive_failures = consecutive_failures.saturating_add(1);
                let delay = if consecutive_failures <= 1 {
                    RECONNECT_FAST_INTERVAL
                } else {
                    RECONNECT_MAX_INTERVAL
                };
                retry_after = Some(Instant::now() + delay);
                let delay_secs = delay.as_secs();
                logger::error(
                    "HID",
                    &format!(
                        "Connessione persa durante invio frame (retry tra {delay_secs}s): {err_msg}"
                    ),
                );
                {
                    let (mut guard, acquired_at) =
                        lock_state_traced(&state, "set_connection_lost", true);
                    guard.set_connection_status(
                        false,
                        format!("Connessione persa — nuovo tentativo tra {delay_secs}s"),
                        Some(err_msg),
                    );
                    release_state_lock(guard, acquired_at, "set_connection_lost", true);
                }
                last_heartbeat = Instant::now();
                heartbeat_frames = 0;
                heartbeat_max_write = Duration::ZERO;
            }
        }
    }

    release_hardware_and_handles(&mut endpoints, &mut hid_api);
}

fn join_thread_with_timeout(
    handle: Option<JoinHandle<()>>,
    exited: &AtomicBool,
    label: &str,
) {
    if let Some(handle) = handle {
        logger::info(
            "UI",
            &format!(
                "Shutdown HidRenderService: attesa terminazione ordinata {label} (timeout {} ms)...",
                SHUTDOWN_JOIN_TIMEOUT.as_millis()
            ),
        );
        let join_start = Instant::now();
        while !exited.load(Ordering::Acquire) && join_start.elapsed() < SHUTDOWN_JOIN_TIMEOUT {
            thread::sleep(SHUTDOWN_POLL_STEP);
        }

        if exited.load(Ordering::Acquire) {
            match handle.join() {
                Ok(()) => {
                    logger::info(
                        "UI",
                        &format!(
                            "Thread {label} terminato e unito correttamente in {:.2} ms.",
                            elapsed_ms(join_start.elapsed())
                        ),
                    );
                }
                Err(_) => {
                    logger::error(
                        "UI",
                        &format!(
                            "Thread {label} terminato con PANIC durante join (dopo {:.2} ms).",
                            elapsed_ms(join_start.elapsed())
                        ),
                    );
                }
            }
        } else {
            logger::warn(
                "UI",
                &format!(
                    "Thread {label} bloccato in chiamata di sistema dopo {} ms: detach per chiusura immediata.",
                    SHUTDOWN_JOIN_TIMEOUT.as_millis()
                ),
            );
            drop(handle);
        }
    }
}

pub struct HidRenderService {
    running: Arc<AtomicBool>,
    exited: Arc<AtomicBool>,
    io_exited: Arc<AtomicBool>,
    signal: Arc<RenderSignal>,
    slot: Arc<LatestFrameSlot>,
    render_handle: Option<JoinHandle<()>>,
    io_handle: Option<JoinHandle<()>>,
}

impl HidRenderService {
    pub fn start(state: Arc<Mutex<KeyboardState>>) -> Self {
        Self::start_with_telemetry(state, Arc::new(RenderTelemetry::new(60)))
    }

    pub fn start_with_telemetry(
        state: Arc<Mutex<KeyboardState>>,
        telemetry: Arc<RenderTelemetry>,
    ) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let exited = Arc::new(AtomicBool::new(false));
        let io_exited = Arc::new(AtomicBool::new(false));
        let signal = state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .render_signal();
        let slot = Arc::new(LatestFrameSlot::new());

        let render_running = Arc::clone(&running);
        let render_exited = Arc::clone(&exited);
        let render_state = Arc::clone(&state);
        let render_signal = Arc::clone(&signal);
        let render_slot = Arc::clone(&slot);

        logger::info("main", "Creazione thread 'g316x-rgb-render'...");
        let render_handle = match thread::Builder::new()
            .name("g316x-rgb-render".to_string())
            .spawn(move || {
                run_render_thread(
                    render_state,
                    render_running,
                    render_exited,
                    render_signal,
                    render_slot,
                );
            }) {
            Ok(h) => {
                logger::info("main", "Thread 'g316x-rgb-render' creato con successo.");
                Some(h)
            }
            Err(err) => {
                running.store(false, Ordering::Release);
                exited.store(true, Ordering::Release);
                let msg = format!("Impossibile avviare il thread render RGB: {err}");
                logger::error("main", &msg);
                let (mut guard, acquired_at) = lock_state_traced(&state, "spawn_render_error", true);
                guard.set_connection_status(
                    false,
                    "Errore avvio thread render".to_string(),
                    Some(msg),
                );
                release_state_lock(guard, acquired_at, "spawn_render_error", true);
                None
            }
        };

        let io_handle = if running.load(Ordering::Acquire) {
            let io_running = Arc::clone(&running);
            let io_done = Arc::clone(&io_exited);
            let io_state = Arc::clone(&state);
            let io_signal = Arc::clone(&signal);
            let io_slot = Arc::clone(&slot);
            let io_telemetry = Arc::clone(&telemetry);

            logger::info("main", "Creazione thread 'g316x-hid-io'...");
            match thread::Builder::new()
                .name("g316x-hid-io".to_string())
                .spawn(move || {
                    run_io_thread(
                        io_state,
                        io_running,
                        io_done,
                        io_signal,
                        io_slot,
                        io_telemetry,
                    );
                }) {
                Ok(h) => {
                    logger::info("main", "Thread 'g316x-hid-io' creato con successo.");
                    Some(h)
                }
                Err(err) => {
                    running.store(false, Ordering::Release);
                    io_exited.store(true, Ordering::Release);
                    signal.notify();
                    slot.notify_all();
                    let msg = format!("Impossibile avviare il thread backend HID I/O: {err}");
                    logger::error("main", &msg);
                    let (mut guard, acquired_at) = lock_state_traced(&state, "spawn_io_error", true);
                    guard.set_connection_status(
                        false,
                        "Errore avvio thread HID".to_string(),
                        Some(msg),
                    );
                    release_state_lock(guard, acquired_at, "spawn_io_error", true);
                    None
                }
            }
        } else {
            io_exited.store(true, Ordering::Release);
            None
        };

        Self {
            running,
            exited,
            io_exited,
            signal,
            slot,
            render_handle,
            io_handle,
        }
    }

    pub fn signal_handles(&self) -> (Arc<AtomicBool>, Arc<AtomicBool>) {
        (Arc::clone(&self.running), Arc::clone(&self.io_exited))
    }

    pub fn shutdown(&mut self) {
        self.running.store(false, Ordering::Release);
        self.signal.notify();
        self.slot.notify_all();
        let render_handle = self.render_handle.take();
        let io_handle = self.io_handle.take();
        join_thread_with_timeout(render_handle, &self.exited, "g316x-rgb-render");
        join_thread_with_timeout(io_handle, &self.io_exited, "g316x-hid-io");
    }
}

impl Drop for HidRenderService {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{KEYS, LIGHT_BAR_ZONES};

    #[test]
    fn test_power_config_packets_match_js_verbatim() {
        let h4 = build_power_config_packet(60, 300);
        assert_eq!(
            h4,
            [
                0x11, 0xFF, 0x07, 0x7D, 0x01, 0x00, 0x00, 0x00, 0x3C, 0x01, 0x2C, 0x00, 0x00, 0x00,
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            ]
        );

        let h5 = build_power_config_packet(0, 90);
        assert_eq!(
            h5,
            [
                0x11, 0xFF, 0x07, 0x7D, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5A, 0x00, 0x00, 0x00,
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            ]
        );
    }

    #[test]
    fn test_active_handshake_omits_idle_zero_overwrite() {
        let seq = build_active_handshake_sequence(60);
        assert_eq!(seq.len(), 6);
        assert_eq!(
            seq[0].packet,
            HidPacket::Short([0x10, 0xFF, 0x07, 0x3D, 0x00, 0x00, 0x20])
        );
        assert_eq!(
            seq[1].packet,
            HidPacket::Short([0x10, 0xFF, 0x07, 0x5D, 0x00, 0x00, 0x00])
        );
        assert_eq!(
            seq[2].packet,
            HidPacket::Short([0x10, 0xFF, 0x07, 0x5D, 0x01, 0x03, 0x07])
        );
        assert_eq!(
            seq[3].packet,
            HidPacket::Long(build_power_config_packet(60, 300))
        );
        assert_eq!(
            seq[4].packet,
            HidPacket::Short([0x10, 0xFF, 0x07, 0x5D, 0x01, 0x03, 0x05])
        );
        assert_eq!(
            seq[5].packet,
            HidPacket::Short([0x10, 0xFF, 0x07, 0x3D, 0x00, 0x00, 0x01])
        );
    }

    #[test]
    fn test_afk_wake_and_release_sequences() {
        let afk = build_afk_sequence();
        assert_eq!(afk.len(), 4);
        assert_eq!(
            afk[1].packet,
            HidPacket::Long(build_power_config_packet(0, 90))
        );
        assert_eq!(
            afk[2].packet,
            HidPacket::Short([0x10, 0xFF, 0x07, 0x3D, 0x00, 0x00, 0x20])
        );
        assert_eq!(
            afk[3].packet,
            HidPacket::Short([0x10, 0xFF, 0x07, 0x5D, 0x00, 0x00, 0x00])
        );

        let wake = build_wake_sequence(45);
        assert_eq!(wake.len(), 4);
        assert_eq!(
            wake[1].packet,
            HidPacket::Long(build_power_config_packet(45, 300))
        );
        assert_eq!(
            wake[3].packet,
            HidPacket::Short([0x10, 0xFF, 0x07, 0x3D, 0x00, 0x00, 0x01])
        );

        let release = build_release_sequence();
        assert_eq!(release.len(), 4);
        assert_eq!(
            release[1].packet,
            HidPacket::Long(build_power_config_packet(60, 300))
        );
        assert_eq!(
            release[2].packet,
            HidPacket::Short([0x10, 0xFF, 0x07, 0x3D, 0x00, 0x00, 0x20])
        );
        assert_eq!(
            release[3].packet,
            HidPacket::Short([0x10, 0xFF, 0x07, 0x5D, 0x00, 0x00, 0x00])
        );
    }

    #[test]
    fn test_per_key_packet_framing_real_layout() {
        assert_eq!(KEYS.len(), 97);

        let updates: Vec<LedColorUpdate> = KEYS
            .iter()
            .enumerate()
            .map(|(i, k)| LedColorUpdate {
                id: k.id,
                r: (i % 255) as u8,
                g: ((i * 2) % 255) as u8,
                b: ((i * 3) % 255) as u8,
            })
            .collect();

        let packets = build_per_key_packets(&updates);
        assert_eq!(packets.len(), 36);

        assert_eq!(
            &packets[29][..12],
            &[
                0x11, 0xFF, 0x08, 0x1D, 0x61, updates[87].r, updates[87].g, updates[87].b, 0xFF,
                0x00, 0x00, 0x00
            ]
        );
        assert_eq!(
            &packets[30][..12],
            &[
                0x11, 0xFF, 0x08, 0x1D, 0x65, updates[88].r, updates[88].g, updates[88].b, 0xFF,
                0x00, 0x00, 0x00
            ]
        );
        assert_eq!(
            &packets[31][..12],
            &[
                0x11, 0xFF, 0x08, 0x1D, 0x68, updates[89].r, updates[89].g, updates[89].b, 0xFF,
                0x00, 0x00, 0x00
            ]
        );
        assert_eq!(packets[34][4], 0x6F);
        assert_eq!(&packets[34][8..12], &[0xFF, 0x00, 0x00, 0x00]);
        assert_eq!(packets[35], build_commit_packet());
    }

    #[test]
    fn test_light_bar_packet_framing_30_zones() {
        assert_eq!(LIGHT_BAR_ZONES.len(), 30);

        let updates: Vec<LedColorUpdate> = LIGHT_BAR_ZONES
            .iter()
            .enumerate()
            .map(|(i, z)| LedColorUpdate {
                id: z.id,
                r: i as u8,
                g: (i + 10) as u8,
                b: (i + 20) as u8,
            })
            .collect();

        let packets = build_light_bar_packets(&updates);
        assert_eq!(packets.len(), 11);

        for (p_idx, pkt) in packets[..10].iter().enumerate() {
            assert_eq!(&pkt[..4], &[0x11, 0xFF, 0x08, 0x1D]);
            assert_eq!(&pkt[16..20], &[0xFF, 0x00, 0x00, 0x00]);
            let base = p_idx * 3;
            assert_eq!(pkt[4], updates[base].id);
            assert_eq!(pkt[8], updates[base + 1].id);
            assert_eq!(pkt[12], updates[base + 2].id);
        }
        assert_eq!(packets[10], build_commit_packet());
    }

    #[test]
    fn test_shutdown_completes_without_blocking() {
        let running = Arc::new(AtomicBool::new(true));
        let exited = Arc::new(AtomicBool::new(false));
        let io_exited = Arc::new(AtomicBool::new(true));
        let worker_exited = Arc::clone(&exited);

        let handle = thread::spawn(move || {
            let _guard = ExitFlagGuard(worker_exited);
            thread::sleep(Duration::from_secs(10));
        });

        let mut service = HidRenderService {
            running,
            exited,
            io_exited,
            signal: Arc::new(RenderSignal::new()),
            slot: Arc::new(LatestFrameSlot::new()),
            render_handle: Some(handle),
            io_handle: None,
        };
        let start = Instant::now();
        service.shutdown();
        let elapsed = start.elapsed();
        assert!(elapsed >= SHUTDOWN_JOIN_TIMEOUT);
        assert!(elapsed < SHUTDOWN_JOIN_TIMEOUT + Duration::from_secs(1));
    }

    #[test]
    fn test_combined_frame_single_commit_and_special_keys() {
        let keys = vec![
            LedColorUpdate {
                id: 0x61,
                r: 1,
                g: 2,
                b: 3,
            },
            LedColorUpdate {
                id: 0x65,
                r: 10,
                g: 20,
                b: 30,
            },
            LedColorUpdate {
                id: 0x68,
                r: 40,
                g: 50,
                b: 60,
            },
        ];
        let bar = vec![
            LedColorUpdate {
                id: 0xB1,
                r: 70,
                g: 80,
                b: 90,
            },
            LedColorUpdate {
                id: 0xB2,
                r: 100,
                g: 110,
                b: 120,
            },
            LedColorUpdate {
                id: 0xB3,
                r: 130,
                g: 140,
                b: 150,
            },
        ];
        let mut packets = Vec::new();

        build_combined_frame_packets_into(&[], &[], &mut packets);
        assert!(packets.is_empty());

        build_combined_frame_packets_into(&keys, &bar, &mut packets);
        // 3 single-LED special packets (0x61, 0x65, 0x68) + 1 packed bar packet + 1 commit = 5
        assert_eq!(packets.len(), 5);
        assert_eq!(
            &packets[0][..12],
            &[0x11, 0xFF, 0x08, 0x1D, 0x61, 1, 2, 3, 0xFF, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            &packets[1][..12],
            &[0x11, 0xFF, 0x08, 0x1D, 0x65, 10, 20, 30, 0xFF, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            &packets[2][..12],
            &[0x11, 0xFF, 0x08, 0x1D, 0x68, 40, 50, 60, 0xFF, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            &packets[3][..17],
            &[
                0x11, 0xFF, 0x08, 0x1D, 0xB1, 70, 80, 90, 0xB2, 100, 110, 120, 0xB3, 130, 140, 150,
                0xFF
            ]
        );
        let commit_pkt = build_commit_packet();
        let commit_count = packets.iter().filter(|&&p| p == commit_pkt).count();
        assert_eq!(commit_count, 1);
        assert_eq!(packets[4], commit_pkt);
    }

    #[test]
    fn test_diff_skips_unchanged_and_packs_single_key_delta() {
        let prev = vec![
            LedColorUpdate {
                id: 0x01,
                r: 10,
                g: 20,
                b: 30,
            },
            LedColorUpdate {
                id: 0x02,
                r: 40,
                g: 50,
                b: 60,
            },
            LedColorUpdate {
                id: 0x03,
                r: 70,
                g: 80,
                b: 90,
            },
        ];
        let mut diff = Vec::new();
        let mut packets = Vec::new();

        compute_led_diff(&prev, &prev, &mut diff);
        assert!(diff.is_empty());
        build_per_key_packets_into(&diff, &mut packets);
        assert!(packets.is_empty());
        build_light_bar_packets_into(&diff, &mut packets);
        assert!(packets.is_empty());

        let mut curr = prev.clone();
        curr[1] = LedColorUpdate {
            id: 0x02,
            r: 255,
            g: 0,
            b: 128,
        };
        compute_led_diff(&prev, &curr, &mut diff);
        assert_eq!(diff.len(), 1);
        assert_eq!(diff[0], curr[1]);

        build_per_key_packets_into(&diff, &mut packets);
        assert_eq!(packets.len(), 2);
        assert_eq!(
            &packets[0][..12],
            &[0x11, 0xFF, 0x08, 0x1D, 0x02, 255, 0, 128, 0xFF, 0x00, 0x00, 0x00]
        );
        assert_eq!(packets[1], build_commit_packet());
    }

    #[test]
    fn test_diff_preserves_special_led_framing_0x65_and_0x68() {
        let prev = vec![
            LedColorUpdate {
                id: 0x61,
                r: 0,
                g: 0,
                b: 0,
            },
            LedColorUpdate {
                id: 0x65,
                r: 0,
                g: 0,
                b: 0,
            },
            LedColorUpdate {
                id: 0x68,
                r: 0,
                g: 0,
                b: 0,
            },
        ];
        let curr = vec![
            LedColorUpdate {
                id: 0x61,
                r: 1,
                g: 2,
                b: 3,
            },
            LedColorUpdate {
                id: 0x65,
                r: 10,
                g: 20,
                b: 30,
            },
            LedColorUpdate {
                id: 0x68,
                r: 40,
                g: 50,
                b: 60,
            },
        ];

        let mut diff = Vec::new();
        let mut packets = Vec::new();
        compute_led_diff(&prev, &curr, &mut diff);
        assert_eq!(diff.len(), 3);

        build_per_key_packets_into(&diff, &mut packets);
        assert_eq!(packets.len(), 4);
        assert_eq!(
            &packets[0][..12],
            &[0x11, 0xFF, 0x08, 0x1D, 0x61, 1, 2, 3, 0xFF, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            &packets[1][..12],
            &[0x11, 0xFF, 0x08, 0x1D, 0x65, 10, 20, 30, 0xFF, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            &packets[2][..12],
            &[0x11, 0xFF, 0x08, 0x1D, 0x68, 40, 50, 60, 0xFF, 0x00, 0x00, 0x00]
        );
        assert_eq!(packets[3], build_commit_packet());
    }

    #[test]
    fn test_render_signal_wakes_immediately() {
        let signal = Arc::new(RenderSignal::new());
        let seen = signal.current_seq();
        let waiter_signal = Arc::clone(&signal);

        let start = Instant::now();
        let handle = thread::spawn(move || {
            waiter_signal.wait_timeout_since(seen, Duration::from_secs(5))
        });

        thread::sleep(Duration::from_millis(25));
        signal.notify();

        let new_seq = handle.join().expect("waiter thread panicked");
        let elapsed = start.elapsed();
        assert!(new_seq > seen);
        assert!(
            elapsed < Duration::from_millis(500),
            "expected immediate wakeup, took {elapsed:?}"
        );
    }

    #[test]
    fn test_diff_and_packets_turn_off_expired_ripple_leds() {
        let prev_keys = vec![
            LedColorUpdate {
                id: 0x04,
                r: 255,
                g: 80,
                b: 20,
            },
            LedColorUpdate {
                id: 0x05,
                r: 0,
                g: 0,
                b: 0,
            },
            LedColorUpdate {
                id: 0x06,
                r: 120,
                g: 200,
                b: 255,
            },
            LedColorUpdate {
                id: 0x65,
                r: 40,
                g: 180,
                b: 220,
            },
            LedColorUpdate {
                id: 0x68,
                r: 0,
                g: 0,
                b: 0,
            },
        ];
        let prev_bar = vec![
            LedColorUpdate {
                id: 0xB1,
                r: 15,
                g: 190,
                b: 240,
            },
            LedColorUpdate {
                id: 0xB2,
                r: 0,
                g: 0,
                b: 0,
            },
        ];

        let curr_keys: Vec<LedColorUpdate> = prev_keys
            .iter()
            .map(|u| LedColorUpdate {
                id: u.id,
                r: 0,
                g: 0,
                b: 0,
            })
            .collect();
        let curr_bar: Vec<LedColorUpdate> = prev_bar
            .iter()
            .map(|u| LedColorUpdate {
                id: u.id,
                r: 0,
                g: 0,
                b: 0,
            })
            .collect();

        let mut diff_keys = Vec::new();
        let mut diff_bar = Vec::new();
        let mut packets = Vec::new();

        compute_led_diff(&prev_keys, &curr_keys, &mut diff_keys);
        compute_led_diff(&prev_bar, &curr_bar, &mut diff_bar);

        // Every previously-lit LED must transition back to (0, 0, 0); already-black LEDs stay out.
        assert_eq!(
            diff_keys,
            vec![
                LedColorUpdate { id: 0x04, r: 0, g: 0, b: 0 },
                LedColorUpdate { id: 0x06, r: 0, g: 0, b: 0 },
                LedColorUpdate { id: 0x65, r: 0, g: 0, b: 0 },
            ]
        );
        assert_eq!(
            diff_bar,
            vec![LedColorUpdate { id: 0xB1, r: 0, g: 0, b: 0 }]
        );

        build_combined_frame_packets_into(&diff_keys, &diff_bar, &mut packets);

        // Bank A [0x04, 0x06] packs into 1 packet, Bank B [0x65] emits 1 single-LED packet
        // + 1 light-bar packet (0xB1) + 1 commit packet = 4 packets total.
        assert_eq!(packets.len(), 4);
        assert_eq!(
            &packets[0][..13],
            &[0x11, 0xFF, 0x08, 0x1D, 0x04, 0, 0, 0, 0x06, 0, 0, 0, 0xFF]
        );
        assert_eq!(
            &packets[1][..12],
            &[0x11, 0xFF, 0x08, 0x1D, 0x65, 0, 0, 0, 0xFF, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            &packets[2][..12],
            &[0x11, 0xFF, 0x08, 0x1D, 0xB1, 0, 0, 0, 0xFF, 0x00, 0x00, 0x00]
        );
        let commit_pkt = build_commit_packet();
        assert_eq!(packets[3], commit_pkt);
        assert_eq!(packets.iter().filter(|&&p| p == commit_pkt).count(), 1);
    }

    #[test]
    fn test_sparse_diff_respects_hardware_bank_boundaries() {
        let updates = vec![
            LedColorUpdate { id: 0x60, r: 1, g: 2, b: 3 },
            LedColorUpdate { id: 0x65, r: 4, g: 5, b: 6 },
            LedColorUpdate { id: 0x69, r: 7, g: 8, b: 9 },
            LedColorUpdate { id: 0x6A, r: 10, g: 11, b: 12 },
        ];
        let packets = build_per_key_packets(&updates);
        // Bank A: [0x60], Bank B: [0x65], Bank C: [0x69, 0x6A], Commit
        assert_eq!(packets.len(), 4);
        assert_eq!(
            &packets[0][..12],
            &[0x11, 0xFF, 0x08, 0x1D, 0x60, 1, 2, 3, 0xFF, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            &packets[1][..12],
            &[0x11, 0xFF, 0x08, 0x1D, 0x65, 4, 5, 6, 0xFF, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            &packets[2][..13],
            &[0x11, 0xFF, 0x08, 0x1D, 0x69, 7, 8, 9, 0x6A, 10, 11, 12, 0xFF]
        );
        assert_eq!(packets[3], build_commit_packet());
    }

    #[test]
    fn test_fluidity_frame_pacing_and_serialization_benchmark() {
        let _timer = HighResTimerGuard::new();
        let signal = RenderSignal::new();
        let seen_seq = signal.current_seq();

        const PACING_FRAMES: usize = 30;
        let mut frame_ms = Vec::with_capacity(PACING_FRAMES);
        let mut prev = Instant::now();
        let mut target = prev + TARGET_DYNAMIC_INTERVAL;

        for _ in 0..PACING_FRAMES {
            let _ = wait_until_hybrid(&signal, seen_seq, target);
            let now = Instant::now();
            frame_ms.push(now.duration_since(prev).as_secs_f64() * 1000.0);
            prev = now;
            target += TARGET_DYNAMIC_INTERVAL;
        }

        let min_ms = frame_ms.iter().copied().fold(f64::INFINITY, f64::min);
        let max_ms = frame_ms.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mean_ms = frame_ms.iter().sum::<f64>() / frame_ms.len() as f64;
        let jitter_ms = max_ms - min_ms;

        println!(
            "[BENCH] frame_pacing (n={PACING_FRAMES}, target={:.3} ms): mean={mean_ms:.3} ms, min={min_ms:.3} ms, max={max_ms:.3} ms, jitter={jitter_ms:.3} ms",
            TARGET_DYNAMIC_INTERVAL.as_secs_f64() * 1000.0
        );

        assert!(
            (15.5..=19.0).contains(&mean_ms),
            "expected mean frame interval within 15.5..=19.0 ms, got {mean_ms:.3} ms"
        );
        assert!(
            max_ms <= 35.0,
            "expected no frame > 35.0 ms, got max={max_ms:.3} ms"
        );

        // Benchmark 1,000 iterations of snapshot + diff + packet serialization with an active ripple.
        let mut state = KeyboardState::new();
        state.set_all_mode(crate::state::LedMode::ReactiveRipple);
        state.trigger_ripple_key(40); // Space
        state.advance_effects(0.08);

        let mut curr_keys = Vec::with_capacity(KEYS.len());
        let mut curr_bar = Vec::with_capacity(LIGHT_BAR_ZONES.len());
        let prev_keys: Vec<LedColorUpdate> = KEYS
            .iter()
            .map(|k| LedColorUpdate {
                id: k.id,
                r: 0,
                g: 0,
                b: 0,
            })
            .collect();
        let prev_bar: Vec<LedColorUpdate> = LIGHT_BAR_ZONES
            .iter()
            .map(|z| LedColorUpdate {
                id: z.id,
                r: 0,
                g: 0,
                b: 0,
            })
            .collect();
        let mut diff_keys = Vec::with_capacity(KEYS.len());
        let mut diff_bar = Vec::with_capacity(LIGHT_BAR_ZONES.len());
        let mut packets = Vec::with_capacity(48);

        const SERIAL_ITERS: usize = 1000;
        let mut total_us = 0.0_f64;
        let mut max_us = 0.0_f64;
        let mut total_packets = 0usize;

        for _ in 0..SERIAL_ITERS {
            let iter_start = Instant::now();
            state.fill_frame_snapshot(&mut curr_keys, &mut curr_bar);
            compute_led_diff(&prev_keys, &curr_keys, &mut diff_keys);
            compute_led_diff(&prev_bar, &curr_bar, &mut diff_bar);
            build_combined_frame_packets_into(&diff_keys, &diff_bar, &mut packets);
            let us = iter_start.elapsed().as_secs_f64() * 1_000_000.0;
            total_us += us;
            if us > max_us {
                max_us = us;
            }
            total_packets += packets.len();
        }

        let mean_us = total_us / SERIAL_ITERS as f64;
        println!(
            "[BENCH] snapshot+diff+serialize (n={SERIAL_ITERS}, active_ripple): mean={mean_us:.2} us, max={max_us:.2} us, avg_pkts={:.1}",
            total_packets as f64 / SERIAL_ITERS as f64
        );
        assert!(total_packets > SERIAL_ITERS, "expected active ripple to emit packets");
    }

    #[test]
    fn test_diff_isolates_modifier_bank_and_turns_off_all_modifiers() {
        let a_id = KEYS.iter().find(|k| k.name == "A").expect("A key").id;
        let z_id = KEYS.iter().find(|k| k.name == "Z").expect("Z key").id;
        let space_id = KEYS.iter().find(|k| k.name == "Space").expect("Space key").id;

        let prev = vec![
            LedColorUpdate { id: a_id, r: 200, g: 50, b: 10 },
            LedColorUpdate { id: z_id, r: 10, g: 200, b: 50 },
            LedColorUpdate { id: space_id, r: 50, g: 10, b: 200 },
            // All modifiers: LCtrl 0x68, LShift 0x69, LAlt 0x6A, LWin 0x6B,
            // RCtrl 0x6C, RShift 0x6D, RAlt 0x6E, Fn 0x6F.
            LedColorUpdate { id: 0x68, r: 255, g: 0, b: 0 },
            LedColorUpdate { id: 0x69, r: 0, g: 255, b: 0 },
            LedColorUpdate { id: 0x6A, r: 0, g: 0, b: 255 },
            LedColorUpdate { id: 0x6B, r: 255, g: 255, b: 0 },
            LedColorUpdate { id: 0x6C, r: 255, g: 0, b: 255 },
            LedColorUpdate { id: 0x6D, r: 0, g: 255, b: 255 },
            LedColorUpdate { id: 0x6E, r: 128, g: 128, b: 128 },
            LedColorUpdate { id: 0x6F, r: 64, g: 128, b: 255 },
        ];
        let curr: Vec<LedColorUpdate> = prev
            .iter()
            .map(|u| LedColorUpdate {
                id: u.id,
                r: 0,
                g: 0,
                b: 0,
            })
            .collect();

        let mut diff = Vec::new();
        let mut packets = Vec::new();
        compute_led_diff(&prev, &curr, &mut diff);
        assert_eq!(diff.len(), prev.len());

        build_combined_frame_packets_into(&diff, &[], &mut packets);
        assert!(!packets.is_empty());

        let commit_pkt = build_commit_packet();
        assert_eq!(packets.last(), Some(&commit_pkt));
        assert_eq!(packets.iter().filter(|&&p| p == commit_pkt).count(), 1);

        let data_packets = &packets[..packets.len() - 1];
        let mut turned_off_modifiers = std::collections::BTreeMap::new();

        for pkt in data_packets {
            assert_eq!(&pkt[..4], &[0x11, 0xFF, 0x08, 0x1D]);
            let mut ids = Vec::new();
            let mut slot = 4;
            while slot < 17 && pkt[slot] != 0xFF {
                let id = pkt[slot];
                let r = pkt[slot + 1];
                let g = pkt[slot + 2];
                let b = pkt[slot + 3];
                ids.push((id, r, g, b));
                slot += 4;
            }
            assert!(!ids.is_empty(), "empty data packet found");
            assert_eq!(pkt[slot], 0xFF, "missing 0xFF terminator");

            // No data packet may mix IDs <= 0x60 with IDs >= 0x61.
            let has_bank_a = ids.iter().any(|&(id, ..)| id <= 0x60);
            let has_bank_bc = ids.iter().any(|&(id, ..)| id >= 0x61);
            assert!(
                !(has_bank_a && has_bank_bc),
                "packet mixed Bank A (<=0x60) and Bank B/C (>=0x61): {ids:?}"
            );

            // Special keys 0x61, 0x65, 0x68 must be single-LED packets.
            if ids.iter().any(|&(id, ..)| matches!(id, 0x61 | 0x65 | 0x68)) {
                assert_eq!(
                    ids.len(),
                    1,
                    "special LED must be isolated in a single-LED packet: {ids:?}"
                );
            }

            // Record modifier turn-offs (0x68..=0x6F).
            for &(id, r, g, b) in &ids {
                if (0x68..=0x6F).contains(&id) {
                    if id >= 0x69 {
                        assert!(
                            ids.iter().all(|&(other, ..)| other >= 0x69),
                            "Bank C packet must contain only modifiers >= 0x69: {ids:?}"
                        );
                    }
                    turned_off_modifiers.insert(id, (r, g, b));
                }
            }
        }

        for mod_id in 0x68..=0x6F {
            assert_eq!(
                turned_off_modifiers.get(&mod_id),
                Some(&(0, 0, 0)),
                "modifier 0x{mod_id:02X} missing (0, 0, 0) turn-off packet"
            );
        }
    }

    #[test]
    fn test_fixed_group_frame_preserves_original_boundaries() {
        assert_eq!(KEYS.len(), 97);
        assert_eq!(LIGHT_BAR_ZONES.len(), 30);

        let prev_keys: Vec<LedColorUpdate> = KEYS
            .iter()
            .map(|k| LedColorUpdate {
                id: k.id,
                r: 0,
                g: 0,
                b: 0,
            })
            .collect();
        let prev_bar: Vec<LedColorUpdate> = LIGHT_BAR_ZONES
            .iter()
            .map(|z| LedColorUpdate {
                id: z.id,
                r: 0,
                g: 0,
                b: 0,
            })
            .collect();

        let mut packets = Vec::new();

        // 1. Unchanged with send_full = false emits 0 packets.
        build_fixed_group_frame_packets_into(
            &prev_keys,
            &prev_keys,
            &prev_bar,
            &prev_bar,
            false,
            &mut packets,
        );
        assert!(packets.is_empty());

        // 2. Full sync emits 35 key packets + 10 bar packets + 1 commit = 46 packets.
        build_fixed_group_frame_packets_into(
            &prev_keys,
            &prev_keys,
            &prev_bar,
            &prev_bar,
            true,
            &mut packets,
        );
        assert_eq!(packets.len(), 46);
        assert_eq!(packets[45], build_commit_packet());
        assert_eq!(packets[29][4], 0x61);
        assert_eq!(packets[29][8], 0xFF);
        assert_eq!(packets[30][4], 0x65);
        assert_eq!(packets[30][8], 0xFF);
        assert_eq!(packets[31][4], 0x68);
        assert_eq!(packets[31][8], 0xFF);

        // 3. Single key change emits ONLY its exact original fixed 3-LED group + commit.
        let mut curr_keys = prev_keys.clone();
        curr_keys[4] = LedColorUpdate {
            id: KEYS[4].id,
            r: 255,
            g: 128,
            b: 64,
        };
        build_fixed_group_frame_packets_into(
            &prev_keys,
            &curr_keys,
            &prev_bar,
            &prev_bar,
            false,
            &mut packets,
        );
        assert_eq!(packets.len(), 2);
        assert_eq!(packets[0][4], KEYS[3].id);
        assert_eq!(packets[0][8], KEYS[4].id);
        assert_eq!(&packets[0][9..12], &[255, 128, 64]);
        assert_eq!(packets[0][12], KEYS[5].id);
        assert_eq!(packets[0][16], 0xFF);
        assert_eq!(packets[1], build_commit_packet());

        // 4. Change in special group (0x65) emits all 3 single-LED packets + commit.
        let mut special_keys = prev_keys.clone();
        special_keys[88] = LedColorUpdate {
            id: KEYS[88].id,
            r: 10,
            g: 20,
            b: 30,
        };
        build_fixed_group_frame_packets_into(
            &prev_keys,
            &special_keys,
            &prev_bar,
            &prev_bar,
            false,
            &mut packets,
        );
        assert_eq!(packets.len(), 4);
        assert_eq!(packets[0][4], 0x61);
        assert_eq!(packets[0][8], 0xFF);
        assert_eq!(packets[1][4], 0x65);
        assert_eq!(&packets[1][5..8], &[10, 20, 30]);
        assert_eq!(packets[1][8], 0xFF);
        assert_eq!(packets[2][4], 0x68);
        assert_eq!(packets[2][8], 0xFF);
        assert_eq!(packets[3], build_commit_packet());
    }

    fn parse_data_packet_leds(pkt: &[u8; 20]) -> Vec<(u8, u8, u8, u8)> {
        assert_eq!(
            &pkt[..4],
            &[0x11, 0xFF, 0x08, 0x1D],
            "expected HID++ per-key data header 11 ff 08 1d"
        );
        let mut leds = Vec::new();
        let mut slot = 4;
        while slot < 17 && pkt[slot] != 0xFF {
            leds.push((pkt[slot], pkt[slot + 1], pkt[slot + 2], pkt[slot + 3]));
            slot += 4;
        }
        assert!(!leds.is_empty(), "empty HID++ data packet");
        assert_eq!(pkt[slot], 0xFF, "missing 0xFF terminator in data packet");
        leds
    }

    fn assert_fixed_group_boundaries(data_packets: &[[u8; 20]]) {
        let valid_key_slices: Vec<Vec<u8>> = KEYS
            .chunks(3)
            .map(|c| c.iter().map(|k| k.id).collect())
            .collect();
        let valid_bar_slices: Vec<Vec<u8>> = LIGHT_BAR_ZONES
            .chunks(3)
            .map(|c| c.iter().map(|z| z.id).collect())
            .collect();

        for pkt in data_packets {
            let leds = parse_data_packet_leds(pkt);
            let ids: Vec<u8> = leds.iter().map(|&(id, ..)| id).collect();
            if ids.len() == 1 && is_special_single_led(ids[0]) {
                assert_eq!(pkt[8], 0xFF, "special single-LED packet must terminate at byte 8");
                continue;
            }
            let matches_key_chunk = valid_key_slices.iter().any(|s| s == &ids);
            let matches_bar_chunk = valid_bar_slices.iter().any(|s| s == &ids);
            assert!(
                matches_key_chunk || matches_bar_chunk,
                "packet IDs {ids:02X?} do not match any fixed 3-LED slice from KEYS/LIGHT_BAR_ZONES"
            );
        }
    }

    fn has_nonzero_rgb(data_packets: &[[u8; 20]]) -> bool {
        data_packets.iter().any(|pkt| {
            parse_data_packet_leds(pkt)
                .into_iter()
                .any(|(_, r, g, b)| r != 0 || g != 0 || b != 0)
        })
    }

    #[test]
    fn test_reactive_ripple_raw_hid_payload_changes_and_commits() {
        let mut state = KeyboardState::new();
        state.set_all_mode(crate::state::LedMode::ReactiveRipple);

        let mut init_keys = Vec::with_capacity(KEYS.len());
        let mut init_bar = Vec::with_capacity(LIGHT_BAR_ZONES.len());
        let mut init_packets = Vec::new();
        state.fill_frame_snapshot(&mut init_keys, &mut init_bar);
        build_fixed_group_frame_packets_into(
            &[],
            &init_keys,
            &[],
            &init_bar,
            true,
            &mut init_packets,
        );
        assert_eq!(init_packets.last(), Some(&build_commit_packet()));

        // Trigger Space (index 40) and capture frame 1 (t = 0).
        state.trigger_ripple_key(40);
        let mut frame1_keys = Vec::with_capacity(KEYS.len());
        let mut frame1_bar = Vec::with_capacity(LIGHT_BAR_ZONES.len());
        let mut frame1_packets = Vec::new();
        state.fill_frame_snapshot(&mut frame1_keys, &mut frame1_bar);
        build_fixed_group_frame_packets_into(
            &init_keys,
            &frame1_keys,
            &init_bar,
            &frame1_bar,
            false,
            &mut frame1_packets,
        );

        assert!(
            frame1_packets.len() >= 2,
            "frame 1 must emit at least one data packet plus commit"
        );
        assert_eq!(frame1_packets.last(), Some(&build_commit_packet()));
        let f1_data = &frame1_packets[..frame1_packets.len() - 1];
        assert_fixed_group_boundaries(f1_data);
        assert!(
            has_nonzero_rgb(f1_data),
            "frame 1 raw HID++ data packets must contain non-zero RGB bytes"
        );

        // Advance 0.20s and capture frame 2 (t = 0.20s).
        state.advance_effects(0.20);
        let mut frame2_keys = Vec::with_capacity(KEYS.len());
        let mut frame2_bar = Vec::with_capacity(LIGHT_BAR_ZONES.len());
        let mut frame2_packets = Vec::new();
        state.fill_frame_snapshot(&mut frame2_keys, &mut frame2_bar);
        build_fixed_group_frame_packets_into(
            &frame1_keys,
            &frame2_keys,
            &frame1_bar,
            &frame2_bar,
            false,
            &mut frame2_packets,
        );

        assert!(
            frame2_packets.len() >= 2,
            "frame 2 must emit at least one data packet plus commit"
        );
        assert_eq!(frame2_packets.last(), Some(&build_commit_packet()));
        let f2_data = &frame2_packets[..frame2_packets.len() - 1];
        assert_fixed_group_boundaries(f2_data);
        assert!(
            has_nonzero_rgb(f2_data),
            "frame 2 raw HID++ data packets must contain non-zero RGB bytes"
        );
        assert_ne!(
            frame1_packets, frame2_packets,
            "raw HID++ payloads must change between ripple frame 1 (t=0) and frame 2 (t=0.20s)"
        );
    }

    #[test]
    fn test_starlight_raw_hid_payload_changes_and_commits() {
        let mut state = KeyboardState::new();
        state.set_all_mode(crate::state::LedMode::Starlight);

        let mut prev_keys = Vec::with_capacity(KEYS.len());
        let mut prev_bar = Vec::with_capacity(LIGHT_BAR_ZONES.len());
        let mut curr_keys = Vec::with_capacity(KEYS.len());
        let mut curr_bar = Vec::with_capacity(LIGHT_BAR_ZONES.len());
        let mut packets = Vec::new();

        state.fill_frame_snapshot(&mut prev_keys, &mut prev_bar);
        build_fixed_group_frame_packets_into(
            &[],
            &prev_keys,
            &[],
            &prev_bar,
            true,
            &mut packets,
        );
        assert!(packets.len() >= 2);
        assert_eq!(packets.last(), Some(&build_commit_packet()));
        assert!(
            has_nonzero_rgb(&packets[..packets.len() - 1]),
            "initial starlight frame must contain non-zero RGB bytes"
        );

        let mut frame_snapshots: Vec<Vec<[u8; 20]>> = Vec::with_capacity(3);
        for step in 1..=3 {
            // Advance 0.25s across realistic 50 ms ticks so newly spawned stars
            // age past birth_secs (age=0 -> sin²(0)=0) and visibly fade.
            for _ in 0..5 {
                state.advance_effects(0.05);
            }
            state.fill_frame_snapshot(&mut curr_keys, &mut curr_bar);
            build_fixed_group_frame_packets_into(
                &prev_keys,
                &curr_keys,
                &prev_bar,
                &curr_bar,
                false,
                &mut packets,
            );

            assert!(
                packets.len() >= 2,
                "starlight frame {step} must emit data packets plus commit"
            );
            assert_eq!(
                packets.last(),
                Some(&build_commit_packet()),
                "starlight frame {step} must end with commit 11 ff 08 7d"
            );
            let data = &packets[..packets.len() - 1];
            assert_fixed_group_boundaries(data);
            assert!(
                has_nonzero_rgb(data),
                "starlight frame {step} must contain non-zero RGB bytes"
            );
            frame_snapshots.push(packets.clone());

            std::mem::swap(&mut prev_keys, &mut curr_keys);
            std::mem::swap(&mut prev_bar, &mut curr_bar);
        }

        assert_ne!(
            frame_snapshots[0], frame_snapshots[1],
            "raw HID++ payloads must change between starlight frame 1 and frame 2"
        );
        assert_ne!(
            frame_snapshots[1], frame_snapshots[2],
            "raw HID++ payloads must change between starlight frame 2 and frame 3"
        );
    }
}
