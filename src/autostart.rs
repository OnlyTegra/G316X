use std::path::Path;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_DEVELOPER: &str = "Tegra";
/// Centralized URL for the GitHub repository.
pub const GITHUB_REPO_URL: &str = "https://github.com/OnlyTegra/G316X";

pub const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN_VALUE_NAME: &str = "LogitechG316XRGB";
pub const AUTOSTART_ARG: &str = "--minimized";

#[cfg(windows)]
const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
#[cfg(windows)]
const LOG_TAG: &str = "settings";

pub fn format_autostart_command(exe_path: &Path) -> String {
    format!("\"{}\" {}", exe_path.display(), AUTOSTART_ARG)
}

#[cfg(windows)]
mod win_reg {
    use std::ffi::{c_void, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr;

    use super::{
        format_autostart_command, HKEY_CURRENT_USER, LOG_TAG, RUN_KEY_PATH, RUN_VALUE_NAME,
    };
    use crate::logger;

    const KEY_READ: u32 = 0x0002_0019;
    const KEY_SET_VALUE: u32 = 0x0002;
    const REG_OPTION_NON_VOLATILE: u32 = 0x0000_0000;
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;
    const ERROR_SUCCESS: i32 = 0;
    const ERROR_FILE_NOT_FOUND: i32 = 2;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            h_key: isize,
            lp_sub_key: *const u16,
            ul_options: u32,
            sam_desired: u32,
            phk_result: *mut isize,
        ) -> i32;

        fn RegCreateKeyExW(
            h_key: isize,
            lp_sub_key: *const u16,
            reserved: u32,
            lp_class: *const u16,
            dw_options: u32,
            sam_desired: u32,
            lp_security_attributes: *const c_void,
            phk_result: *mut isize,
            lpdw_disposition: *mut u32,
        ) -> i32;

        fn RegQueryValueExW(
            h_key: isize,
            lp_value_name: *const u16,
            lp_reserved: *const u32,
            lp_type: *mut u32,
            lp_data: *mut u8,
            lpcb_data: *mut u32,
        ) -> i32;

        fn RegSetValueExW(
            h_key: isize,
            lp_value_name: *const u16,
            reserved: u32,
            dw_type: u32,
            lp_data: *const u8,
            cb_data: u32,
        ) -> i32;

        fn RegDeleteValueW(h_key: isize, lp_value_name: *const u16) -> i32;

