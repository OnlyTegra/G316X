# Logitech G316 X 98 RGB Controller (`g316x_rgb`)

A lightweight, native desktop application for real-time **per-key RGB** lighting control on the **Logitech G316 X 98** mechanical keyboard (`VID 0x046D`, `PID 0xC36B`), powered by **Logitech G LED Illumination SDK** (default) with an optional direct **HID++** fallback backend.

Built with **Rust** (`tao` + `wry` + `libloading` + `hidapi`) and an embedded, 100% offline **HTML/CSS/JS** interface rendered via Microsoft Edge WebView2 (Windows) or WebKitGTK (Linux).

---
> [!WARNING]
> **Logitech G HUB must be running** in the background for lighting effects to work.
> Because the Logitech G LED SDK takes control globally, other G HUB devices (e.g. mice) may lose their lighting while this app is active. To prevent this, enable **On-Board Memory Mode** on those devices in G HUB.

## Features

- **Dual Output Backends:**
  - **Logitech G LED Illumination SDK (Default):** Dynamically loads `sdk_legacy_led_x64.dll` / `LogitechLedEnginesWrapper.dll` bundled with Logitech G HUB via `libloading` (no crash if G HUB is closed or missing; auto-retries every 2 seconds). Encodes all 97 keys into Logitech's 21×6 BGRA bitmap (`LogiLedSetLightingFromBitmap`) with zero heap allocations and automatic per-key fallback (`LogiLedSetLightingForKeyWithKeyName`), driven by a hybrid 60 FPS frame pacer (`timeBeginPeriod(1)`).
  - **Direct HID++ Fallback (Optional):** Enable via `G316X_BACKEND=hid` (or `auto`) to drive all **97 RGB keys** and the **30-zone front LED diffuser bar** directly over USB HID++ with fixed 3-LED group framing, modifier bank isolation, and ACK `0xFF` error inspection.
- **5 Modular Lighting Effects (`src/effects/`):**
  - **Static Color:** Native color picker, HEX input, R/G/B sliders, and 8 quick presets.
  - **Color Wave:** 6 directions (`Left → Right`, `Right → Left`, `Top → Bottom`, `Bottom → Top`, `Center → Out`, `Outside → In`), spatial `Wave width`, and aspect-correct physical circular symmetry.
  - **Rainbow Full:** Synchronous full-surface spectrum cycling (`5–360 °/s`).
  - **Starlight:** Configurable background & star layers (`Static`, `Color Wave`, `Rainbow Full`), random key count, fade duration, precomputed per-frame caching, and golden-ratio temporal dithering for smooth low-brightness fades.
  - **Reactive Ripple:** Logitech G HUB–style thin hollow ring with raised-cosine falloff and strict `(0, 0, 0)` black wake, fire-and-forget TTL expiration, lock-free SPSC atomic key queue (`WH_KEYBOARD_LL`), PS/2 Set-1 scan code mapping for ISO/Italian layouts, `AltGr` synthetic `LCtrl` filtering, `RWin`/`LLKHF_UP` handling, and self-healing repeat suppression.
- **Unified Physical Matrix (`src/layout.rs`):** Single `KeyLayout` / `LedSpatialInfo` source of truth for all 97 keys and 30 light-bar zones.
- **Visual Effect Style Cards:** Redesigned Lights Studio featuring 5 live CSS-animated preview cards synced to your active colors and wave direction.
- **Interactive Keyboard Map:** Single-key click, modifier-click multi-selection, rubber-band marquee selection, and live hover tooltips.
- **Live Overview Dashboard:** Mini-keyboard preview, static/dynamic ratio bar, and active color palette breakdown.
- **System Tray Integration:** Closing the window with `X` hides the app to the system tray; the tray menu provides **Show** and **Quit** (cleanly restoring G HUB lighting via `LogiLedRestoreLighting` + `LogiLedShutdown`).
- **Persistent Configuration & Profiles:** Automatic `config.json` persistence in the OS user data directory, plus manual JSON profile **import / export**.
- **Auto-AFK Idle Handoff:** Configurable idle timeout (`10–600 s`) to automatically hand control back when away from the keyboard.
- **Optional Windows Autostart:** Toggleable startup entry via `HKCU\...\Run` launching with `--minimized`.
- **Multi-Language UI:** English (default), Italian, Spanish, French, and German with instant switching and saved preference.
- **100% Offline:** All frontend assets are embedded directly into the binary with zero external CDN dependencies.

---

## Known Limitations

> **Important:** Please read before using the default Logitech G LED SDK backend.

- **Takes control of all Logitech G HUB devices:** Even though the app explicitly calls `LogiLedSetTargetDevice(LOGI_DEVICETYPE_PERKEY_RGB)`, Logitech G HUB's LED Illumination SDK may still take over / affect lighting on **all connected Logitech G HUB devices** (mice, headsets, and other peripherals) while the app is running. Exiting via **Quit** in the system tray cleanly restores G HUB's lighting.
- **Requires Logitech G HUB running** for the default SDK backend (`sdk_legacy_led_x64.dll` is installed with G HUB).
- **30-zone front light bar:** Logitech's 21×6 per-key SDK bitmap does not expose individual zones for the G316 X 98's 30-zone front light bar. To control the light bar zones independently, use the optional direct HID++ backend (`G316X_BACKEND=hid`) with G HUB closed.

---

## Screenshots

### Dashboard
Live connection status, AFK/idle state, mini-keyboard preview, static/dynamic breakdown, and quick profile save/load.

![Dashboard](docs/screenshots/dashboard.png)

