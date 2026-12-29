//! Diagnostic CLI probe (`--probe-lightbar-sdk`) to empirically test whether
//! the Logitech G316 X 98's 30-zone top lightbar can be controlled while G HUB
//! is running — via legacy Logitech LED SDK exports, unused bitmap cells, or
//! coexisting HID++ 2.0 writes on Interface 2.

use std::time::Duration;

#[cfg(not(windows))]
pub fn run_lightbar_sdk_probe(_hold_ms: u64) -> i32 {
    eprintln!("ERROR: --probe-lightbar-sdk is only supported on Windows.");
    1
}

#[cfg(windows)]
pub fn run_lightbar_sdk_probe(hold_ms: u64) -> i32 {
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int, c_uchar};
    use std::path::PathBuf;
    use std::thread;

    use hidapi::HidApi;
    use libloading::Library;

    use crate::backend::logi_led_sdk::{
        LOGI_BITMAP_CELLS, LOGI_LED_BITMAP_BYTES_PER_KEY, LOGI_LED_BITMAP_HEIGHT,
        LOGI_LED_BITMAP_SIZE, LOGI_LED_BITMAP_WIDTH,
    };
    use crate::layout::{
        HID_INTERFACE, HID_USAGE_LONG, HID_USAGE_PAGE, HID_USAGE_SHORT, LIGHT_BAR_ZONES,
        PRODUCT_ID, VENDOR_ID,
    };

    type FnInit = unsafe extern "C" fn() -> bool;
    type FnInitWithName = unsafe extern "C" fn(*const c_char) -> bool;
    type FnGetSdkVersion = unsafe extern "C" fn(*mut c_int, *mut c_int, *mut c_int) -> bool;
    type FnSetTargetDevice = unsafe extern "C" fn(c_int) -> bool;
    type FnSetLighting = unsafe extern "C" fn(c_int, c_int, c_int) -> bool;
    type FnSetLightingFromBitmap = unsafe extern "C" fn(*mut c_uchar) -> bool;
    type FnSetLightingForKeyWithKeyName =
        unsafe extern "C" fn(c_int, c_int, c_int, c_int) -> bool;
    type FnSetLightingForKeyWithScanCode =
        unsafe extern "C" fn(c_int, c_int, c_int, c_int) -> bool;
    type FnSetLightingForKeyWithHidCode =
        unsafe extern "C" fn(c_int, c_int, c_int, c_int) -> bool;
    type FnSetLightingForTargetZone =
        unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_int) -> bool;
    type FnSaveCurrentLighting = unsafe extern "C" fn() -> bool;
    type FnRestoreLighting = unsafe extern "C" fn() -> bool;
    type FnShutdown = unsafe extern "C" fn();

    const VHF_LAMPARRAY_USAGE_PAGE: u16 = 0x0059;
    const LOGI_DEVICETYPE_MONOCHROME: c_int = 1 << 0;
    const LOGI_DEVICETYPE_RGB: c_int = 1 << 1;
    const LOGI_DEVICETYPE_PERKEY_RGB: c_int = 1 << 2;
    const LOGI_DEVICETYPE_ALL: c_int = 0xFF;

    let hold = Duration::from_millis(hold_ms);

    let pause = |label: &str| {
        if !hold.is_zero() {
            println!("  [HOLD {} ms] Visual check: {label}", hold.as_millis());
            thread::sleep(hold);
        }
    };

    let format_hex = |data: &[u8]| -> String {
        data.iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ")
    };

    println!("=== G316 X 98 Lightbar SDK / HID++ Coexistence Probe ===");
    println!("hold_ms = {hold_ms}");

    // Locate SDK DLL
    let mut candidates = Vec::new();
    if let Ok(custom) = std::env::var("G316X_LOGI_LED_DLL") {
        let t = custom.trim();
        if !t.is_empty() {
            candidates.push(PathBuf::from(t));
        }
    }
    candidates.push(PathBuf::from(
        r"C:\Program Files\LGHUB\sdks\sdk_legacy_led_x64.dll",
    ));
    candidates.push(PathBuf::from(
        r"C:\Program Files\LGHUB\LogitechLedEnginesWrapper.dll",
    ));

    let dll_path = match candidates.into_iter().find(|p| p.exists()) {
        Some(p) => p,
        None => {
            eprintln!("ERROR: No Logitech LED SDK DLL found.");
            return 2;
        }
    };
    println!("DLL path: {}", dll_path.display());

    let lib = match unsafe { Library::new(&dll_path) } {
        Ok(l) => l,
        Err(err) => {
            eprintln!("ERROR: Failed to load DLL: {err}");
            return 3;
        }
    };

    macro_rules! load_opt {
        ($sym:literal, $ty:ty) => {{
            let res: Option<$ty> = unsafe { lib.get($sym).ok().map(|s| *s) };
            println!(
                "  export {:<40} {}",
                std::str::from_utf8(&$sym[..$sym.len() - 1]).unwrap_or("?"),
                if res.is_some() { "FOUND" } else { "MISSING" }
            );
            res
        }};
    }

    println!("\n--- Stage 0: Export Resolution & SDK Init ---");
    let fn_init = load_opt!(b"LogiLedInit\0", FnInit);
    let fn_init_with_name = load_opt!(b"LogiLedInitWithName\0", FnInitWithName);
    let fn_get_version = load_opt!(b"LogiLedGetSdkVersion\0", FnGetSdkVersion);
    let fn_set_target = load_opt!(b"LogiLedSetTargetDevice\0", FnSetTargetDevice);
    let fn_set_lighting = load_opt!(b"LogiLedSetLighting\0", FnSetLighting);
    let fn_set_bitmap = load_opt!(b"LogiLedSetLightingFromBitmap\0", FnSetLightingFromBitmap);
    let fn_set_key_name = load_opt!(
        b"LogiLedSetLightingForKeyWithKeyName\0",
        FnSetLightingForKeyWithKeyName
    );
    let fn_set_scan_code = load_opt!(
        b"LogiLedSetLightingForKeyWithScanCode\0",
        FnSetLightingForKeyWithScanCode
    );
    let fn_set_hid_code = load_opt!(
        b"LogiLedSetLightingForKeyWithHidCode\0",
        FnSetLightingForKeyWithHidCode
    );
    let fn_set_target_zone = load_opt!(
        b"LogiLedSetLightingForTargetZone\0",
        FnSetLightingForTargetZone
    );
    let fn_save = load_opt!(b"LogiLedSaveCurrentLighting\0", FnSaveCurrentLighting);
    let fn_restore = load_opt!(b"LogiLedRestoreLighting\0", FnRestoreLighting);
    let fn_shutdown = load_opt!(b"LogiLedShutdown\0", FnShutdown);

    let init_ok = if let Some(f) = fn_init_with_name {
        let name = CString::new("G316X Lightbar Probe").expect("valid CString");
        let ok = unsafe { f(name.as_ptr()) };
        println!("LogiLedInitWithName(\"G316X Lightbar Probe\") -> {ok}");
        ok
    } else if let Some(f) = fn_init {
        let ok = unsafe { f() };
        println!("LogiLedInit() -> {ok}");
        ok
    } else {
        eprintln!("ERROR: No init function exported.");
        return 4;
    };

    if !init_ok {
        eprintln!("ERROR: SDK init returned false (is G HUB running?).");
        return 5;
    }

    thread::sleep(Duration::from_millis(150));

    if let Some(f) = fn_get_version {
        let (mut maj, mut min, mut build) = (0, 0, 0);
        let ok = unsafe { f(&mut maj, &mut min, &mut build) };
        println!("LogiLedGetSdkVersion() -> ok={ok}, version={maj}.{min}.{build}");
    }
    if let Some(f) = fn_save {
        let ok = unsafe { f() };
        println!("LogiLedSaveCurrentLighting() -> {ok}");
    }

    if let Some(set_target) = fn_set_target {
        for (label, mask) in [
            ("PERKEY_RGB (0x04)", LOGI_DEVICETYPE_PERKEY_RGB),
            ("RGB (0x02)", LOGI_DEVICETYPE_RGB),
            ("MONOCHROME (0x01)", LOGI_DEVICETYPE_MONOCHROME),
            (
                "RGB|PERKEY_RGB (0x06)",
                LOGI_DEVICETYPE_RGB | LOGI_DEVICETYPE_PERKEY_RGB,
            ),
            ("ALL (0xFF)", LOGI_DEVICETYPE_ALL),
        ] {
            let ok = unsafe { set_target(mask) };
            println!("LogiLedSetTargetDevice({label}) -> {ok}");
        }
    }

    if let (Some(set_target), Some(set_all)) = (fn_set_target, fn_set_lighting) {
        let t1 = unsafe { set_target(LOGI_DEVICETYPE_PERKEY_RGB) };
        let l1 = unsafe { set_all(0, 80, 100) };
        println!("SetTarget(0x04)={t1}, LogiLedSetLighting(0, 80, 100) -> {l1}");
        pause("Global cyan under target PERKEY_RGB (0x04)");

        let t2 = unsafe { set_target(LOGI_DEVICETYPE_ALL) };
        let l2 = unsafe { set_all(0, 80, 100) };
        println!("SetTarget(0xFF)={t2}, LogiLedSetLighting(0, 80, 100) -> {l2}");
        pause("Global cyan under target ALL (0xFF)");
    }

    // Stage 1: LogiLedSetLightingForTargetZone
    println!("\n--- Stage 1: LogiLedSetLightingForTargetZone ---");
    if let Some(set_zone) = fn_set_target_zone {
        if let Some(set_target) = fn_set_target {
            let ok = unsafe { set_target(LOGI_DEVICETYPE_PERKEY_RGB) };
            println!("Under SetTarget(PERKEY_RGB 0x04)={ok}:");
        }
        for zone in 0..=2 {
            let ok = unsafe { set_zone(0x0, zone, 100, 0, 100) };
            println!("  deviceType=0x0 (Keyboard), zone={zone} -> {ok}");
        }

        if let Some(set_target) = fn_set_target {
            let ok = unsafe { set_target(LOGI_DEVICETYPE_ALL) };
            println!("Under SetTarget(ALL 0xFF)={ok}:");
        }

        let probe_group = |label: &str, dev_type: c_int, max_zone: c_int| {
            let mut trues = Vec::new();
            let mut falses = Vec::new();
            for z in 0..=max_zone {
                let ok = unsafe { set_zone(dev_type, z, 100, 0, 100) };
                if ok {
                    trues.push(z);
                } else {
                    falses.push(z);
                }
            }
            println!(
                "  {label:<18} (0x{dev_type:X}): zones 0..={max_zone:<2} | true={} {:?} | false={}",
                trues.len(),
                trues,
                falses.len()
            );
        };

        probe_group("Keyboard", 0x0, 35);
        pause("Keyboard zones 0..=35 magenta (100,0,100)");

        probe_group("Mouse", 0x3, 5);
        probe_group("Mousemat", 0x4, 15);
        probe_group("Headset", 0x8, 3);
        probe_group("Speaker", 0xE, 4);

        let extra_types = [0x1, 0x2, 0x5, 0x6, 0x7, 0x9, 0xA, 0xB, 0xC, 0xD, 0xF, 0x10];
        let mut extra_true = Vec::new();
        let mut extra_false = Vec::new();
        for dt in extra_types {
            for z in 0..=1 {
                let ok = unsafe { set_zone(dt, z, 100, 0, 100) };
                if ok {
                    extra_true.push(format!("0x{dt:X}:z{z}"));
                } else {
                    extra_false.push(format!("0x{dt:X}:z{z}"));
                }
            }
        }
        println!(
            "  Undocumented types: true={} {:?} | false={}",
            extra_true.len(),
            extra_true,
            extra_false.len()
        );
    } else {
        println!("  LogiLedSetLightingForTargetZone not exported.");
    }

    // Stage 2: KeyName / ScanCode / HidCode
    println!("\n--- Stage 2: KeyName / ScanCode / HidCode ---");
    if let Some(set_target) = fn_set_target {
        let _ = unsafe { set_target(LOGI_DEVICETYPE_PERKEY_RGB) };
    }
    if let Some(f) = fn_set_key_name {
        println!("Baseline KeyName(0x1E 'A') -> {}", unsafe { f(0x1E, 0, 100, 0) });

        let g_keys = 0xFFF1..=0xFFF9;
        let g_res: Vec<String> = g_keys
            .map(|c| format!("0x{c:X}={}", unsafe { f(c, 100, 100, 0) }))
            .collect();
        println!("  G-keys (0xFFF1..=0xFFF9): {}", g_res.join(", "));

        let logo_res: Vec<String> = (0xFFFF0..=0xFFFFF)
            .map(|c| format!("0x{c:X}={}", unsafe { f(c, 100, 100, 0) }))
            .collect();
        println!("  Logo/Badge (0xFFFF0..=0xFFFFF): {}", logo_res.join(", "));

        let bar_true: Vec<String> = LIGHT_BAR_ZONES
            .iter()
            .filter(|z| unsafe { f(z.id as c_int, 100, 0, 0) })
            .map(|z| format!("0x{:02X}", z.id))
            .collect();
        println!(
            "  Lightbar IDs via KeyName: true={}/{} {:?}",
            bar_true.len(),
            LIGHT_BAR_ZONES.len(),
            bar_true
        );
    }
    if let Some(f) = fn_set_scan_code {
        println!("Baseline ScanCode(0x1E 'A') -> {}", unsafe { f(0x1E, 0, 100, 0) });
        let bar_true: Vec<String> = LIGHT_BAR_ZONES
            .iter()
            .filter(|z| unsafe { f(z.id as c_int, 100, 0, 0) })
            .map(|z| format!("0x{:02X}", z.id))
            .collect();
        println!(
            "  Lightbar IDs via ScanCode: true={}/{} {:?}",
            bar_true.len(),
            LIGHT_BAR_ZONES.len(),
            bar_true
        );

        let mut r1_true = Vec::new();
        for c in 0x59..=0xFF {
            if unsafe { f(c, 0, 0, 100) } {
                r1_true.push(format!("0x{c:02X}"));
            }
        }
        let mut r2_true = Vec::new();
        for c in 0x100..=0x17F {
            if unsafe { f(c, 0, 0, 100) } {
                r2_true.push(format!("0x{c:03X}"));
            }
        }
        println!(
            "  ScanCode 0x59..=0xFF: true={} sample={:?}",
            r1_true.len(),
            &r1_true[..r1_true.len().min(12)]
        );
        println!(
            "  ScanCode 0x100..=0x17F: true={} sample={:?}",
            r2_true.len(),
            &r2_true[..r2_true.len().min(12)]
        );
    }
    if let Some(f) = fn_set_hid_code {
        println!("Baseline HidCode(0x04 'A') -> {}", unsafe { f(0x04, 0, 100, 0) });
        let bar_true: Vec<String> = LIGHT_BAR_ZONES
            .iter()
            .filter(|z| unsafe { f(z.id as c_int, 100, 0, 0) })
            .map(|z| format!("0x{:02X}", z.id))
            .collect();
        println!(
            "  Lightbar IDs via HidCode: true={}/{} {:?}",
            bar_true.len(),
            LIGHT_BAR_ZONES.len(),
            bar_true
        );

        let mut r_true = Vec::new();
        for c in 0x65..=0xFF {
            if unsafe { f(c, 0, 0, 100) } {
                r_true.push(format!("0x{c:02X}"));
            }
        }
        println!(
            "  HidCode 0x65..=0xFF: true={} sample={:?}",
            r_true.len(),
            &r_true[..r_true.len().min(12)]
        );
    }

    // Stage 3: LogiLedSetLightingFromBitmap — unmapped cells & Row 0
    println!("\n--- Stage 3: LogiLedSetLightingFromBitmap ---");
    if let Some(set_bitmap) = fn_set_bitmap {
        let mut mapped = [[false; LOGI_LED_BITMAP_WIDTH]; LOGI_LED_BITMAP_HEIGHT];
        for cells in &LOGI_BITMAP_CELLS {
            for &(col, row) in *cells {
                if col < LOGI_LED_BITMAP_WIDTH && row < LOGI_LED_BITMAP_HEIGHT {
                    mapped[row][col] = true;
                }
            }
        }

        let mut bitmap = [0u8; LOGI_LED_BITMAP_SIZE];
        let mut unmapped_count = 0usize;
        let mut row0_unmapped = Vec::new();
        for row in 0..LOGI_LED_BITMAP_HEIGHT {
            for col in 0..LOGI_LED_BITMAP_WIDTH {
                let offset =
                    (row * LOGI_LED_BITMAP_WIDTH + col) * LOGI_LED_BITMAP_BYTES_PER_KEY;
                if mapped[row][col] {
                    bitmap[offset] = 0;
                    bitmap[offset + 1] = 0;
                    bitmap[offset + 2] = 0;
                    bitmap[offset + 3] = 255;
                } else {
                    unmapped_count += 1;
                    if row == 0 {
                        row0_unmapped.push(col);
                    }
                    bitmap[offset] = 0;
                    bitmap[offset + 1] = 0;
                    bitmap[offset + 2] = 255; // red
                    bitmap[offset + 3] = 255;
                }
            }
        }
        let ok_unmapped = unsafe { set_bitmap(bitmap.as_mut_ptr()) };
        println!(
            "Bitmap unmapped-only RED (unmapped={unmapped_count}/126, row0_unmapped={row0_unmapped:?}) -> {ok_unmapped}"
        );
        pause("Bitmap: mapped keys BLACK, unmapped cells (incl. row 0) RED");

        // All cells cyan
        for row in 0..LOGI_LED_BITMAP_HEIGHT {
            for col in 0..LOGI_LED_BITMAP_WIDTH {
                let offset =
                    (row * LOGI_LED_BITMAP_WIDTH + col) * LOGI_LED_BITMAP_BYTES_PER_KEY;
                bitmap[offset] = 255;
                bitmap[offset + 1] = 200;
                bitmap[offset + 2] = 0;
                bitmap[offset + 3] = 255;
            }
        }
        let ok_all = unsafe { set_bitmap(bitmap.as_mut_ptr()) };
        println!("Bitmap ALL 21x6 cells CYAN (0,200,255) -> {ok_all}");
        pause("Bitmap: all 21x6 cells CYAN");
    } else {
        println!("  LogiLedSetLightingFromBitmap not exported.");
    }

    // Stage 4: HID Enumeration & HID++ Interface 2 Coexistence while SDK is ACTIVE
    println!("\n--- Stage 4: HID++ Interface 2 Coexistence (WHILE SDK IS ACTIVE) ---");
    match HidApi::new() {
        Ok(api) => {
            let mut short_path = None;
            let mut long_path = None;
            println!("Enumerating HID nodes (046D:C36B and LampArray 0x0059):");
            for info in api.device_list() {
                let is_g316 = info.vendor_id() == VENDOR_ID && info.product_id() == PRODUCT_ID;
                let is_lamp = info.usage_page() == VHF_LAMPARRAY_USAGE_PAGE;
                if is_g316 || is_lamp {
                    let prod = info.product_string().unwrap_or("");
                    let path_str = info.path().to_string_lossy();
                    println!(
                        "  VID={:04X} PID={:04X} iface={} usage_page=0x{:04X} usage=0x{:04X} prod='{prod}' path='{path_str}'",
                        info.vendor_id(),
                        info.product_id(),
                        info.interface_number(),
                        info.usage_page(),
                        info.usage()
                    );
                    if is_g316
                        && info.interface_number() == HID_INTERFACE
                        && info.usage_page() == HID_USAGE_PAGE
                    {
                        if info.usage() == HID_USAGE_SHORT {
                            short_path = Some(info.path().to_owned());
                        } else if info.usage() == HID_USAGE_LONG {
                            long_path = Some(info.path().to_owned());
                        }
                    }
                }
            }

            match short_path {
                Some(ref p) => match api.open_path(p) {
                    Ok(_dev) => println!("open_path(SHORT 0x0001) -> Ok"),
                    Err(err) => println!("open_path(SHORT 0x0001) -> Err({err})"),
                },
                None => println!("open_path(SHORT 0x0001) -> NOT FOUND"),
            }

            match long_path {
                Some(ref p) => match api.open_path(p) {
                    Ok(dev) => {
                        println!("open_path(LONG 0x0002) -> Ok");
                        // 1. HID++ 2.0 Root Ping
                        let mut ping = [0u8; 20];
                        ping[0] = 0x11;
                        ping[1] = 0xFF;
                        ping[2] = 0x00;
                        ping[3] = 0x1D;
                        ping[6] = 0xAA;
                        match dev.write(&ping) {
                            Ok(n) => println!("  Root Ping write -> Ok({n} bytes)"),
                            Err(err) => println!("  Root Ping write -> Err({err})"),
                        }
                        let mut buf = [0u8; 64];
                        match dev.read_timeout(&mut buf, 100) {
                            Ok(0) => println!("  Root Ping read(100ms) -> TIMEOUT (0 bytes)"),
                            Ok(n) => println!(
                                "  Root Ping read(100ms) -> {n} bytes: [{}]",
                                format_hex(&buf[..n])
                            ),
                            Err(err) => println!("  Root Ping read(100ms) -> Err({err})"),
                        }

                        // 2. Single lightbar packet (0xA0, 0xA1, 0xA2 = RED) + commit
                        let mut pkt = [0u8; 20];
                        pkt[0] = 0x11;
                        pkt[1] = 0xFF;
                        pkt[2] = 0x08;
                        pkt[3] = 0x1D;
                        pkt[4] = 0xA0;
                        pkt[5] = 255;
                        pkt[8] = 0xA1;
                        pkt[9] = 255;
                        pkt[12] = 0xA2;
                        pkt[13] = 255;
                        pkt[16] = 0xFF;
                        match dev.write(&pkt) {
                            Ok(n) => println!("  Lightbar data pkt (0xA0..0xA2 RED) write -> Ok({n} bytes)"),
                            Err(err) => println!("  Lightbar data pkt write -> Err({err})"),
                        }
                        let mut commit = [0u8; 20];
                        commit[0] = 0x11;
                        commit[1] = 0xFF;
                        commit[2] = 0x08;
                        commit[3] = 0x7D;
                        match dev.write(&commit) {
                            Ok(n) => println!("  Lightbar commit (0x8081/0x7D) write -> Ok({n} bytes)"),
                            Err(err) => println!("  Lightbar commit write -> Err({err})"),
                        }
                        match dev.read_timeout(&mut buf, 100) {
                            Ok(0) => println!("  Lightbar reply read(100ms) -> TIMEOUT (0 bytes)"),
                            Ok(n) => println!(
                                "  Lightbar reply read(100ms) -> {n} bytes: [{}]",
                                format_hex(&buf[..n])
                            ),
                            Err(err) => println!("  Lightbar reply read(100ms) -> Err({err})"),
                        }
                        pause("HID++ lightbar packet (zones 0xA0..0xA2 RED while SDK active)");
                    }
                    Err(err) => println!("open_path(LONG 0x0002) -> Err({err})"),
                },
                None => println!("open_path(LONG 0x0002) -> NOT FOUND"),
            }
        }
        Err(err) => {
            println!("HidApi::new() -> Err({err})");
        }
    }

    // Cleanup
    println!("\n--- Cleanup ---");
    if let Some(f) = fn_restore {
        let ok = unsafe { f() };
        println!("LogiLedRestoreLighting() -> {ok}");
    }
    if let Some(f) = fn_shutdown {
        unsafe { f() };
        println!("LogiLedShutdown() -> done");
    }

    0
}
