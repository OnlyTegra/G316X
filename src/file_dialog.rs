use std::ffi::{c_void, OsStr, OsString};
use std::fs;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::mpsc;
use std::thread;

use crate::logger;

const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;

const FILE_BUF_LEN: usize = 1024;
const DEFAULT_FILE_NAME: &str = "g316x_config.json";
const JSON_FILTER: &str = "File JSON (*.json)\0*.json\0Tutti i file (*.*)\0*.*\0\0";
const DEFAULT_EXT: &str = "json\0";

pub enum FileDialogOutcome {
    Saved(PathBuf),
    Loaded { path: PathBuf, content: String },
    Cancelled,
    Error(String),
}

#[repr(C)]
struct OpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: isize,
    h_instance: isize,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: isize,
    lpfn_hook: isize,
    lp_template_name: *const u16,
    pv_reserved: *mut c_void,
    dw_reserved: u32,
    flags_ex: u32,
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetSaveFileNameW(lpofn: *mut OpenFileNameW) -> i32;
    fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> i32;
    fn CommDlgExtendedError() -> u32;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn os_str_to_wide_null(s: &OsStr) -> Vec<u16> {
    let mut wide: Vec<u16> = s.encode_wide().collect();
    wide.push(0);
    wide
}

fn fill_file_buffer(default_path: &Path) -> [u16; FILE_BUF_LEN] {
    let mut buf = [0u16; FILE_BUF_LEN];
    let file_name = default_path
        .file_name()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| OsStr::new(DEFAULT_FILE_NAME));
    let wide_name: Vec<u16> = file_name.encode_wide().collect();
    let max_copy = wide_name.len().min(FILE_BUF_LEN.saturating_sub(1));
    buf[..max_copy].copy_from_slice(&wide_name[..max_copy]);
    buf
}

fn initial_dir_wide(default_path: &Path) -> Option<Vec<u16>> {
    let parent = default_path.parent()?;
    if parent.as_os_str().is_empty() {
        return None;
    }
    Some(os_str_to_wide_null(parent.as_os_str()))
}

fn path_from_wide_buf(buf: &[u16]) -> PathBuf {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    PathBuf::from(OsString::from_wide(&buf[..len]))
}

fn build_ofn(
    file_buf: &mut [u16; FILE_BUF_LEN],
    filter_w: &[u16],
    def_ext_w: &[u16],
    init_dir_w: Option<&[u16]>,
    title_w: &[u16],
    flags: u32,
) -> OpenFileNameW {
    let initial_dir_ptr = match init_dir_w {
        Some(dir) => dir.as_ptr(),
        None => ptr::null(),
    };
    OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: 0,
        h_instance: 0,
        lpstr_filter: filter_w.as_ptr(),
        lpstr_custom_filter: ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: initial_dir_ptr,
        lpstr_title: title_w.as_ptr(),
        flags,
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: def_ext_w.as_ptr(),
        l_cust_data: 0,
        lpfn_hook: 0,
        lp_template_name: ptr::null(),
        pv_reserved: ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    }
}