### Lights Studio — Visual Effect Cards & Color Wave
Interactive 97-key + 30-zone LED bar map with the redesigned 5-card animated style selector (*Static*, *Color Wave*, *Rainbow Full*, *Starlight*, *Reactive Ripple*) and 6-direction Color Wave controls.

![Lights Studio](docs/screenshots/lights.png)

### Lights Studio — Starlight
Contextual controls for Starlight background layer, star layer, active star count, and fade duration.

![Lights Studio - Starlight](docs/screenshots/lights-starlight.png)

### Settings
Windows autostart configuration, Auto-AFK idle handoff timeout, and application/hardware info (`v0.2.0`).

![Settings](docs/screenshots/settings.png)

---

## Requirements

- **Rust toolchain:** 1.75+ recommended (Edition 2021)
- **Operating System:** Windows 10/11 with **Microsoft Edge WebView2 Runtime** (primary target)
- **Software (Default SDK Backend):** **Logitech G HUB** installed and running
- **Hardware:** Logitech G316 X 98 keyboard (`VID 0x046D`, `PID 0xC36B`)

---

## Build & Run

```bash
# Clone the repository
git clone https://github.com/OnlyTegra/G316X.git
cd G316X

# Run in debug mode
cargo run

# Build an optimized release binary
cargo build --release
```

The release executable is output to:

```text
target/release/g316x_rgb.exe
```

### Launch Flags

- `--minimized` — Starts the application hidden in the system tray.

### Environment Variables & Backend Options

| Variable | Values | Description |
| --- | --- | --- |
| `G316X_BACKEND` | `sdk` (default), `hid`, `auto` | Choose Logitech G LED SDK (`sdk`), direct USB HID++ fallback (`hid`, requires closing G HUB), or auto-select (`auto`). |
| `G316X_LOGI_MODE` | `bitmap` (default), `keyname` | Select `LogiLedSetLightingFromBitmap` or per-key `LogiLedSetLightingForKeyWithKeyName`. |
| `G316X_LOGI_LED_DLL` | `<path>` | Override path to `sdk_legacy_led_x64.dll` / `LogitechLedEnginesWrapper.dll`. |
| `G316X_RIPPLE_DEBUG` | `1` / `true` | Enable opt-in debug logging for `WH_KEYBOARD_LL` ripple trigger events. |
| `G316X_HID_DEBUG` | `1` / `true` | Enable opt-in verbose TX frame & ACK logging for the HID++ fallback backend. |

### Configuration File

Settings and lighting layouts are saved automatically to `config.json` in the OS user data directory:

- **Windows:** `%APPDATA%\g316x_rgb\config.json`
- **Linux / Unix:** `~/.config/g316x_rgb/config.json`

### Running Tests

```bash
cargo test
```

---

## Project Structure

```text
G316X/
├── Cargo.toml                 # Crate manifest (g316x_rgb v0.2.0)
├── Cargo.lock                 # Locked dependency versions
├── Logitech_G316_X_98.js      # Keyboard hardware/LED reference script
├── docs/screenshots/          # Updated UI screenshots (v0.2.0)
├── src/
│   ├── main.rs                # Application entry point, window & event loop
│   ├── state.rs               # Shared state, lighting config & persistence
│   ├── layout.rs              # Unified KeyLayout matrix (97 keys + 30 LED zones)
│   ├── backend/
│   │   ├── mod.rs             # Output backend selector (SDK default / HID++ fallback)
│   │   └── logi_led_sdk.rs    # Logitech G LED SDK dynamic FFI backend (libloading)
│   ├── effects/
│   │   ├── mod.rs             # Effect trait, shared helpers & benchmarks
│   │   ├── color_wave.rs      # 6-direction Color Wave with spatial wave width
│   │   ├── rainbow_full.rs    # Synchronous full-surface Rainbow Full
│   │   ├── starlight.rs       # Cached Starlight with temporal dithering
│   │   └── reactive_ripple.rs # Lock-free G HUB-style Reactive Ripple & hook
│   ├── hid_backend.rs         # Optional direct Logitech HID++ fallback backend
│   ├── ipc.rs                 # WebView ↔ Rust message bridge
│   ├── tray.rs                # System tray icon & context menu (Show / Quit)
│   ├── autostart.rs           # Windows HKCU Run registry autostart helper
│   ├── file_dialog.rs         # Native JSON profile import/export dialogs
│   ├── win_platform.rs        # Windows-specific platform helpers (idle/AFK, etc.)
│   └── logger.rs              # File/diagnostic logging helper
└── ui/
    ├── index.html             # Embedded app shell
    ├── style.css              # Offline UI styling & animated effect cards
    ├── i18n.js                # Multi-language translations (EN, IT, ES, FR, DE)
    ├── app.js                 # Core UI controller & IPC client
    ├── dashboard.js           # Overview dashboard & live mini-keyboard preview
    ├── lights.js              # Interactive map, effect cards & studio controls
    └── settings.js            # Preferences, AFK, autostart, profiles & language
```

---

## Credits & Acknowledgments

Hardware LED IDs, key coordinates, and the HID++ RGB protocol reference in `Logitech_G316_X_98.js`, `src/layout.rs`, and `src/hid_backend.rs` are derived from the unofficial community plugin by **[purrk0t](https://github.com/purrk0t)**:

- **Repository:** https://github.com/purrk0t/g316x-signalrgb-plugin (`v2.0.0`, **MIT License**, `Copyright (c) 2026 purrk0t`)

---

## License & Disclaimer

Distributed under the **MIT License** — see [LICENSE](LICENSE) for full license text and third-party notices.

> **Disclaimer:** This is an unofficial community project and is not affiliated with, endorsed by, or supported by Logitech or SignalRGB. All trademarks belong to their respective owners.
