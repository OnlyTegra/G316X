# Logitech G316 X 98 RGB Controller (`g316x_rgb`)

A lightweight, native desktop application for real-time **per-key RGB** and **30-zone top lightbar** lighting control on the **Logitech G316 X 98** mechanical keyboard (`VID 0x046D`, `PID 0xC36B`).

Built with **Rust** (`tao` + `wry` + `libloading` + `hidapi` + `windows` WinRT) and an embedded, 100% offline **HTML/CSS/JS** studio interface rendered via Microsoft Edge WebView2 (Windows).

---

> [!NOTE]
> **Choose the backend that fits your setup:**
> - **G HUB SDK (Default):** Rock-solid 60 FPS control of the **97 per-key LEDs** while Logitech G HUB is running (the 30-zone top lightbar is not exposed by Logitech's legacy SDK).
> - **Windows LampArray (Dynamic Lighting):** Controls **125 LEDs** (**95 keys + 30-zone top lightbar**) at ~30 FPS **while G HUB stays open**, serialized safely through Windows Dynamic Lighting (`logi_lamparray_service`).
> - **HID++ Raw:** Controls all **127 LEDs** (**97 keys + 30-zone top lightbar**) up to 40 FPS directly over USB (close G HUB first to avoid device conflicts).

## Features

- **3 Hardware Output Backends (Live Switchable in Settings):**
  - **Logitech G HUB LED SDK (Default):** Dynamically loads `sdk_legacy_led_x64.dll` via native Win32 Registry lookup (60 s cache, zero `reg.exe` spawns). Drives all 97 keys via 21×6 BGRA bitmap (`LogiLedSetLightingFromBitmap`) with per-key fallback, dynamic `timeBeginPeriod(1)`, and AFK wake target re-assertion.
  - **Windows LampArray (Dynamic Lighting):** Native WinRT `Windows.Devices.Lights.LampArray` backend using Logitech's VHF endpoint (`0x046D:0xC36B`) with zero USB collisions. Maps all 30 `Accent` lightbar zones sorted by physical `Position.X` and 95 `Control` keys via 2-tier matching (`VirtualKey` + physical nearest-neighbor fallback). Respects `MinUpdateInterval` (~33.3 ms / 30 FPS) with dirty-checking and includes a quick button to open `ms-settings:personalization-lighting`.
  - **Direct HID++ Raw:** Drives all 97 keys and the 30-zone top lightbar directly over USB HID++ 2.0 with fixed 3-LED group framing, modifier bank isolation, conservative inter-packet pacing (`DATA_PACKET_INTERVAL = 1000 µs`, `COMMIT_SETTLE_DELAY = 2 ms`) and sleep-based waiting (no busy-spin CPU burn).
- **9 Modular Zero-Allocation RGB Effects (`src/effects/`):**
  - **Static Color:** Inline dependency-free Canvas HSV saturation/value picker, hue strip, HEX input, scrubbable R/G/B fields, and curated hardware swatches.
  - **Color Wave:** 6 directions (`→ ← ↓ ↑ ◎ ◉` glyph grid), spatial `Wave width`, and aspect-correct symmetry across the top lightbar and key matrix.
  - **Rainbow Full:** Synchronous full-surface spectrum cycling (`5–360 °/s`).
  - **Starlight:** Independent background & star layers (`Static`, `Wave`, `Full`), entropic PRNG seeding, `f64` anti-drift clock, active-slot spawning, and golden-ratio temporal dithering.
  - **Reactive Ripple:** Hollow raised-cosine ring with Reinhard soft-clipping, configurable background color, lock-free SPSC atomic key queue (`WH_KEYBOARD_LL` + `RenderSignal::try_notify()`), PS/2 Set-1 & ISO/Turkish key mapping.
  - **Breathing:** Asymmetric organic curve with `Dual` / `Spectrum` modes and top-lightbar phase sync (`Sync`, `Invert`, `Wave`).
  - **Aurora:** Multi-band drifting harmonic ribbons seamlessly bridging the 30-zone top bar and 97-key matrix (`Borealis`, `Sunset`, `Cyber`, `Custom`).
  - **Typing Heatmap:** Per-key thermal accumulation with physical neighbor spread, exponential decay, and a symmetric center-out WPM/activity bar on the top 30-zone lightbar (`Thermal`, `Plasma`, `Ice`, `Custom`).
  - **Scanner:** Anti-aliased high-precision beam with directional exponential wake (`Bounce`, `Sweep`, `Dual`) and sharper core resolution on the 30-zone lightbar.
- **Global Color Pipeline (`src/effects/color_math.rs`):**
  - **Global Brightness (`5–100%`)** accessible directly from the slim topbar.
  - **Gamma 2.2 Correction** (precomputed 256-entry LUT) toggleable in Settings for perceptually smooth hardware gradients while keeping WebView sRGB previews accurate.
- **Redesigned Matte Carbon Studio UI (`v0.3.0`):**
  - Slim 42 px topbar + 28 px hardware status bar (`SDK` / `LAMPARRAY` / `HID++`, live FPS, AFK status, quick Save/Load).
  - **Zero-scroll 2-column Lights Workbench** at `1260×780` with the **30-zone diffuser lightbar aligned at the TOP** (matching the physical G316 X 98), matte PBT-style keycaps, quick selection presets (`All Keys`, `LED Bar`, `WASD`, `Arrows`, `F-Row`, `Numpad`), docked 3×3 effect rail, and side-by-side `Apply to Selection` / `Apply to All`.
  - Split IPC channel: event-driven `__g316xOnState` + compact `u32` `__g316xOnFrame` with `Uint32Array` dirty-checking (**0 Hz** when static, AFK, or on Settings).
  - Full WAI-ARIA keyboard navigation (roving `tabindex` + arrow keys on tablist and 127-zone grid) and 3-layer CSS design tokens.
- **Windows Integration & Reliability:**
  - **Single-Instance Guard** (Win32 named mutex), **System Tray** recovery on Explorer restart (`TaskbarCreated`), synchronized **`WM_ENDSESSION`** shutdown flush, localized tray menu, atomic config file writes, buffered/throttled log with 2 MB rotation, **Auto-AFK** idle handoff (`10–600 s`), optional **Windows Autostart** (`HKCU\...\Run`), and **5-language UI** (`EN`, `IT`, `ES`, `FR`, `DE`).
- **100% Offline:** All frontend assets are embedded directly into the binary with zero external CDN requests.

---

## Screenshots (`v0.3.0`)

### Dashboard
Compact telemetry strip, live top-lightbar mini-keyboard preview, per-mode breakdown, and profile manager.

![Dashboard](docs/screenshots/dashboard.png)

### Lights Studio — Split Workbench & Aurora
Top-aligned 30-zone diffuser lightbar above the 97-key matte PBT matrix, quick-select bar, 3×3 effect selector, and contextual Aurora controls with side-by-side Apply actions.

![Lights Studio](docs/screenshots/lights.png)

### Lights Studio — Starlight
Segmented controls for Starlight background/star layers, inline color pickers, star count, and fade duration.

![Lights Studio - Starlight](docs/screenshots/lights-starlight.png)

### Settings
Live Hardware Backend selector (`G HUB SDK` / `Windows LampArray` / `HID++ Raw` / `Auto`), Dynamic Lighting helper, Gamma 2.2 toggle, Auto-AFK timeout, Windows Autostart (collapsible Registry details), and version info (`v0.3.0`).

![Settings](docs/screenshots/settings.png)

---

## Requirements

- **Rust toolchain:** 1.75+ recommended (Edition 2021)
- **Operating System:** Windows 10/11 with **Microsoft Edge WebView2 Runtime**
- **Hardware:** Logitech G316 X 98 keyboard (`VID 0x046D`, `PID 0xC36B`)
- **Software:**
  - **G HUB SDK / Windows LampArray:** Logitech G HUB installed and running (for `LampArray`, also enable *Use Dynamic Lighting on my devices* in Windows Settings).
  - **HID++ Raw:** Close Logitech G HUB to avoid USB contention.

---

## Build & Run

```powershell
# Clone the repository
git clone https://github.com/OnlyTegra/G316X.git
cd G316X

# Run in debug mode
cargo run

# Build optimized release binary
cargo build --release
```

The release executable is output to:

```text
target/release/g316x_rgb.exe
```

### Launch Flags

- `--minimized` — Starts the application hidden in the system tray.
- `--probe-lightbar-sdk [--hold-ms <N>]` — Diagnostic CLI probe that tests Logitech LED SDK exports, unused bitmap cells, and HID++ Interface 2 coexistence without opening the GUI.

### Environment Variables

| Variable | Values | Description |
| --- | --- | --- |
| `G316X_BACKEND` | `sdk` (default), `lamp_array`, `hid`, `auto` | Override saved backend preference (`G HUB SDK`, `Windows LampArray`, `HID++ Raw`, or `Auto`). |
| `G316X_LOGI_MODE` | `bitmap` (default), `keyname` | Select `LogiLedSetLightingFromBitmap` or per-key `LogiLedSetLightingForKeyWithKeyName`. |
| `G316X_LOGI_LED_DLL` | `<path>` | Override path to `sdk_legacy_led_x64.dll` / `LogitechLedEnginesWrapper.dll`. |
| `G316X_RIPPLE_DEBUG` | `1` / `true` | Enable opt-in debug logging for `WH_KEYBOARD_LL` ripple triggers. |
| `G316X_HID_DEBUG` | `1` / `true` | Enable opt-in verbose TX frame & ACK logging for the HID++ backend. |

### Configuration File

Settings and lighting layouts are saved atomically to `config.json` (v5, auto-migrates v1–v4 and safely falls back legacy `"hybrid"` preference to `"sdk"`):

- **Windows:** `%APPDATA%\g316x_rgb\config.json`

### Running Tests

```powershell
cargo test
```

---

## Project Structure

```text
G316X/
├── Cargo.toml                 # Crate manifest (g316x_rgb v0.3.0)
├── Cargo.lock                 # Locked dependency versions
├── CHANGELOG.md               # Release history
├── Logitech_G316_X_98.js      # Keyboard hardware/LED reference script
├── docs/screenshots/          # UI screenshots (v0.3.0)
├── src/
│   ├── main.rs                # Entry point, single-instance guard, tao/wry loop
│   ├── state.rs               # Shared KeyboardState, RenderSignal::try_notify, config v5
│   ├── layout.rs              # Unified KeyLayout (top lightbar y=0, 97 keys + 30 zones)
│   ├── backend/
│   │   ├── mod.rs             # Backend selector & atomic RenderTelemetry
│   │   ├── logi_led_sdk.rs    # Logitech G LED SDK backend (native Registry, dynamic timer)
│   │   ├── lamp_array.rs      # Native Windows LampArray (Dynamic Lighting) backend
│   │   └── sdk_probe.rs       # Diagnostic --probe-lightbar-sdk CLI tool
│   ├── effects/
│   │   ├── mod.rs             # Effect trait, EffectParams & benchmarks
│   │   ├── color_math.rs      # Gamma 2.2 LUT, brightness scaling, soft-clipping, packing
│   │   ├── color_wave.rs      # 6-direction Color Wave
│   │   ├── rainbow_full.rs    # Synchronous Rainbow Full
│   │   ├── starlight.rs       # Entropic f64 Starlight with active-slot masking
│   │   ├── reactive_ripple.rs # Lock-free WH_KEYBOARD_LL Reactive Ripple
│   │   ├── breathing.rs       # Organic asymmetric dual-tone/spectrum Breathing
│   │   ├── aurora.rs          # Multi-band northern-lights Aurora ribbons
│   │   ├── heatmap.rs         # Reactive Typing Heatmap + top-bar WPM meter
│   │   └── scanner.rs         # Precision Bounce/Sweep/Dual Scanner beam
│   ├── hid_backend.rs         # Direct USB HID++ 2.0 backend (sleep-based pacing)
│   ├── ipc.rs                 # Split __g316xOnState / __g316xOnFrame IPC bridge
│   ├── tray.rs                # System tray (TaskbarCreated recovery, WM_ENDSESSION sync)
│   ├── autostart.rs           # Windows HKCU Run registry helper
│   ├── file_dialog.rs         # Native JSON profile import/export dialogs
│   ├── win_platform.rs        # SingleInstanceGuard, atomic writes, idle/AFK, URL launcher
│   └── logger.rs              # Buffered/throttled logger with 2 MB rotation
└── ui/
    ├── index.html             # Matte Carbon shell (42px topbar + 28px status bar)
    ├── style.css              # 3-layer CSS token design system
    ├── i18n.js                # 5-language dictionary (EN, IT, ES, FR, DE)
    ├── app.js                 # IPC bridge, dirty-checked frame loop, Canvas HSV picker
    ├── dashboard.js           # Telemetry strip, mini-preview & profile manager
    ├── lights.js              # Split workbench, top lightbar, 9-effect inspector
    └── settings.js            # Backend selector, Dynamic Lighting helper, Gamma, AFK
```

---

## Credits & Acknowledgments

Hardware LED IDs, key coordinates, and the HID++ RGB protocol reference in `Logitech_G316_X_98.js`, `src/layout.rs`, and `src/hid_backend.rs` are derived from the unofficial community plugin by **[purrk0t](https://github.com/purrk0t)**:

- **Repository:** https://github.com/purrk0t/g316x-signalrgb-plugin (`v2.0.0`, **MIT License**, `Copyright (c) 2026 purrk0t`)

---

## License & Disclaimer

Distributed under the **MIT License** — see [LICENSE](LICENSE) for full license text and third-party notices.

> **Disclaimer:** This is an unofficial community project and is not affiliated with, endorsed by, or supported by Logitech or SignalRGB. All trademarks belong to their respective owners.
