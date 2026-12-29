use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LaunchOptions {
    pub minimized: bool,
}

pub fn parse_launch_args_from<I, S>(args: I) -> LaunchOptions
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut opts = LaunchOptions::default();
    for arg in args {
        let lower = arg.as_ref().trim().to_ascii_lowercase();
        if matches!(lower.as_str(), "--minimized" | "-m" | "/minimized") {
            opts.minimized = true;
        }
    }
    opts
}

pub fn parse_launch_args() -> LaunchOptions {
    parse_launch_args_from(std::env::args().skip(1))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    ShowWindow,
    ExitApp,
}

pub type TrayWakeCallback = Box<dyn Fn(TrayCommand) + Send + Sync>;

use std::sync::atomic::{AtomicU8, Ordering as AtomicOrdering};

static TRAY_LANG_IDX: AtomicU8 = AtomicU8::new(0);

/// Sets the tray context menu language (`"en"`, `"it"`, `"es"`, `"fr"`, `"de"`).
pub fn set_tray_language(code: &str) {
    let idx = match code.trim().to_ascii_lowercase().as_str() {
        "it" => 1,
        "es" => 2,
        "fr" => 3,
        "de" => 4,
        _ => 0,
    };
    TRAY_LANG_IDX.store(idx, AtomicOrdering::Release);
}

#[cfg(windows)]
fn tray_menu_labels() -> (&'static str, &'static str) {
    match TRAY_LANG_IDX.load(AtomicOrdering::Acquire) {
        1 => ("Apri Logitech G316 X 98", "Esci (Rilascia a G HUB)"),
        2 => ("Abrir Logitech G316 X 98", "Salir (Liberar a G HUB)"),
        3 => ("Ouvrir Logitech G316 X 98", "Quitter (Libérer vers G HUB)"),
        4 => ("Logitech G316 X 98 öffnen", "Beenden (An G HUB freigeben)"),
        _ => ("Show Logitech G316 X 98", "Quit (Release to G HUB)"),
    }
}

#[cfg(windows)]
mod win32 {
    use super::*;
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::mem;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    type Hwnd = *mut c_void;
    type Hinstance = *mut c_void;
    type Hicon = *mut c_void;
    type Hcursor = *mut c_void;
    type Hbrush = *mut c_void;
    type Hmenu = *mut c_void;
    type WndProc = Option<unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize>;

    const SW_HIDE: i32 = 0;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    const WM_NULL: u32 = 0x0000;
    const WM_DESTROY: u32 = 0x0002;
    const WM_CLOSE: u32 = 0x0010;
    const WM_QUERYENDSESSION: u32 = 0x0011;
    const WM_ENDSESSION: u32 = 0x0016;
    const WM_CONTEXTMENU: u32 = 0x007B;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_LBUTTONDBLCLK: u32 = 0x0203;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_APP: u32 = 0x8000;
    const WM_TRAY_CALLBACK: u32 = WM_APP + 1;

    const WS_OVERLAPPED: u32 = 0x0000_0000;
    const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;

    const NIM_ADD: u32 = 0x0000_0000;
    const NIM_DELETE: u32 = 0x0000_0002;
    const NIF_MESSAGE: u32 = 0x0000_0001;
    const NIF_ICON: u32 = 0x0000_0002;
    const NIF_TIP: u32 = 0x0000_0004;

    const MF_STRING: u32 = 0x0000_0000;
    const MF_SEPARATOR: u32 = 0x0000_0800;

    const TPM_RIGHTBUTTON: u32 = 0x0002;
    const TPM_BOTTOMALIGN: u32 = 0x0020;
    const TPM_RETURNCMD: u32 = 0x0100;

    const MENU_ID_SHOW: usize = 1001;
    const MENU_ID_EXIT: usize = 1002;
    const TRAY_ICON_ID: u32 = 1;