        fn RegCloseKey(h_key: isize) -> i32;
    }

    struct RegKey(isize);

    impl Drop for RegKey {
        fn drop(&mut self) {
            if self.0 != 0 {
                // SAFETY: `self.0` is a valid handle returned by RegOpenKeyExW / RegCreateKeyExW.
                unsafe {
                    let _ = RegCloseKey(self.0);
                }
            }
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    fn extract_command_executable(command: &str) -> &str {
        let trimmed = command.trim();
        if let Some(rest) = trimmed.strip_prefix('"') {
            if let Some(end_quote) = rest.find('"') {
                return rest[..end_quote].trim();
            }
            return rest.trim();
        }
        trimmed.split_whitespace().next().unwrap_or("")
    }

    fn normalize_windows_path(raw: &str) -> String {
        raw.trim()
            .trim_matches('"')
            .replace('/', "\\")
            .to_ascii_lowercase()
    }

    pub(super) fn matches_exe_path(value: &str, current_exe: Option<&Path>) -> bool {
        let Some(exe) = current_exe else {
            return false;
        };
        let cmd_exe = extract_command_executable(value);
        if cmd_exe.is_empty() {
            return false;
        }
        let cmd_norm = normalize_windows_path(cmd_exe);
        let exe_norm = normalize_windows_path(&exe.display().to_string());
        cmd_norm == exe_norm
    }

    pub fn is_autostart_enabled() -> Result<bool, String> {
        let subkey = to_wide_null(RUN_KEY_PATH);
        let value_name = to_wide_null(RUN_VALUE_NAME);

        let mut hkey: isize = 0;
        // SAFETY: Valid null-terminated UTF-16 subkey pointer and valid output pointer.
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_READ,
                &mut hkey,
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        if status != ERROR_SUCCESS {
            return Err(format!(
                "Impossibile aprire la chiave di registro Run (codice {status})."
            ));
        }
        let key = RegKey(hkey);

        let mut value_type: u32 = 0;
        let mut data_len: u32 = 0;
        // SAFETY: Querying required buffer size with null lp_data pointer.
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                value_name.as_ptr(),
                ptr::null(),
                &mut value_type,
                ptr::null_mut(),
                &mut data_len,
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        if status != ERROR_SUCCESS {
            return Err(format!(
                "Impossibile leggere il valore '{RUN_VALUE_NAME}' (codice {status})."
            ));
        }
        if data_len == 0 || (value_type != REG_SZ && value_type != REG_EXPAND_SZ) {
            return Ok(false);
        }

        let word_count = (data_len as usize).div_ceil(2);
        let mut buffer = vec![0u16; word_count];
        let mut actual_bytes = (buffer.len() * 2) as u32;
        // SAFETY: `buffer` is allocated with `actual_bytes` capacity.
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                value_name.as_ptr(),
                ptr::null(),
                &mut value_type,
                buffer.as_mut_ptr() as *mut u8,
                &mut actual_bytes,
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        if status != ERROR_SUCCESS {
            return Err(format!(
                "Errore durante la lettura del valore '{RUN_VALUE_NAME}' (codice {status})."
            ));
        }

        let valid_words = (actual_bytes as usize / 2).min(buffer.len());
        let slice = &buffer[..valid_words];
        let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        let decoded = String::from_utf16_lossy(&slice[..end]);

        let current_exe = std::env::current_exe().ok();
        Ok(matches_exe_path(&decoded, current_exe.as_deref()))
    }

    pub fn set_autostart_enabled(enabled: bool) -> Result<(), String> {
        let subkey = to_wide_null(RUN_KEY_PATH);
        let value_name = to_wide_null(RUN_VALUE_NAME);

        if enabled {
            let exe_path = std::env::current_exe().map_err(|err| {
                format!("Impossibile determinare il percorso dell'eseguibile: {err}")
            })?;
            let command = format_autostart_command(&exe_path);
            let wide_cmd = to_wide_null(&command);

            let mut hkey: isize = 0;
            // SAFETY: Valid null-terminated UTF-16 subkey pointer and valid output handle pointer.
            let status = unsafe {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    subkey.as_ptr(),
                    0,
                    ptr::null(),
                    REG_OPTION_NON_VOLATILE,
                    KEY_SET_VALUE,
                    ptr::null(),
                    &mut hkey,
                    ptr::null_mut(),
                )
            };
            if status != ERROR_SUCCESS {
                return Err(format!(
                    "Impossibile aprire/creare la chiave di registro Run (codice {status})."
                ));
            }
            let key = RegKey(hkey);

            let byte_len = (wide_cmd.len() * std::mem::size_of::<u16>()) as u32;
            // SAFETY: `wide_cmd` is null-terminated UTF-16 with length `byte_len` bytes.
            let status = unsafe {
                RegSetValueExW(
                    key.0,
                    value_name.as_ptr(),
                    0,
                    REG_SZ,
                    wide_cmd.as_ptr() as *const u8,
                    byte_len,
                )
            };
            if status != ERROR_SUCCESS {
                return Err(format!(
                    "Impossibile salvare la voce '{RUN_VALUE_NAME}' nel registro (codice {status})."
                ));
            }

            logger::info(
                LOG_TAG,
                &format!("Avvio automatico Windows abilitato: {RUN_VALUE_NAME} = {command}"),
            );
            Ok(())
        } else {
            let mut hkey: isize = 0;
            // SAFETY: Valid null-terminated UTF-16 subkey pointer and valid output pointer.
            let status = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    subkey.as_ptr(),
                    0,
                    KEY_SET_VALUE,
                    &mut hkey,
                )
            };
            if status == ERROR_FILE_NOT_FOUND {
                logger::info(
                    LOG_TAG,
                    "Avvio automatico Windows già disabilitato (chiave Run non trovata).",
                );
                return Ok(());
            }
            if status != ERROR_SUCCESS {
                return Err(format!(
                    "Impossibile aprire la chiave di registro Run in scrittura (codice {status})."
                ));
            }
            let key = RegKey(hkey);

            // SAFETY: Valid open key handle and null-terminated UTF-16 value name.
            let status = unsafe { RegDeleteValueW(key.0, value_name.as_ptr()) };
            if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
                return Err(format!(
                    "Impossibile rimuovere la voce '{RUN_VALUE_NAME}' dal registro (codice {status})."
                ));
            }

            logger::info(
                LOG_TAG,
                &format!("Avvio automatico Windows disabilitato: rimossa voce '{RUN_VALUE_NAME}'"),
            );
            Ok(())
        }
    }
}

pub fn is_autostart_enabled() -> Result<bool, String> {
    #[cfg(windows)]
    {
        win_reg::is_autostart_enabled()
    }
    #[cfg(not(windows))]
    {
        Ok(false)
    }
}

pub fn set_autostart_enabled(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_reg::set_autostart_enabled(enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Err("L'avvio automatico tramite registro è supportato solo su Windows.".to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        format_autostart_command, is_autostart_enabled, APP_DEVELOPER, APP_VERSION,
        GITHUB_REPO_URL,
    };

    #[test]
    fn test_format_autostart_command_quotes_and_flag() {
        let path = Path::new(r"C:\Program Files\G316X\g316x_rgb.exe");
        let cmd = format_autostart_command(path);
        assert_eq!(cmd, r#""C:\Program Files\G316X\g316x_rgb.exe" --minimized"#);
    }

    #[test]
    fn test_metadata_constants() {
        assert_eq!(APP_VERSION, env!("CARGO_PKG_VERSION"));
        assert_eq!(APP_DEVELOPER, "Tegra");
        assert!(GITHUB_REPO_URL.starts_with("https://"));
    }

    #[test]
    fn test_is_autostart_enabled_does_not_panic() {
        let _result = is_autostart_enabled();
    }
}
