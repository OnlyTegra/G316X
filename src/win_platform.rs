use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use crate::logger;

const CTRL_C_EVENT: u32 = 0;
const CTRL_BREAK_EVENT: u32 = 1;
const CTRL_CLOSE_EVENT: u32 = 2;
const CTRL_SHUTDOWN_WAIT: Duration = Duration::from_millis(2500);
const CTRL_SHUTDOWN_POLL_STEP: Duration = Duration::from_millis(20);

#[repr(C)]
struct LastInputInfo {
    cb_size: u32,
    dw_time: u32,
}

#[repr(C)]
struct SystemTimeWin {
    w_year: u16,
    w_month: u16,
    w_day_of_week: u16,
    w_day: u16,
    w_hour: u16,
    w_minute: u16,
    w_second: u16,
    w_milliseconds: u16,
}

#[link(name = "user32")]
extern "system" {
    fn GetLastInputInfo(plii: *mut LastInputInfo) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetTickCount() -> u32;
    fn GetLocalTime(lp_system_time: *mut SystemTimeWin);
    fn SetConsoleCtrlHandler(
        handler_routine: Option<unsafe extern "system" fn(u32) -> i32>,
        add: i32,
    ) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: *mut std::ffi::c_void,
        lp_operation: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show_cmd: i32,
    ) -> isize;
}

/// Opens an external HTTP/HTTPS URL in the user's default browser via Win32 `ShellExecuteW`.
pub fn open_external_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return Err(format!("URL non supportato (ammessi solo http/https): {trimmed}"));
    }

    let op: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let target: Vec<u16> = trimmed.encode_utf16().chain(std::iter::once(0)).collect();
    const SW_SHOW: i32 = 5;

    // SAFETY: `op` and `target` are valid null-terminated UTF-16 strings that outlive the call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOW,
        )
    };
    if result > 32 {
        Ok(())
    } else {
        Err(format!("Impossibile aprire il link '{trimmed}' (codice ShellExecuteW {result})."))
    }
}

/// Returns the current local wall-clock time formatted as `HH:MM:SS`.
pub fn local_time_hms() -> String {
    let mut st = SystemTimeWin {
        w_year: 0,
        w_month: 0,
        w_day_of_week: 0,
        w_day: 0,
        w_hour: 0,
        w_minute: 0,
        w_second: 0,
        w_milliseconds: 0,
    };
    unsafe { GetLocalTime(&mut st) };
    format!("{:02}:{:02}:{:02}", st.w_hour, st.w_minute, st.w_second)
}

struct CtrlSignals {
    running: Arc<AtomicBool>,
    exited: Arc<AtomicBool>,
}

static CTRL_SIGNALS: OnceLock<CtrlSignals> = OnceLock::new();

/// Returns how long the Windows user session has been idle (no keyboard or mouse input).
/// Uses `GetLastInputInfo` + `GetTickCount`, avoiding hooks and input latency.
pub fn system_idle_duration() -> Option<Duration> {
    let mut lii = LastInputInfo {
        cb_size: std::mem::size_of::<LastInputInfo>() as u32,
        dw_time: 0,
    };

    let ok = unsafe { GetLastInputInfo(&mut lii) };
    if ok == 0 {
        return None;
    }

    let now_tick = unsafe { GetTickCount() };
    let idle_ms = now_tick.wrapping_sub(lii.dw_time);
    Some(Duration::from_millis(idle_ms as u64))
}

unsafe extern "system" fn ctrl_handler(ctrl_type: u32) -> i32 {
    if !matches!(ctrl_type, CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT) {
        return 0;
    }

    let event_name = match ctrl_type {
        CTRL_C_EVENT => "CTRL_C",
        CTRL_BREAK_EVENT => "CTRL_BREAK",
        CTRL_CLOSE_EVENT => "CTRL_CLOSE",
        _ => "UNKNOWN",
    };

    logger::info(
        "ctrl",
        &format!("Segnale console ricevuto ({event_name}): avvio shutdown ordinato HID++..."),
    );

    if let Some(signals) = CTRL_SIGNALS.get() {
        signals.running.store(false, Ordering::Release);
        let wait_start = Instant::now();
        while !signals.exited.load(Ordering::Acquire) && wait_start.elapsed() < CTRL_SHUTDOWN_WAIT {
            thread::sleep(CTRL_SHUTDOWN_POLL_STEP);
        }

        let elapsed_ms = wait_start.elapsed().as_secs_f64() * 1000.0;
        if signals.exited.load(Ordering::Acquire) {
            logger::info(
                "ctrl",
                &format!(
                    "Thread HID++ terminato e rilasciato prima dell'uscita console ({elapsed_ms:.2} ms)."
                ),
            );
        } else {
            logger::warn(
                "ctrl",
                &format!(
                    "Timeout attesa thread HID++ su segnale {event_name} dopo {elapsed_ms:.2} ms."
                ),
            );
        }
    }

    // Return 0 so Windows proceeds with default termination after our cleanup finishes.
    0
}

/// Registers a Windows console control handler (`Ctrl+C`, `Ctrl+Break`, console close)
/// so the HID++ software lock is explicitly released before process termination.
pub fn install_ctrl_c_handler(running: Arc<AtomicBool>, exited: Arc<AtomicBool>) {
    let _ = CTRL_SIGNALS.set(CtrlSignals { running, exited });
    let ok = unsafe { SetConsoleCtrlHandler(Some(ctrl_handler), 1) };
    if ok != 0 {
        logger::info(
            "main",
            "Handler Ctrl+C / chiusura console installato correttamente.",
        );
    } else {
        logger::warn(
            "main",
            "Impossibile installare il handler console SetConsoleCtrlHandler.",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_idle_duration_returns_some() {
        let idle = system_idle_duration();
        assert!(idle.is_some());
    }

    #[test]
    fn test_local_time_hms_format() {
        let s = local_time_hms();
        assert_eq!(s.len(), 8);
        assert_eq!(&s[2..3], ":");
        assert_eq!(&s[5..6], ":");
    }
}