    const IDI_APPLICATION: *const u16 = 32512 as *const u16;
    const CLASS_NAME: &str = "G316XRGBTrayWnd";
    const TOOLTIP_TEXT: &str = "Logitech G316 X 98 - RGB Control";

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: Point,
        l_private: u32,
    }

    #[repr(C)]
    struct WndClassExW {
        cb_size: u32,
        style: u32,
        lpfn_wnd_proc: WndProc,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: Hinstance,
        h_icon: Hicon,
        h_cursor: Hcursor,
        hbr_background: Hbrush,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
        h_icon_sm: Hicon,
    }

    #[repr(C)]
    struct NotifyIconDataW {
        cb_size: u32,
        h_wnd: Hwnd,
        u_id: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: Hicon,
        sz_tip: [u16; 128],
        dw_state: u32,
        dw_state_mask: u32,
        sz_info: [u16; 256],
        u_version: u32,
        sz_info_title: [u16; 64],
        dw_info_flags: u32,
        guid_item: Guid,
        h_balloon_icon: Hicon,
    }

    impl Default for NotifyIconDataW {
        fn default() -> Self {
            Self {
                cb_size: mem::size_of::<Self>() as u32,
                h_wnd: ptr::null_mut(),
                u_id: 0,
                u_flags: 0,
                u_callback_message: 0,
                h_icon: ptr::null_mut(),
                sz_tip: [0; 128],
                dw_state: 0,
                dw_state_mask: 0,
                sz_info: [0; 256],
                u_version: 0,
                sz_info_title: [0; 64],
                dw_info_flags: 0,
                guid_item: Guid::default(),
                h_balloon_icon: ptr::null_mut(),
            }
        }
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> Hinstance;
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassExW(lpwcx: *const WndClassExW) -> u16;
        fn RegisterWindowMessageW(lp_string: *const u16) -> u32;
        fn UnregisterClassW(lp_class_name: *const u16, h_instance: Hinstance) -> i32;
        fn CreateWindowExW(
            dw_ex_style: u32,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: u32,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            h_wnd_parent: Hwnd,
            h_menu: Hmenu,
            h_instance: Hinstance,
            lp_param: *mut c_void,
        ) -> Hwnd;
        fn DestroyWindow(h_wnd: Hwnd) -> i32;
        fn DefWindowProcW(h_wnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> isize;
        fn GetMessageW(
            lp_msg: *mut Msg,
            h_wnd: Hwnd,
            w_msg_filter_min: u32,
            w_msg_filter_max: u32,
        ) -> i32;
        fn TranslateMessage(lp_msg: *const Msg) -> i32;
        fn DispatchMessageW(lp_msg: *const Msg) -> isize;
        fn PostMessageW(h_wnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> i32;
        fn PostQuitMessage(n_exit_code: i32);
        fn LoadIconW(h_instance: Hinstance, lp_icon_name: *const u16) -> Hicon;
        fn CreateIcon(
            h_instance: Hinstance,
            n_width: i32,
            n_height: i32,
            c_planes: u8,
            c_bits_pixel: u8,
            lpb_and_bits: *const u8,
            lpb_xor_bits: *const u8,
        ) -> Hicon;
        fn DestroyIcon(h_icon: Hicon) -> i32;
        fn CreatePopupMenu() -> Hmenu;
        fn AppendMenuW(
            h_menu: Hmenu,
            u_flags: u32,
            u_id_new_item: usize,
            lp_new_item: *const u16,
        ) -> i32;
        fn DestroyMenu(h_menu: Hmenu) -> i32;
        fn TrackPopupMenu(
            h_menu: Hmenu,
            u_flags: u32,
            x: i32,
            y: i32,
            n_reserved: i32,
            h_wnd: Hwnd,
            prc_rect: *const c_void,
        ) -> i32;
        fn SetForegroundWindow(h_wnd: Hwnd) -> i32;
        fn GetCursorPos(lp_point: *mut Point) -> i32;
        fn ShowWindow(h_wnd: Hwnd, n_cmd_show: i32) -> i32;
        fn ShowWindowAsync(h_wnd: Hwnd, n_cmd_show: i32) -> i32;
        fn InvalidateRect(h_wnd: Hwnd, lp_rect: *const c_void, b_erase: i32) -> i32;
        fn IsIconic(h_wnd: Hwnd) -> i32;
        fn IsWindowVisible(h_wnd: Hwnd) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn Shell_NotifyIconW(dw_message: u32, lp_data: *mut NotifyIconDataW) -> i32;
    }

    struct TrayState {
        tx: mpsc::Sender<TrayCommand>,
        wake_cb: Arc<Mutex<Option<TrayWakeCallback>>>,
        main_hwnd: Arc<AtomicIsize>,
        exit_requested: Arc<AtomicBool>,
        shutdown_complete: Arc<Mutex<Option<Arc<AtomicBool>>>>,
        taskbar_created_msg: u32,
        nid: NotifyIconDataW,
        icon_added: bool,
        custom_icon: Hicon,
        exit_notified: bool,
    }

    thread_local! {
        static TRAY_STATE: RefCell<Option<TrayState>> = const { RefCell::new(None) };
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn copy_wide_trunc(dst: &mut [u16], s: &str) {
        let max_chars = dst.len().saturating_sub(1);
        for (idx, code_unit) in s.encode_utf16().take(max_chars).enumerate() {
            dst[idx] = code_unit;
        }
        if !dst.is_empty() {
            dst[dst.len() - 1] = 0;
        }
    }

    /// Creates a crisp 16x16 RGB-accented rounded badge icon.
    /// Returns `(hicon, is_custom)` where `is_custom == true` means the caller
    /// must call `DestroyIcon` on shutdown.
    unsafe fn load_tray_icon(h_instance: Hinstance) -> (Hicon, bool) {
        const W: usize = 16;
        const H: usize = 16;
        // 1bpp AND mask (2 bytes per row, 16 rows)
        let mut and_mask = [0u8; (W / 8) * H];
        // 32bpp BGRA XOR mask
        let mut xor_mask = [0u8; W * H * 4];

        for y in 0..H {
            for x in 0..W {
                let is_corner = (x == 0 || x == W - 1) && (y == 0 || y == H - 1);
                let byte_idx = y * 2 + (x / 8);
                let bit = 7 - (x % 8);
                let pixel_idx = (y * W + x) * 4;

                if is_corner {
                    and_mask[byte_idx] |= 1 << bit;
                    continue;
                }

                // Soft dark bezel with a subtle cyan/blue RGB keyboard glow
                let is_border = x == 0 || x == W - 1 || y == 0 || y == H - 1;
                let (r, g, b) = if is_border {
                    (28u8, 34u8, 46u8)
                } else {
                    // Horizontal RGB sweep (cyan -> Logitech blue -> violet)
                    let t = x as f32 / (W - 1) as f32;
                    let r = (0.0_f32 + 125.0_f32 * t) as u8;
                    let g = (195.0_f32 - 115.0_f32 * t) as u8;
                    let b = (255.0_f32 - 15.0_f32 * t) as u8;
                    let is_inner_key = (3..=12).contains(&x) && (4..=11).contains(&y);
                    let is_key_gap = x == 6 || x == 9 || y == 7;
                    if is_inner_key && !is_key_gap {
                        (r, g, b)
                    } else {
                        (20u8, 24u8, 34u8)
                    }
                };

                xor_mask[pixel_idx] = b;
                xor_mask[pixel_idx + 1] = g;
                xor_mask[pixel_idx + 2] = r;
                xor_mask[pixel_idx + 3] = 255;
            }
        }

        let icon = CreateIcon(
            h_instance,
            W as i32,
            H as i32,
            1,
            32,
            and_mask.as_ptr(),
            xor_mask.as_ptr(),
        );
        if !icon.is_null() {
            return (icon, true);
        }

        let fallback = LoadIconW(ptr::null_mut(), IDI_APPLICATION);
        (fallback, false)
    }

    fn emit_show_window(state: &TrayState) {
        let hwnd = state.main_hwnd.load(Ordering::Acquire);
        crate::logger::info(
            "tray",
            &format!("Richiesta ripristino finestra dalla tray (HWND=0x{:X})", hwnd),
        );
        if hwnd != 0 {
            let hwnd_ptr = hwnd as Hwnd;
            unsafe {
                ShowWindowAsync(hwnd_ptr, SW_SHOW);
                if IsIconic(hwnd_ptr) != 0 {
                    ShowWindowAsync(hwnd_ptr, SW_RESTORE);
                }
                SetForegroundWindow(hwnd_ptr);
                InvalidateRect(hwnd_ptr, ptr::null(), 0);
                PostMessageW(hwnd_ptr, WM_NULL, 0, 0);
            }
        }
        let _ = state.tx.send(TrayCommand::ShowWindow);
        let guard = match state.wake_cb.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if let Some(cb) = guard.as_ref() {
            cb(TrayCommand::ShowWindow);
        }
    }

    fn emit_exit_app(state: &mut TrayState, reason: &str) {
        state.exit_requested.store(true, Ordering::Release);
        if state.exit_notified {
            return;
        }
        state.exit_notified = true;
        let hwnd = state.main_hwnd.load(Ordering::Acquire);
        crate::logger::info("tray", &format!("{reason} (HWND=0x{:X})", hwnd));
        let _ = state.tx.send(TrayCommand::ExitApp);
        if hwnd != 0 {
            unsafe {
                PostMessageW(hwnd as Hwnd, WM_CLOSE, 0, 0);
            }
        }
        let guard = match state.wake_cb.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if let Some(cb) = guard.as_ref() {
            cb(TrayCommand::ExitApp);
        }
    }

    unsafe fn show_context_menu(hwnd: Hwnd) {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }

        let (open_str, exit_str) = tray_menu_labels();
        let open_label = to_wide_null(open_str);
        let exit_label = to_wide_null(exit_str);

        AppendMenuW(menu, MF_STRING, MENU_ID_SHOW, open_label.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(menu, MF_STRING, MENU_ID_EXIT, exit_label.as_ptr());

        let mut pt = Point::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);

        let selected = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            ptr::null(),
        ) as usize;

        DestroyMenu(menu);
        // Per Win32 TrackPopupMenu docs: force task switch dismissal.
        PostMessageW(hwnd, WM_NULL, 0, 0);

        match selected {
            MENU_ID_SHOW => {
                TRAY_STATE.with(|cell| {
                    if let Some(state) = cell.borrow().as_ref() {
                        emit_show_window(state);
                    }
                });
            }
            MENU_ID_EXIT => {
                TRAY_STATE.with(|cell| {
                    if let Some(state) = cell.borrow_mut().as_mut() {
                        emit_exit_app(
                            state,
                            "Richiesta uscita dal menu tray (rilascio controllo a G HUB)",
                        );
                    }
                });
            }
            _ => {}
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: Hwnd,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        match msg {
            WM_TRAY_CALLBACK => {
                let event = (lparam as u32) & 0xFFFF;
                match event {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                        TRAY_STATE.with(|cell| {
                            if let Some(state) = cell.borrow().as_ref() {
                                emit_show_window(state);
                            }
                        });
                    }
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        show_context_menu(hwnd);
                    }
                    _ => {}
                }
                0
            }
            WM_QUERYENDSESSION => 1,
            WM_ENDSESSION => {
                if wparam != 0 {
                    let flag: Option<Arc<AtomicBool>> = TRAY_STATE.with(|cell| {
                        let mut borrow = cell.borrow_mut();
                        let state = borrow.as_mut()?;
                        emit_exit_app(
                            state,
                            "Chiusura sessione Windows (WM_ENDSESSION): rilascio controllo a G HUB",
                        );
                        let done = state
                            .shutdown_complete
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .clone();
                        done
                    });
                    if let Some(done) = flag {
                        let deadline = std::time::Instant::now() + Duration::from_millis(2500);
                        while !done.load(Ordering::Acquire) && std::time::Instant::now() < deadline {
                            thread::sleep(Duration::from_millis(25));
                        }
                    }
                }
                0
            }
            WM_CLOSE => {
                TRAY_STATE.with(|cell| {
                    if let Some(state) = cell.borrow_mut().as_mut() {
                        if state.icon_added {
                            Shell_NotifyIconW(NIM_DELETE, &mut state.nid);
                            state.icon_added = false;
                        }
                        if !state.custom_icon.is_null() {
                            DestroyIcon(state.custom_icon);
                            state.custom_icon = ptr::null_mut();
                        }
                    }
                });
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            other => {
                let readded = TRAY_STATE.with(|cell| {
                    if let Some(state) = cell.borrow_mut().as_mut() {
                        if state.taskbar_created_msg != 0 && other == state.taskbar_created_msg {
                            let ok = Shell_NotifyIconW(NIM_ADD, &mut state.nid) != 0;
                            state.icon_added = ok;
                            crate::logger::info(
                                "tray",
                                &format!("TaskbarCreated ricevuto: icona tray ri-registrata (ok={ok})"),
                            );
                            return true;
                        }
                    }
                    false
                });
                if readded {
                    0
                } else {
                    DefWindowProcW(hwnd, msg, wparam, lparam)
                }
            }
        }
    }

    pub struct TrayService {
        rx: Receiver<TrayCommand>,
        wake_cb: Arc<Mutex<Option<TrayWakeCallback>>>,
        main_hwnd: Arc<AtomicIsize>,
        hwnd: Arc<AtomicUsize>,
        active: Arc<AtomicBool>,
        exit_requested: Arc<AtomicBool>,
        shutdown_complete: Arc<Mutex<Option<Arc<AtomicBool>>>>,
        thread: Option<JoinHandle<()>>,
    }

    impl TrayService {
        pub fn start() -> Self {
            Self::start_inner(None)
        }

        pub fn start_with_shutdown_flag(shutdown_complete: Arc<AtomicBool>) -> Self {
            Self::start_inner(Some(shutdown_complete))
        }

        pub fn set_shutdown_complete_flag(&self, flag: Arc<AtomicBool>) {
            let mut guard = self
                .shutdown_complete
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            *guard = Some(flag);
        }

        fn start_inner(initial_shutdown_flag: Option<Arc<AtomicBool>>) -> Self {
            let (tx, rx) = mpsc::channel();
            let (ready_tx, ready_rx) = mpsc::sync_channel::<bool>(1);
            let wake_cb = Arc::new(Mutex::new(None));
            let main_hwnd = Arc::new(AtomicIsize::new(0));
            let hwnd_atomic = Arc::new(AtomicUsize::new(0));
            let active_atomic = Arc::new(AtomicBool::new(false));
            let exit_requested = Arc::new(AtomicBool::new(false));
            let shutdown_complete = Arc::new(Mutex::new(initial_shutdown_flag));

            let thread_wake_cb = Arc::clone(&wake_cb);
            let thread_main_hwnd = Arc::clone(&main_hwnd);
            let thread_hwnd = Arc::clone(&hwnd_atomic);
            let thread_active = Arc::clone(&active_atomic);
            let thread_exit_requested = Arc::clone(&exit_requested);
            let thread_shutdown_complete = Arc::clone(&shutdown_complete);

            let spawn_res = thread::Builder::new()
                .name("g316x-tray".to_string())
                .spawn(move || {
                    unsafe {
                        let h_instance = GetModuleHandleW(ptr::null());
                        let class_name = to_wide_null(CLASS_NAME);
                        let window_title = to_wide_null("G316XRGBTray");

                        let wc = WndClassExW {
                            cb_size: mem::size_of::<WndClassExW>() as u32,
                            style: 0,
                            lpfn_wnd_proc: Some(wnd_proc),
                            cb_cls_extra: 0,
                            cb_wnd_extra: 0,
                            h_instance,
                            h_icon: ptr::null_mut(),
                            h_cursor: ptr::null_mut(),
                            hbr_background: ptr::null_mut(),
                            lpsz_menu_name: ptr::null(),
                            lpsz_class_name: class_name.as_ptr(),
                            h_icon_sm: ptr::null_mut(),
                        };

                        let atom = RegisterClassExW(&wc);
                        if atom == 0 {
                            crate::logger::warn(
                                "tray",
                                "RegisterClassExW fallita per la finestra tray",
                            );
                            let _ = ready_tx.send(false);
                            return;
                        }

                        // Top-level hidden tool window (NOT HWND_MESSAGE) so we receive
                        // WM_QUERYENDSESSION and WM_ENDSESSION during Windows shutdown/logoff.
                        let hwnd = CreateWindowExW(
                            WS_EX_TOOLWINDOW,
                            class_name.as_ptr(),
                            window_title.as_ptr(),
                            WS_OVERLAPPED,
                            0,
                            0,
                            0,
                            0,
                            ptr::null_mut(),
                            ptr::null_mut(),
                            h_instance,
                            ptr::null_mut(),
                        );

                        if hwnd.is_null() {
                            crate::logger::warn(
                                "tray",
                                "CreateWindowExW fallita per la finestra tray",
                            );
                            UnregisterClassW(class_name.as_ptr(), h_instance);
                            let _ = ready_tx.send(false);
                            return;
                        }

                        thread_hwnd.store(hwnd as usize, Ordering::Release);

                        let (h_icon, is_custom) = load_tray_icon(h_instance);
                        let mut nid = NotifyIconDataW {
                            cb_size: mem::size_of::<NotifyIconDataW>() as u32,
                            h_wnd: hwnd,
                            u_id: TRAY_ICON_ID,
                            u_flags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                            u_callback_message: WM_TRAY_CALLBACK,
                            h_icon,
                            ..NotifyIconDataW::default()
                        };
                        copy_wide_trunc(&mut nid.sz_tip, TOOLTIP_TEXT);

                        let added = Shell_NotifyIconW(NIM_ADD, &mut nid) != 0;
                        if added {
                            thread_active.store(true, Ordering::Release);
                            crate::logger::info("tray", "Icona system tray registrata con successo");
                        } else {
                            crate::logger::warn(
                                "tray",
                                "Shell_NotifyIconW(NIM_ADD) fallita; tray non attiva",
                            );
                        }

                        let taskbar_created_wide = to_wide_null("TaskbarCreated");
                        let taskbar_created_msg = RegisterWindowMessageW(taskbar_created_wide.as_ptr());

                        TRAY_STATE.with(|cell| {
                            *cell.borrow_mut() = Some(TrayState {
                                tx,
                                wake_cb: thread_wake_cb,
                                main_hwnd: thread_main_hwnd,
                                exit_requested: thread_exit_requested,
                                shutdown_complete: thread_shutdown_complete,
                                taskbar_created_msg,
                                nid,
                                icon_added: added,
                                custom_icon: if is_custom { h_icon } else { ptr::null_mut() },
                                exit_notified: false,
                            });
                        });

                        let _ = ready_tx.send(added);

                        if added {
                            let mut msg = Msg {
                                hwnd: ptr::null_mut(),
                                message: 0,
                                wparam: 0,
                                lparam: 0,
                                time: 0,
                                pt: Point::default(),
                                l_private: 0,
                            };
                            while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                                TranslateMessage(&msg);
                                DispatchMessageW(&msg);
                            }
                        } else {
                            TRAY_STATE.with(|cell| {
                                if let Some(state) = cell.borrow_mut().as_mut() {
                                    if !state.custom_icon.is_null() {
                                        DestroyIcon(state.custom_icon);
                                        state.custom_icon = ptr::null_mut();
                                    }
                                }
                            });
                            DestroyWindow(hwnd);
                        }

                        TRAY_STATE.with(|cell| {
                            *cell.borrow_mut() = None;
                        });
                        thread_active.store(false, Ordering::Release);
                        thread_hwnd.store(0, Ordering::Release);
                        UnregisterClassW(class_name.as_ptr(), h_instance);
                    }
                });

            let thread = match spawn_res {
                Ok(handle) => {
                    let _ = ready_rx.recv_timeout(Duration::from_millis(500));
                    Some(handle)
                }
                Err(err) => {
                    crate::logger::error(
                        "tray",
                        &format!("Impossibile avviare il thread system tray: {err}"),
                    );
                    None
                }
            };

            Self {
                rx,
                wake_cb,
                main_hwnd,
                hwnd: hwnd_atomic,
                active: active_atomic,
                exit_requested,
                shutdown_complete,
                thread,
            }
        }

        #[cfg(test)]
        pub(crate) fn new_detached_for_test() -> Self {
            let (_tx, rx) = mpsc::channel();
            Self {
                rx,
                wake_cb: Arc::new(Mutex::new(None)),
                main_hwnd: Arc::new(AtomicIsize::new(0)),
                hwnd: Arc::new(AtomicUsize::new(0)),
                active: Arc::new(AtomicBool::new(false)),
                exit_requested: Arc::new(AtomicBool::new(false)),
                shutdown_complete: Arc::new(Mutex::new(None)),
                thread: None,
            }
        }

        pub fn attach_main_window(&self, hwnd: isize, wake_cb: Option<TrayWakeCallback>) {
            if let Some(cb) = wake_cb {
                match self.wake_cb.lock() {
                    Ok(mut guard) => *guard = Some(cb),
                    Err(poisoned) => *poisoned.into_inner() = Some(cb),
                }
            }
            if hwnd != 0 {
                self.main_hwnd.store(hwnd, Ordering::Release);
                crate::logger::info(
                    "tray",
                    &format!("Finestra principale agganciata: HWND=0x{:X}", hwnd),
                );
            }
        }

        #[cfg(test)]
        pub fn has_main_window(&self) -> bool {
            self.main_hwnd.load(Ordering::Acquire) != 0
        }

        pub fn hide_main_window(&self) -> bool {
            let hwnd = self.main_hwnd.load(Ordering::Acquire);
            if hwnd == 0 {
                return false;
            }
            unsafe {
                let hwnd_ptr = hwnd as Hwnd;
                let prev = ShowWindow(hwnd_ptr, SW_HIDE);
                let now_visible = IsWindowVisible(hwnd_ptr) != 0;
                crate::logger::info(
                    "tray",
                    &format!(
                        "Win32 ShowWindow(SW_HIDE) su HWND=0x{:X} -> prev_visible={} now_visible={}",
                        hwnd,
                        prev != 0,
                        now_visible
                    ),
                );
            }
            true
        }

        pub fn is_active(&self) -> bool {
            self.active.load(Ordering::Acquire)
        }

        pub fn is_exit_requested(&self) -> bool {
            self.exit_requested.load(Ordering::Acquire)
        }

        pub fn try_recv_command(&self) -> Option<TrayCommand> {
            self.rx.try_recv().ok()
        }

        pub fn shutdown(&mut self) {
            let Some(handle) = self.thread.take() else {
                return;
            };
            let raw_hwnd = self.hwnd.load(Ordering::Acquire);
            if raw_hwnd != 0 {
                unsafe {
                    PostMessageW(raw_hwnd as Hwnd, WM_CLOSE, 0, 0);
                }
            }
            let _ = handle.join();
            self.active.store(false, Ordering::Release);
            crate::logger::info("tray", "Servizio system tray arrestato");
        }
    }

    impl Drop for TrayService {
        fn drop(&mut self) {
            self.shutdown();
        }
    }
}

