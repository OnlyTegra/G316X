# Logitech G316 X 98 RGB Controller (`g316x_rgb`)

A lightweight, native desktop application for real-time **per-key RGB** and **30-zone front light bar** control on the **Logitech G316 X 98** mechanical keyboard over HID++.

Built with **Rust** (`tao` + `wry` + `hidapi`) and an embedded, 100% offline **HTML/CSS/JS** interface rendered via Microsoft Edge WebView2 (Windows) or WebKitGTK (Linux).

---
> [!WARNING]
> **Logitech G HUB must be running** in the background for lighting effects to work.
> Because the Logitech G LED SDK takes control globally, other G HUB devices (e.g. mice) may lose their lighting while this app is active. To prevent this, enable **On-Board Memory Mode** on those devices in G HUB.

## Features

- **Per-Key & Light Bar Control:** Real-time control of all **97 RGB keys** and the **30-zone front LED diffuser bar** directly over Logitech HID++ (`VID 0x046D`, `PID 0xC36B`).
- **Low-CPU Event-Driven HID++ Engine:** G HUB-style diffing pipeline only transmits changed LED packets, keeping CPU and USB traffic near zero when lighting is static or idle.
- **Lighting Modes:**
  - **Static Color** with native color picker, HEX input, R/G/B sliders, and 8 quick presets.
  - **Synchronized Rainbow** with adjustable animation speed (`5–360 °/s`).
- **Interactive Keyboard Map:** Single-key click, modifier-click multi-selection, rubber-band marquee selection, and live hover tooltips.
- **Live Overview Dashboard:** Mini-keyboard preview, static/rainbow ratio bar, and active color palette breakdown.
- **System Tray Integration:** Closing the window with `X` hides the app to the system tray; the tray menu provides **Show** and **Quit** (which cleanly releases RGB control back to Logitech G HUB).
- **Persistent Configuration & Profiles:** Automatic `config.json` persistence in the OS user data directory, plus manual JSON profile **import / export**.
- **Auto-AFK Idle Handoff:** Configurable idle timeout (`10–600 s`) to automatically hand control back when away from the keyboard.
- **Optional Windows Autostart:** Toggleable startup entry via `HKCU\...\Run` launching with `--minimized`.
- **Multi-Language UI:** English (default), Italian, Spanish, French, and German with instant switching and saved preference.
- **100% Offline:** All frontend assets are embedded directly into the binary with zero external CDN dependencies.

---

## Screenshots

### Dashboard
Live connection status, AFK/idle state, mini-keyboard preview, static/rainbow breakdown, and quick profile save/load.

![Dashboard](docs/screenshots/dashboard.png)

### Lights Studio
Interactive 97-key + 30-zone LED bar map with click/multi-select, marquee selection, static color picker, presets, and synchronized rainbow controls.

![Lights Studio](docs/screenshots/lights.png)

### Settings
Windows autostart configuration, Auto-AFK idle handoff timeout, and application/hardware info.

![Settings](docs/screenshots/settings.png)

---

## Requirements

- **Rust toolchain:** 1.75+ recommended (Edition 2021)
- **Operating System:** Windows 10/11 with **Microsoft Edge WebView2 Runtime** (primary target)
- **Hardware:** Logitech G316 X 98 keyboard (`VID 0x046D`, `PID 0xC36B`)

> **Note on Logitech G HUB:** The app detects potential conflicts with Logitech G HUB when acquiring the HID++ interface. Exiting via **Quit** in the system tray (rather than force-killing the process) cleanly releases lighting control back to G HUB.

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
├── src/
│   ├── main.rs                # Application entry point, window & event loop
│   ├── state.rs               # Shared state, lighting config & persistence
│   ├── layout.rs              # 97-key + 30-zone keyboard layout definitions
│   ├── hid_backend.rs         # Logitech HID++ device communication & renderer
│   ├── ipc.rs                 # WebView ↔ Rust message bridge
│   ├── tray.rs                # System tray icon & context menu (Show / Quit)
│   ├── autostart.rs           # Windows HKCU Run registry autostart helper
│   ├── file_dialog.rs         # Native JSON profile import/export dialogs
│   ├── win_platform.rs        # Windows-specific platform helpers (idle/AFK, etc.)
│   └── logger.rs              # File/diagnostic logging helper
└── ui/
    ├── index.html             # Embedded app shell
    ├── style.css              # Offline UI styling
    ├── i18n.js                # Multi-language translations (EN, IT, ES, FR, DE)
    ├── app.js                 # Core UI controller & IPC client
    ├── dashboard.js           # Overview dashboard & live mini-keyboard preview
    ├── lights.js              # Interactive map, marquee select & color studio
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
