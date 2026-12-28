use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use hidapi::{HidApi, HidDevice};

use crate::layout::{
    HID_INTERFACE, HID_USAGE_LONG, HID_USAGE_PAGE, HID_USAGE_SHORT, KEY_COUNT, LIGHT_BAR_COUNT,
    PRODUCT_ID, VENDOR_ID,
};
use crate::logger;
use crate::state::{KeyboardState, LedColorUpdate, RenderSignal, MIN_AFK_TIMEOUT_SECS};
use crate::win_platform;

const STATIC_IDLE_POLL_INTERVAL: Duration = Duration::from_millis(250);
const DYNAMIC_FAST_FRAME_INTERVAL: Duration = Duration::from_millis(16);
const DYNAMIC_FULL_FRAME_INTERVAL: Duration = Duration::from_millis(33);
const AFK_POLL_INTERVAL: Duration = Duration::from_millis(50);
const RECONNECT_FAST_INTERVAL: Duration = Duration::from_secs(1);
const RECONNECT_MAX_INTERVAL: Duration = Duration::from_secs(2);
const RECONNECT_POLL_STEP: Duration = Duration::from_millis(100);
const HANDSHAKE_STEP_DELAY: Duration = Duration::from_millis(25);
const HANDSHAKE_READ_TIMEOUT_MS: i32 = 25;
const HANDSHAKE_FINAL_DELAY: Duration = Duration::from_millis(100);
const WAKE_SETTLE_DELAY: Duration = Duration::from_millis(50);
const RELEASE_SETTLE_DELAY: Duration = Duration::from_millis(50);
const DATA_PACKET_DELAY: Duration = Duration::from_millis(1);
const COMMIT_SETTLE_DELAY: Duration = Duration::from_millis(4);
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

    for chunk in updates.chunks(3) {
        let special_group = chunk.iter().any(|u| u.id == 0x65 || u.id == 0x68);

        if special_group {
            for special in chunk {
                let mut pkt = [0u8; 20];
                pkt[0] = 0x11;
                pkt[1] = 0xFF;
                pkt[2] = 0x08;
                pkt[3] = 0x1D;
                pkt[4] = special.id;
                pkt[5] = special.r;
                pkt[6] = special.g;
                pkt[7] = special.b;
                pkt[8] = 0xFF;
                out.push(pkt);
            }
            continue;
        }

        out.push(pack_led_group(chunk));
    }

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

    for chunk in updates.chunks(3) {
        out.push(pack_led_group(chunk));
    }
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
    let mut buf = [0u8; 20];
    let mut drained: usize = 0;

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

        let write_start = Instant::now();
        let write_res = long_ep.write(packet);
        let write_elapsed = write_start.elapsed();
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
                    thread::sleep(COMMIT_SETTLE_DELAY);
                    drain_long_ack_buffer(long_ep, context, trace_packets);
                } else {
                    thread::sleep(DATA_PACKET_DELAY);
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
    key_updates: &[LedColorUpdate],
    bar_updates: &[LedColorUpdate],
    packet_buf: &mut Vec<[u8; 20]>,
    trace_packets: bool,
) -> Result<(Duration, usize), String> {
    let mut max_write = Duration::ZERO;
    let mut total_packets: usize = 0;

    if !key_updates.is_empty() {
        build_per_key_packets_into(key_updates, packet_buf);
        total_packets = total_packets.saturating_add(packet_buf.len());
        let key_max =
            send_packet_sequence(&endpoints.long_ep, packet_buf, "per-key", trace_packets)?;
        max_write = max_write.max(key_max);
    }

    if !bar_updates.is_empty() {
        build_light_bar_packets_into(bar_updates, packet_buf);
        total_packets = total_packets.saturating_add(packet_buf.len());
        let bar_max =
            send_packet_sequence(&endpoints.long_ep, packet_buf, "light bar", trace_packets)?;
        max_write = max_write.max(bar_max);
    }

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

struct TickMeta {
    reconnect_requested: bool,
    afk_enabled: bool,
    afk_timeout_secs: u16,
    has_rainbow: bool,
    config_revision: u64,
    snapshot_taken: bool,
}

fn run_worker(
    state: Arc<Mutex<KeyboardState>>,
    running: Arc<AtomicBool>,
    exited: Arc<AtomicBool>,
    signal: Arc<RenderSignal>,
) {
    let _exit_guard = ExitFlagGuard(exited);
    logger::info("HID", "Thread HID++ avviato.");

    let mut hid_api: Option<HidApi> = None;
    let mut cached_paths: Option<(CString, CString)> = None;
    let mut last_vhf_detected = false;
    let mut endpoints: Option<HidEndpoints> = None;
    let mut last_tick = Instant::now();
    let mut retry_cooldown = Duration::ZERO;
    let mut consecutive_failures: u32 = 0;
    let mut frames_since_connect: u64 = 0;
    let mut last_heartbeat = Instant::now();
    let mut heartbeat_frames: u64 = 0;
    let mut heartbeat_max_write = Duration::ZERO;
    let mut is_afk = false;
    let mut applied_firmware_idle_secs: u16 = DEFAULT_ONBOARD_IDLE_SECS;
    let mut needs_full_sync = true;
    let mut last_sent_revision: Option<u64> = None;

    let mut curr_keys: Vec<LedColorUpdate> = Vec::with_capacity(KEY_COUNT);
    let mut curr_bar: Vec<LedColorUpdate> = Vec::with_capacity(LIGHT_BAR_COUNT);
    let mut last_sent_keys: Vec<LedColorUpdate> = Vec::with_capacity(KEY_COUNT);
    let mut last_sent_bar: Vec<LedColorUpdate> = Vec::with_capacity(LIGHT_BAR_COUNT);
    let mut dirty_keys: Vec<LedColorUpdate> = Vec::with_capacity(KEY_COUNT);
    let mut dirty_bar: Vec<LedColorUpdate> = Vec::with_capacity(LIGHT_BAR_COUNT);
    let mut packet_buf: Vec<[u8; 20]> = Vec::with_capacity(40);

    while running.load(Ordering::Acquire) {
        let seen_seq = signal.current_seq();
        let tick_start = Instant::now();
        let dt_secs = tick_start.saturating_duration_since(last_tick).as_secs_f32();
        last_tick = tick_start;

        let idle_dur = win_platform::system_idle_duration().unwrap_or(Duration::ZERO);
        let idle_secs = idle_dur.as_secs();

        let heartbeat_due = last_heartbeat.elapsed() >= HEARTBEAT_INTERVAL;
        let trace_this_frame =
            (!is_afk && endpoints.is_some() && frames_since_connect == 0) || heartbeat_due;

        let meta = {
            let (mut guard, acquired_at) =
                lock_state_traced(&state, "tick_snapshot", trace_this_frame);
            guard.advance_rainbow(dt_secs);
            let reconnect_requested = guard.take_reconnect_request();
            let afk_enabled = guard.afk_enabled();
            let afk_timeout_secs = guard.afk_timeout_secs();
            let has_rainbow = guard.has_any_rainbow();
            let config_revision = guard.config_revision();
            let effective_idle = effective_firmware_idle_secs(afk_enabled, afk_timeout_secs);
            let should_be_afk =
                afk_enabled && idle_dur >= Duration::from_secs(afk_timeout_secs as u64);
            guard.set_activity_status(should_be_afk, idle_secs);

            let can_skip_snapshot = endpoints.is_some()
                && !is_afk
                && !should_be_afk
                && !reconnect_requested
                && !has_rainbow
                && !needs_full_sync
                && last_sent_revision == Some(config_revision)
                && effective_idle == applied_firmware_idle_secs;

            if !can_skip_snapshot {
                guard.fill_frame_snapshot(&mut curr_keys, &mut curr_bar);
            }
            release_state_lock(guard, acquired_at, "tick_snapshot", trace_this_frame);
            TickMeta {
                reconnect_requested,
                afk_enabled,
                afk_timeout_secs,
                has_rainbow,
                config_revision,
                snapshot_taken: !can_skip_snapshot,
            }
        };

        let effective_idle = effective_firmware_idle_secs(meta.afk_enabled, meta.afk_timeout_secs);
        let should_be_afk =
            meta.afk_enabled && idle_dur >= Duration::from_secs(meta.afk_timeout_secs as u64);

        if meta.reconnect_requested {
            logger::info("HID", "Riconnessione manuale richiesta dall'utente.");
            endpoints = None;
            needs_full_sync = true;
            last_sent_revision = None;
            last_sent_keys.clear();
            last_sent_bar.clear();
            retry_cooldown = Duration::ZERO;
            consecutive_failures = 0;
        }

        // Handle ACTIVE <-> AFK transitions explicitly.
        if !is_afk && should_be_afk {
            logger::info(
                "HID",
                &format!(
                    "Transizione stato attivita: ACTIVE -> AFK (inattivo da {:.1}s >= soglia {}s)",
                    idle_dur.as_secs_f32(),
                    meta.afk_timeout_secs
                ),
            );
            if let Some(ep) = endpoints.as_ref() {
                let afk_seq = build_afk_sequence();
                if let Err(err_msg) = run_step_sequence(ep, &afk_seq, "AFK ENTER", Duration::ZERO) {
                    logger::error("HID", &format!("Errore transizione AFK: {err_msg}"));
                    endpoints = None;
                    cached_paths = None;
                    retry_cooldown = RECONNECT_FAST_INTERVAL;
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
                    "Transizione stato attivita: AFK -> ACTIVE (input rilevato, idle={} ms)",
                    idle_dur.as_millis()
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
                        retry_cooldown = RECONNECT_FAST_INTERVAL;
                    }
                }
            }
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
            signal.wait_timeout_since(seen_seq, AFK_POLL_INTERVAL);
            continue;
        }

        if endpoints.is_none() && retry_cooldown.is_zero() {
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
                    retry_cooldown = delay;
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
                        retry_cooldown = RECONNECT_FAST_INTERVAL;
                    }
                }
            }
        }

        let Some(ep) = endpoints.as_ref() else {
            retry_cooldown = retry_cooldown.saturating_sub(RECONNECT_POLL_STEP);
            if heartbeat_due {
                let window_secs = last_heartbeat.elapsed().as_secs_f64();
                logger::info(
                    "HID",
                    &format!(
                        "Heartbeat HID: connected=false | stato=ACTIVE | retry_cooldown={:.2}s | finestra={window_secs:.2}s",
                        retry_cooldown.as_secs_f64()
                    ),
                );
                last_heartbeat = Instant::now();
                heartbeat_frames = 0;
                heartbeat_max_write = Duration::ZERO;
            }
            signal.wait_timeout_since(seen_seq, RECONNECT_POLL_STEP);
            continue;
        };

        // Static and fully synced: skip snapshot and diffing entirely.
        if !meta.snapshot_taken {
            if heartbeat_due {
                let window_secs = last_heartbeat.elapsed().as_secs_f64();
                logger::info(
                    "HID",
                    &format!(
                        "Heartbeat HID: connected=true | stato=ACTIVE (idle={idle_secs}s, rev={}, static invariato, rainbow=false) | {heartbeat_frames} frame in {window_secs:.2}s",
                        meta.config_revision
                    ),
                );
                last_heartbeat = Instant::now();
                heartbeat_frames = 0;
                heartbeat_max_write = Duration::ZERO;
            }
            signal.wait_timeout_since(seen_seq, STATIC_IDLE_POLL_INTERVAL);
            continue;
        }

        let send_full = needs_full_sync
            || last_sent_keys.len() != curr_keys.len()
            || last_sent_bar.len() != curr_bar.len();

        let (keys_to_send, bar_to_send) = if send_full {
            (curr_keys.as_slice(), curr_bar.as_slice())
        } else {
            compute_led_diff(&last_sent_keys, &curr_keys, &mut dirty_keys);
            compute_led_diff(&last_sent_bar, &curr_bar, &mut dirty_bar);
            (dirty_keys.as_slice(), dirty_bar.as_slice())
        };

        if keys_to_send.is_empty() && bar_to_send.is_empty() {
            last_sent_revision = Some(meta.config_revision);
            if heartbeat_due {
                let window_secs = last_heartbeat.elapsed().as_secs_f64();
                logger::info(
                    "HID",
                    &format!(
                        "Heartbeat HID: connected=true | stato=ACTIVE (idle={idle_secs}s, rev={}, diff vuoto, rainbow={}) | {heartbeat_frames} frame in {window_secs:.2}s",
                        meta.config_revision,
                        meta.has_rainbow
                    ),
                );
                last_heartbeat = Instant::now();
                heartbeat_frames = 0;
                heartbeat_max_write = Duration::ZERO;
            }
            let wait_interval = if meta.has_rainbow {
                DYNAMIC_FAST_FRAME_INTERVAL
            } else {
                STATIC_IDLE_POLL_INTERVAL
            };
            let elapsed = tick_start.elapsed();
            if elapsed < wait_interval {
                signal.wait_timeout_since(seen_seq, wait_interval - elapsed);
            }
            continue;
        }

        match send_frame(
            ep,
            keys_to_send,
            bar_to_send,
            &mut packet_buf,
            trace_this_frame,
        ) {
            Ok((max_write, total_packets)) => {
                last_sent_keys.clear();
                last_sent_keys.extend_from_slice(&curr_keys);
                last_sent_bar.clear();
                last_sent_bar.extend_from_slice(&curr_bar);
                needs_full_sync = false;
                last_sent_revision = Some(meta.config_revision);
                frames_since_connect = frames_since_connect.saturating_add(1);
                heartbeat_frames = heartbeat_frames.saturating_add(1);
                if max_write > heartbeat_max_write {
                    heartbeat_max_write = max_write;
                }
                {
                    let (mut guard, acquired_at) =
                        lock_state_traced(&state, "increment_frames", trace_this_frame);
                    guard.increment_frames_sent();
                    release_state_lock(guard, acquired_at, "increment_frames", trace_this_frame);
                }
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
                let frame_interval = if !meta.has_rainbow {
                    STATIC_IDLE_POLL_INTERVAL
                } else if total_packets <= 12 {
                    DYNAMIC_FAST_FRAME_INTERVAL
                } else {
                    DYNAMIC_FULL_FRAME_INTERVAL
                };
                if elapsed < frame_interval {
                    signal.wait_timeout_since(seen_seq, frame_interval - elapsed);
                }
            }
            Err(err_msg) => {
                endpoints = None;
                cached_paths = None;
                needs_full_sync = true;
                last_sent_revision = None;
                last_sent_keys.clear();
                last_sent_bar.clear();
                consecutive_failures = consecutive_failures.saturating_add(1);
                let delay = if consecutive_failures <= 1 {
                    RECONNECT_FAST_INTERVAL
                } else {
                    RECONNECT_MAX_INTERVAL
                };
                retry_cooldown = delay;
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
                signal.wait_timeout_since(seen_seq, RECONNECT_POLL_STEP);
            }
        }
    }

    release_hardware_and_handles(&mut endpoints, &mut hid_api);
}