#[cfg(not(windows))]
mod stub {
    use super::*;
    use std::sync::atomic::{AtomicIsize, Ordering};

    pub struct TrayService {
        rx: Receiver<TrayCommand>,
        wake_cb: Arc<Mutex<Option<TrayWakeCallback>>>,
        main_hwnd: Arc<AtomicIsize>,
    }

    impl TrayService {
        pub fn start() -> Self {
            let (_tx, rx) = mpsc::channel();
            Self {
                rx,
                wake_cb: Arc::new(Mutex::new(None)),
                main_hwnd: Arc::new(AtomicIsize::new(0)),
            }
        }

        pub fn start_with_shutdown_flag(_shutdown_complete: Arc<std::sync::atomic::AtomicBool>) -> Self {
            Self::start()
        }

        pub fn set_shutdown_complete_flag(&self, _flag: Arc<std::sync::atomic::AtomicBool>) {}

        #[cfg(test)]
        pub(crate) fn new_detached_for_test() -> Self {
            Self::start()
        }

        pub fn attach_main_window(&self, hwnd: isize, wake_cb: Option<TrayWakeCallback>) {
            if let Some(cb) = wake_cb {
                match self.wake_cb.lock() {
                    Ok(mut guard) => *guard = Some(cb),
                    Err(poisoned) => *poisoned.into_inner() = Some(cb),
                }
            }
            if hwnd != 0 {
                self.main_hwnd.store(hwnd, Ordering::Release);
            }
        }

