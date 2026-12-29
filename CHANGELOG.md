# Changelog

All notable changes to **Logitech G316 X 98 RGB Controller (`g316x_rgb`)** are documented in this file.

## [0.3.0] - 2026-12-29

### Added
- **Windows LampArray Backend (`src/backend/lamp_array.rs`):** Native WinRT `Windows.Devices.Lights.LampArray` output mode controlling **125 LEDs** (95 `Control` keys + 30 `Accent` top lightbar zones) at ~30 FPS while Logitech G HUB remains open, with zero USB collisions. Maps `Accent` zones by physical `Position.X` and `Control` keys via `VirtualKey` + normalized physical nearest-neighbor fallback. Includes a quick **Open Dynamic Lighting** button (`ms-settings:personalization-lighting`) in Settings when `IsAvailable == false`.
- **4 New Zero-Allocation RGB Effects:**
  - **Breathing** (`src/effects/breathing.rs`): Asymmetric organic curve with `Dual`/`Spectrum` color modes and `Sync`/`Invert`/`Wave` top-lightbar phase control.
  - **Aurora** (`src/effects/aurora.rs`): Multi-band drifting harmonic ribbons seamlessly spanning the top 30-zone bar and 97-key matrix (`Borealis`, `Sunset`, `Cyber`, `Custom`).
  - **Typing Heatmap** (`src/effects/heatmap.rs`): Reactive per-key thermal decay with physical neighbor spread and a center-out activity meter on the top lightbar (`Thermal`, `Plasma`, `Ice`, `Custom`).
  - **Scanner** (`src/effects/scanner.rs`): Anti-aliased beam with exponential trailing wake (`Bounce`, `Sweep`, `Dual`) and sharper core resolution on the 30-zone bar.
- **Global Color Pipeline (`src/effects/color_math.rs`):** Topbar **Global Brightness (`5–100%`)** slider and toggleable **Gamma 2.2 Correction** LUT for hardware output while keeping WebView sRGB previews accurate.
- **Diagnostic Probe CLI:** Added `--probe-lightbar-sdk [--hold-ms <N>]` to empirically inspect Logitech LED SDK exports, unused bitmap cells, and HID++ Interface 2 coexistence.
- **Windows Reliability:** Single-instance Win32 named mutex (`SingleInstanceGuard`), Explorer restart tray recovery (`TaskbarCreated`), synchronized `WM_ENDSESSION` shutdown flush, localized tray popup menu, atomic file writes (`write_file_atomic`), and buffered/throttled logging with 2 MB rotation.

### Changed
- **UI/UX Overhaul (Matte Carbon Hardware Studio):** Rebuilt `ui/*` with strict 3-layer CSS tokens, slim 42 px topbar + 28 px status bar, zero-scroll 2-column Lights workbench at `1260×780`, **top-aligned 30-zone lightbar** matching the physical G316 X 98 (`LIGHT_BAR_OFFSET_Y = 0.75`), sculpted matte PBT keycaps, inline dependency-free Canvas HSV color picker, segmented controls, 6-direction wave glyph grid, side-by-side Apply actions, and WAI-ARIA roving `tabindex` keyboard navigation.
- **Split IPC & Frame Streaming:** Separated event-driven / 1 Hz `__g316xOnState` from compact `u32` `__g316xOnFrame` with `Uint32Array` dirty-checking (**0 Hz** when static, AFK, or on Settings).
- **Engine & Backend Stability:**
  - Replaced busy-spin in `hid_backend.rs::pace_until` with sleep + fine spin (`<= 350 µs`), keeping conservative `DATA_PACKET_INTERVAL` (`1000 µs`) and `COMMIT_SETTLE_DELAY` (`2 ms`).
  - Replaced `reg.exe` spawn in `logi_led_sdk.rs` with native Win32 `RegOpenKeyExW` + 60 s cache.
  - Added lock-free `RenderSignal::try_notify()` for `WH_KEYBOARD_LL` hook wakeups.
  - Moved config disk I/O outside `KeyboardState` mutex; moved `frames_sent`/`actual_fps` to lock-free `RenderTelemetry`.
  - Enabled `timeBeginPeriod(1)` dynamically only during active animations.
  - Config format bumped to `v5` with transparent v1–v4 migration and safe legacy `"hybrid"` → `"sdk"` fallback.
- **Existing Effects Quality:** Upgraded `Starlight` (entropic seed, `f64` clock, active-slot mask) and `ReactiveRipple` (Reinhard soft-clipping, full outer taper, configurable background color, Turkish key `0x65`).

### Fixed
- Fixed SDK `keyname` mode false-disconnect loop when 0 keys changed.
- Fixed SDK `Delete` bitmap mapping (`(14, 2)` → `(15, 0)`).
- Fixed `autostart.rs` false positive when executable path moved.
- Fixed Lights Inspector button row wrapping (`Apply to Selection` / `Apply to All`) and effect card/panel sync mismatch.
- Fixed empty `ACTIVE PATH: --` display in Dashboard and unthrottled AFK timeout slider in Settings.
- Removed experimental Hybrid (dual SDK + HID++) mode due to hardware USB `ERROR_GEN_FAILURE` (`0x1F`) collisions on endpoint `0x8081` during concurrent G HUB streaming.

## [0.2.0] - 2026-12-28

### Added
- Logitech G LED Illumination SDK default backend (`sdk_legacy_led_x64.dll` via `libloading`) with optional HID++ fallback (`G316X_BACKEND=hid`).
- Modular effects (`Color Wave`, `Rainbow Full`, `Starlight`, `Reactive Ripple`) and visual style preview cards.
- Version badge in UI and refreshed screenshots.

## [0.1.0] - 2026-12-28

### Added
- Initial release with direct USB HID++ 2.0 RGB control for the Logitech G316 X 98 (97 keys + 30-zone lightbar), WebView2 offline UI, system tray integration, JSON profiles, Auto-AFK, Windows autostart, and 5-language i18n.