pub struct HidRenderService {
    running: Arc<AtomicBool>,
    exited: Arc<AtomicBool>,
    signal: Arc<RenderSignal>,
    handle: Option<JoinHandle<()>>,
}

impl HidRenderService {
    pub fn start(state: Arc<Mutex<KeyboardState>>) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let exited = Arc::new(AtomicBool::new(false));
        let signal = state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .render_signal();
        let worker_running = Arc::clone(&running);
        let worker_exited = Arc::clone(&exited);
        let worker_state = Arc::clone(&state);
        let worker_signal = Arc::clone(&signal);

        logger::info("main", "Creazione thread 'g316x-hid-render'...");
        let handle = match thread::Builder::new()
            .name("g316x-hid-render".to_string())
            .spawn(move || {
                run_worker(worker_state, worker_running, worker_exited, worker_signal);
            }) {
            Ok(h) => {
                logger::info("main", "Thread 'g316x-hid-render' creato con successo.");
                Some(h)
            }
            Err(err) => {
                running.store(false, Ordering::Release);
                exited.store(true, Ordering::Release);
                let msg = format!("Impossibile avviare il thread backend HID: {err}");
                logger::error("main", &msg);
                let (mut guard, acquired_at) = lock_state_traced(&state, "spawn_error", true);
                guard.set_connection_status(
                    false,
                    "Errore avvio thread HID".to_string(),
                    Some(msg),
                );
                release_state_lock(guard, acquired_at, "spawn_error", true);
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
            logger::info(
                "UI",
                &format!(
                    "Shutdown HidRenderService: attesa terminazione ordinata e rilascio lock HID++ (timeout {} ms)...",
                    SHUTDOWN_JOIN_TIMEOUT.as_millis()
                ),
            );
            let join_start = Instant::now();
            while !self.exited.load(Ordering::Acquire)
                && join_start.elapsed() < SHUTDOWN_JOIN_TIMEOUT
            {
                thread::sleep(SHUTDOWN_POLL_STEP);
            }

            if self.exited.load(Ordering::Acquire) {
                match handle.join() {
                    Ok(()) => {
                        logger::info(
                            "UI",
                            &format!(
                                "Thread HID++ terminato e unito correttamente in {:.2} ms.",
                                elapsed_ms(join_start.elapsed())
                            ),
                        );
                    }
                    Err(_) => {
                        logger::error(
                            "UI",
                            &format!(
                                "Thread HID++ terminato con PANIC durante join (dopo {:.2} ms).",
                                elapsed_ms(join_start.elapsed())
                            ),
                        );
                    }
                }
            } else {
                logger::warn(
                    "UI",
                    &format!(
                        "Thread HID++ bloccato in chiamata di sistema dopo {} ms: detach per chiusura immediata.",
                        SHUTDOWN_JOIN_TIMEOUT.as_millis()
                    ),
                );
                drop(handle);
            }
        }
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
        let worker_exited = Arc::clone(&exited);

        let handle = thread::spawn(move || {
            let _guard = ExitFlagGuard(worker_exited);
            thread::sleep(Duration::from_secs(10));
        });

        let mut service = HidRenderService {
            running,
            exited,
            signal: Arc::new(RenderSignal::new()),
            handle: Some(handle),
        };
        let start = Instant::now();
        service.shutdown();
        let elapsed = start.elapsed();
        assert!(elapsed >= SHUTDOWN_JOIN_TIMEOUT);
        assert!(elapsed < SHUTDOWN_JOIN_TIMEOUT + Duration::from_secs(1));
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
}
