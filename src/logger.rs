use std::backtrace::Backtrace;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const LOG_FILE_NAME: &str = "g316x_debug.log";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
    Trace,
}

impl LogLevel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
            Self::Trace => "TRACE",
        }
    }
}

struct DiagnosticLogger {
    start: Instant,
    file: Mutex<Option<File>>,
    path: PathBuf,
}

static LOGGER: OnceLock<DiagnosticLogger> = OnceLock::new();

pub fn default_log_path() -> PathBuf {
    match std::env::current_exe() {
        Ok(exe_path) => match exe_path.parent() {
            Some(dir) => dir.join(LOG_FILE_NAME),
            None => PathBuf::from(LOG_FILE_NAME),
        },
        Err(_) => PathBuf::from(LOG_FILE_NAME),
    }
}

fn open_log_file_at(path: &Path) -> Result<File, std::io::Error> {
    OpenOptions::new().create(true).append(true).open(path)
}

fn open_best_log_file() -> (PathBuf, Option<File>) {
    let primary = default_log_path();
    match open_log_file_at(&primary) {
        Ok(file) => (primary, Some(file)),
        Err(primary_err) => {
            let fallback = PathBuf::from(LOG_FILE_NAME);
            if fallback != primary {
                match open_log_file_at(&fallback) {
                    Ok(file) => {
                        eprintln!(
                            "Avviso logger: impossibile aprire '{}' ({primary_err}); uso '{}'",
                            primary.display(),
                            fallback.display()
                        );
                        (fallback, Some(file))
                    }
                    Err(fallback_err) => {
                        eprintln!(
                            "Avviso logger: impossibile aprire '{}' ({primary_err}) né '{}' ({fallback_err}). Logging su file disabilitato.",
                            primary.display(),
                            fallback.display()
                        );
                        (primary, None)
                    }
                }
            } else {
                eprintln!(
                    "Avviso logger: impossibile aprire '{}' ({primary_err}). Logging su file disabilitato.",
                    primary.display()
                );
                (primary, None)
            }
        }
    }
}

/// Converts a `SystemTime` into `YYYY-MM-DD HH:MM:SS.mmmZ` using Howard Hinnant's
/// civil-from-days integer algorithm (no loops, pure `std`).
pub fn format_utc_timestamp(now: SystemTime) -> String {
    let dur = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let total_secs = dur.as_secs();
    let millis = dur.subsec_millis();

    let days_since_epoch = (total_secs / 86_400) as i64;
    let secs_of_day = total_secs % 86_400;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

fn write_line_and_flush(file_mutex: &Mutex<Option<File>>, line: &str) {
    let mut guard = match file_mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    if let Some(file) = guard.as_mut() {
        let _ = writeln!(file, "{line}");
        let _ = file.flush();
    }
}

fn format_log_line(
    start: Instant,
    level: LogLevel,
    thread_tag: &str,
    message: &str,
) -> String {
    let utc = format_utc_timestamp(SystemTime::now());
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    let tid = thread::current().id();
    let lvl = level.as_str();
    format!("{utc} (+{elapsed_ms:08.1}ms) [{thread_tag} | {tid:?}] [{lvl}] {message}")
}

/// Initializes the global diagnostic logger (idempotent) and writes a session banner.
pub fn init() -> PathBuf {
    let logger = LOGGER.get_or_init(|| {
        let (path, file) = open_best_log_file();
        DiagnosticLogger {
            start: Instant::now(),
            file: Mutex::new(file),
            path,
        }
    });

    let banner = format_log_line(
        logger.start,
        LogLevel::Info,
        "main",
        "========== NUOVA SESSIONE G316 X 98 ==========",
    );
    write_line_and_flush(&logger.file, &banner);
    logger.path.clone()
}

pub fn log(level: LogLevel, thread_tag: &str, message: &str) {
    if let Some(logger) = LOGGER.get() {
        let line = format_log_line(logger.start, level, thread_tag, message);
        write_line_and_flush(&logger.file, &line);
    }
}

pub fn info(thread_tag: &str, message: &str) {
    log(LogLevel::Info, thread_tag, message);
}

pub fn warn(thread_tag: &str, message: &str) {
    log(LogLevel::Warn, thread_tag, message);
}

pub fn error(thread_tag: &str, message: &str) {
    log(LogLevel::Error, thread_tag, message);
}

pub fn trace(thread_tag: &str, message: &str) {
    log(LogLevel::Trace, thread_tag, message);
}

/// Installs a global panic hook that writes thread info, panic message, location,
/// and backtrace directly to `g316x_debug.log` (flushed immediately) and stderr.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|panic_info| {
        let current = thread::current();
        let thread_name = current.name().unwrap_or("unnamed");

        let payload = if let Some(msg) = panic_info.payload().downcast_ref::<&str>() {
            (*msg).to_string()
        } else if let Some(msg) = panic_info.payload().downcast_ref::<String>() {
            msg.clone()
        } else {
            "<payload panic non testuale>".to_string()
        };

        let location = match panic_info.location() {
            Some(loc) => format!("{}:{}:{}", loc.file(), loc.line(), loc.column()),
            None => "<posizione sconosciuta>".to_string(),
        };

        let backtrace = Backtrace::force_capture();
        let full_message = format!(
            "PANIC RILEVATO | messaggio: {payload} | posizione: {location}\nBacktrace:\n{backtrace}"
        );

        log(LogLevel::Error, thread_name, &full_message);
        eprintln!("[PANIC | {thread_name}] {full_message}");
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;

    #[test]
    fn test_format_utc_timestamp_epoch() {
        assert_eq!(
            format_utc_timestamp(UNIX_EPOCH),
            "1970-01-01 00:00:00.000Z"
        );
    }

    #[test]
    fn test_format_utc_timestamp_known_date() {
        // 2026-12-28 00:00:00.500Z = 20815 days since 1970-01-01 + 500ms
        let secs_2026_12_28: u64 = 20_815 * 86_400;
        let ts = UNIX_EPOCH + Duration::new(secs_2026_12_28, 500_000_000);
        assert_eq!(format_utc_timestamp(ts), "2026-12-28 00:00:00.500Z");
    }

    #[test]
    fn test_write_and_flush_to_temp_file() {
        let path = std::env::temp_dir().join("g316x_logger_flush_test.log");
        let _ = fs::remove_file(&path);

        let file = open_log_file_at(&path);
        assert!(file.is_ok());

        let file_mutex = Mutex::new(file.ok());
        let line = format_log_line(Instant::now(), LogLevel::Info, "test", "riga di prova");
        write_line_and_flush(&file_mutex, &line);

        let content = fs::read_to_string(&path);
        let _ = fs::remove_file(&path);
        assert!(content.is_ok());
        let text = content.unwrap_or_default();
        assert!(text.contains("[test |"));
        assert!(text.contains("[INFO] riga di prova"));
    }
}