        #[cfg(test)]
        pub fn has_main_window(&self) -> bool {
            self.main_hwnd.load(Ordering::Acquire) != 0
        }

        pub fn hide_main_window(&self) -> bool {
            self.main_hwnd.load(Ordering::Acquire) != 0
        }

        pub fn is_active(&self) -> bool {
            false
        }

        pub fn is_exit_requested(&self) -> bool {
            false
        }

        pub fn try_recv_command(&self) -> Option<TrayCommand> {
            self.rx.try_recv().ok()
        }

        pub fn shutdown(&mut self) {}
    }

    impl Drop for TrayService {
        fn drop(&mut self) {
            self.shutdown();
        }
    }
}

#[cfg(windows)]
pub use win32::TrayService;

#[cfg(not(windows))]
pub use stub::TrayService;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_launch_args_empty() {
        let args: [&str; 0] = [];
        assert_eq!(parse_launch_args_from(args), LaunchOptions { minimized: false });
    }

    #[test]
    fn test_parse_launch_args_long_flag() {
        assert_eq!(
            parse_launch_args_from(["--minimized"]),
            LaunchOptions { minimized: true }
        );
    }

    #[test]
    fn test_parse_launch_args_short_flag() {
        assert_eq!(
            parse_launch_args_from(["-m"]),
            LaunchOptions { minimized: true }
        );
    }

    #[test]
    fn test_parse_launch_args_slash_case_insensitive() {
        assert_eq!(
            parse_launch_args_from(["/MINIMIZED"]),
            LaunchOptions { minimized: true }
        );
    }

    #[test]
    fn test_parse_launch_args_mixed_unrelated() {
        assert_eq!(
            parse_launch_args_from(["--foo", "bar", "--MINIMIZED", "-x"]),
            LaunchOptions { minimized: true }
        );
        assert_eq!(
            parse_launch_args_from(["--foo", "bar", "-x", "/other"]),
            LaunchOptions { minimized: false }
        );
    }

    #[test]
    fn test_tray_service_hwnd_attachment_without_window() {
        let tray = TrayService::new_detached_for_test();

        assert!(!tray.has_main_window());
        assert!(!tray.hide_main_window());

        // Zero HWND must be ignored.
        tray.attach_main_window(0, None);
        assert!(!tray.has_main_window());

        // Non-zero HWND is stored and reported as attached.
        tray.attach_main_window(0x1234, None);
        assert!(tray.has_main_window());

        // Subsequent zero HWND must not wipe the already attached handle.
        tray.attach_main_window(0, None);
        assert!(tray.has_main_window());
    }
}