pub fn spawn_save_as_dialog_with_wake(
    default_path: PathBuf,
    json_content: String,
    on_done: Option<Box<dyn FnOnce() + Send>>,
) -> mpsc::Receiver<FileDialogOutcome> {
    let (tx, rx) = mpsc::channel();
    let thread_tx = tx.clone();
    let spawn_result = thread::Builder::new()
        .name("g316x-save-dialog".to_string())
        .spawn(move || {
            let filter_w = to_wide(JSON_FILTER);
            let def_ext_w = to_wide(DEFAULT_EXT);
            let title_w = to_wide("Salva configurazione JSON\0");
            let init_dir_w = initial_dir_wide(&default_path);
            let mut file_buf = fill_file_buffer(&default_path);
            let flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

            let mut ofn = build_ofn(
                &mut file_buf,
                &filter_w,
                &def_ext_w,
                init_dir_w.as_deref(),
                &title_w,
                flags,
            );

            // SAFETY: all pointers stored in `ofn` reference live stack/heap buffers
            // that outlive the synchronous `GetSaveFileNameW` call.
            let ok = unsafe { GetSaveFileNameW(&mut ofn) };
            let outcome = if ok == 0 {
                let err_code = unsafe { CommDlgExtendedError() };
                if err_code == 0 {
                    FileDialogOutcome::Cancelled
                } else {
                    let msg = format!("Errore dialogo salvataggio Win32 (codice 0x{err_code:04X})");
                    logger::error("save-dialog", &msg);
                    FileDialogOutcome::Error(msg)
                }
            } else {
                let path = path_from_wide_buf(&file_buf);
                let dir_err = path.parent().and_then(|parent| {
                    if !parent.as_os_str().is_empty() {
                        fs::create_dir_all(parent).err().map(|err| {
                            format!(
                                "Impossibile creare la cartella '{}': {err}",
                                parent.display()
                            )
                        })
                    } else {
                        None
                    }
                });

                if let Some(msg) = dir_err {
                    logger::error("save-dialog", &msg);
                    FileDialogOutcome::Error(msg)
                } else {
                    match crate::win_platform::write_file_atomic(&path, json_content.as_bytes()) {
                        Ok(()) => {
                            logger::info(
                                "save-dialog",
                                &format!("Configurazione JSON salvata in '{}'", path.display()),
                            );
                            FileDialogOutcome::Saved(path)
                        }
                        Err(err) => {
                            let msg = format!("Errore salvataggio file '{}': {err}", path.display());
                            logger::error("save-dialog", &msg);
                            FileDialogOutcome::Error(msg)
                        }
                    }
                }
            };

            let _ = thread_tx.send(outcome);
            if let Some(cb) = on_done {
                cb();
            }
        });

    if let Err(err) = spawn_result {
        let msg = format!("Impossibile avviare il thread di salvataggio: {err}");
        logger::error("save-dialog", &msg);
        let _ = tx.send(FileDialogOutcome::Error(msg));
    }

    rx
}

#[allow(dead_code)]
pub fn spawn_save_as_dialog(
    default_path: PathBuf,
    json_content: String,
) -> mpsc::Receiver<FileDialogOutcome> {
    spawn_save_as_dialog_with_wake(default_path, json_content, None)
}

pub fn spawn_open_dialog_with_wake(
    default_path: PathBuf,
    on_done: Option<Box<dyn FnOnce() + Send>>,
) -> mpsc::Receiver<FileDialogOutcome> {
    let (tx, rx) = mpsc::channel();
    let thread_tx = tx.clone();
    let spawn_result = thread::Builder::new()
        .name("g316x-open-dialog".to_string())
        .spawn(move || {
            let filter_w = to_wide(JSON_FILTER);
            let def_ext_w = to_wide(DEFAULT_EXT);
            let title_w = to_wide("Carica configurazione JSON\0");
            let init_dir_w = initial_dir_wide(&default_path);
            let mut file_buf = fill_file_buffer(&default_path);
            let flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

            let mut ofn = build_ofn(
                &mut file_buf,
                &filter_w,
                &def_ext_w,
                init_dir_w.as_deref(),
                &title_w,
                flags,
            );

            // SAFETY: all pointers stored in `ofn` reference live stack/heap buffers
            // that outlive the synchronous `GetOpenFileNameW` call.
            let ok = unsafe { GetOpenFileNameW(&mut ofn) };
            let outcome = if ok == 0 {
                let err_code = unsafe { CommDlgExtendedError() };
                if err_code == 0 {
                    FileDialogOutcome::Cancelled
                } else {
                    let msg = format!("Errore dialogo apertura Win32 (codice 0x{err_code:04X})");
                    logger::error("open-dialog", &msg);
                    FileDialogOutcome::Error(msg)
                }
            } else {
                let path = path_from_wide_buf(&file_buf);
                match fs::read_to_string(&path) {
                    Ok(content) => {
                        logger::info(
                            "open-dialog",
                            &format!("Configurazione JSON caricata da '{}'", path.display()),
                        );
                        FileDialogOutcome::Loaded { path, content }
                    }
                    Err(err) => {
                        let msg = format!("Errore lettura file '{}': {err}", path.display());
                        logger::error("open-dialog", &msg);
                        FileDialogOutcome::Error(msg)
                    }
                }
            };

            let _ = thread_tx.send(outcome);
            if let Some(cb) = on_done {
                cb();
            }
        });

    if let Err(err) = spawn_result {
        let msg = format!("Impossibile avviare il thread di apertura: {err}");
        logger::error("open-dialog", &msg);
        let _ = tx.send(FileDialogOutcome::Error(msg));
    }

    rx
}

#[allow(dead_code)]
pub fn spawn_open_dialog(default_path: PathBuf) -> mpsc::Receiver<FileDialogOutcome> {
    spawn_open_dialog_with_wake(default_path, None)
}
