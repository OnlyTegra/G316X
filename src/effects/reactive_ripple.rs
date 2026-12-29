//! Reactive ripple effect triggered by global keyboard keystrokes.
//!
//! Zero heap allocations occur during `tick` or `sample`: active ripples live
//! in a fixed-size stack array of [`MAX_RIPPLES`] slots.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::{
    hsv_to_rgb_f32, rgb_f32_to_u8, Effect, EffectContext, EffectParams, LedSpatialInfo,
    RippleColorMode, MAX_RIPPLE_FADE_MS, MAX_RIPPLE_SPEED, MIN_RIPPLE_FADE_MS, MIN_RIPPLE_SPEED,
};
use crate::layout::{KeyLayout, KEYS, KEY_COUNT};
use crate::logger;
use crate::state::{RenderSignal, RgbColor};

pub const MAX_RIPPLES: usize = 32;
const MIN_RING_THICKNESS: f32 = 0.70;
const MAX_RING_THICKNESS: f32 = 1.25;
const KEY_QUEUE_CAPACITY: usize = 64;
const KEY_QUEUE_MASK: usize = KEY_QUEUE_CAPACITY - 1;
const REPEAT_IDLE_RESET: Duration = Duration::from_millis(600);
const MAX_RIPPLE_TTL: Duration = Duration::from_secs(12);

fn ripple_debug_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var("G316X_RIPPLE_DEBUG")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
    })
}

/// Tracks key-down state so OS auto-repeat events are filtered while rapid
/// real double-taps (separated by key-up) always trigger cleanly.
struct KeyRepeatFilter {
    key_down: [Option<Instant>; KEY_COUNT],
}

impl KeyRepeatFilter {
    const fn new() -> Self {
        Self {
            key_down: [None; KEY_COUNT],
        }
    }

    fn should_accept_keydown(&mut self, key_index: usize, now: Instant) -> bool {
        if key_index >= KEY_COUNT {
            return false;
        }
        match self.key_down[key_index] {
            Some(prev) if now.duration_since(prev) < REPEAT_IDLE_RESET => {
                // Refresh timestamp so continuous OS repeats while holding a key stay suppressed.
                self.key_down[key_index] = Some(now);
                false
            }
            _ => true,
        }
    }

    fn mark_accepted(&mut self, key_index: usize, now: Instant) {
        if let Some(slot) = self.key_down.get_mut(key_index) {
            *slot = Some(now);
        }
    }

    fn on_keyup(&mut self, key_index: usize) {
        if let Some(slot) = self.key_down.get_mut(key_index) {
            *slot = None;
        }
    }
}

/// Cubic smoothstep curve on `[0.0, 1.0]`.
#[inline]
fn smoothstep(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Maps `ripple_fade_ms` linearly into a hollow ring thickness in `0.70..=1.25` key units.
#[inline]
fn compute_ring_thickness(ripple_fade_ms: u16) -> f32 {
    let fade_ms = ripple_fade_ms.clamp(MIN_RIPPLE_FADE_MS, MAX_RIPPLE_FADE_MS) as f32;
    let fade_t = (fade_ms - MIN_RIPPLE_FADE_MS as f32)
        / (MAX_RIPPLE_FADE_MS - MIN_RIPPLE_FADE_MS) as f32;
    MIN_RING_THICKNESS + fade_t * (MAX_RING_THICKNESS - MIN_RING_THICKNESS)
}

#[inline]
fn soft_clip_ripple_rgb(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let r = r.max(0.0);
    let g = g.max(0.0);
    let b = b.max(0.0);
    let max_c = r.max(g).max(b);
    if max_c <= 255.0 || !max_c.is_finite() {
        return (r.min(255.0), g.min(255.0), b.min(255.0));
    }
    let knee = 255.0;
    let compressed = knee * (max_c / (max_c + knee * 0.5));
    let k = compressed / max_c;
    (
        (r * k).clamp(0.0, 255.0),
        (g * k).clamp(0.0, 255.0),
        (b * k).clamp(0.0, 255.0),
    )
}

#[derive(Debug, Clone, Copy, Default)]
struct Ripple {
    active: bool,
    origin_x: f32,
    origin_y: f32,
    age_secs: f32,
    speed: f32,
    ring_thickness: f32,
    max_radius: f32,
    hue_seed: f32,
    max_ttl_secs: f32,
    cached_radius: f32,
    cached_inner_r: f32,
    cached_outer_r: f32,
    cached_inner_sq: f32,
    cached_outer_sq: f32,
    cached_inv_thickness: f32,
    cached_edge_fade: f32,
}

impl Ripple {
    #[inline]
    fn update_cache(&mut self) {
        let radius = self.age_secs * self.speed;
        let inner_r = (radius - self.ring_thickness).max(0.0);
        let outer_r = radius + self.ring_thickness;
        let inv_thickness = if self.ring_thickness > 0.0 {
            1.0 / self.ring_thickness
        } else {
            0.0
        };
        let end_progress = if self.max_radius > 0.0 {
            (radius / self.max_radius).clamp(0.0, 1.0)
        } else {
            1.0
        };
        // Smooth taper down to 0.0 across the outer 25% of max_radius.
        let edge_fade = if end_progress > 0.75 {
            1.0 - smoothstep((end_progress - 0.75) / 0.25)
        } else {
            1.0
        };

        self.cached_radius = radius;
        self.cached_inner_r = inner_r;
        self.cached_outer_r = outer_r;
        self.cached_inner_sq = inner_r * inner_r;
        self.cached_outer_sq = outer_r * outer_r;
        self.cached_inv_thickness = inv_thickness;
        self.cached_edge_fade = edge_fade;
    }
}

/// Fixed-capacity radial ripple animation engine driven by key indices.
#[derive(Debug, Clone)]
pub struct ReactiveRippleEffect {
    ripples: [Ripple; MAX_RIPPLES],
    active_slots: [u8; MAX_RIPPLES],
    active_len: usize,
}

impl Default for ReactiveRippleEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl ReactiveRippleEffect {
    pub fn new() -> Self {
        Self {
            ripples: [Ripple::default(); MAX_RIPPLES],
            active_slots: [0; MAX_RIPPLES],
            active_len: 0,
        }
    }

    #[inline]
    fn rebuild_active_slots(&mut self) {
        let mut len = 0usize;
        for (i, ripple) in self.ripples.iter().enumerate() {
            if ripple.active {
                self.active_slots[len] = i as u8;
                len += 1;
            }
        }
        self.active_len = len;
    }

    /// Spawns a new ripple centered on the unified matrix coordinates for `key_index`.
    ///
    /// If all [`MAX_RIPPLES`] slots are active, the oldest ripple (largest
    /// `age_secs`) is recycled.
    pub fn trigger_key_index(&mut self, key_index: usize, hue_seed: f32, params: &EffectParams) {
        let layout = KeyLayout::global();
        let Some(info) = layout.key(key_index) else {
            return;
        };

        let origin_x = info.x;
        let origin_y = info.y;
        let max_radius = layout.max_corner_distance(origin_x, origin_y);
        let speed = if params.ripple_speed.is_finite() {
            params.ripple_speed.clamp(MIN_RIPPLE_SPEED, MAX_RIPPLE_SPEED)
        } else {
            super::DEFAULT_RIPPLE_SPEED
        };
        let hue_seed = if hue_seed.is_finite() {
            hue_seed.rem_euclid(360.0)
        } else {
            0.0
        };
        let ring_thickness = compute_ring_thickness(params.ripple_fade_ms);

        let slot = match self.ripples.iter().position(|r| !r.active) {
            Some(idx) => idx,
            None => self
                .ripples
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| {
                    a.age_secs
                        .partial_cmp(&b.age_secs)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(idx, _)| idx)
                .unwrap_or(0),
        };

        let ttl_secs = ((max_radius + ring_thickness) / speed + 0.5).clamp(0.5, 12.0);
        let max_ttl_secs = ttl_secs.min(MAX_RIPPLE_TTL.as_secs_f32());

        let ripple = &mut self.ripples[slot];
        *ripple = Ripple {
            active: true,
            origin_x,
            origin_y,
            age_secs: 0.0,
            speed,
            ring_thickness,
            max_radius,
            hue_seed,
            max_ttl_secs,
            ..Ripple::default()
        };
        ripple.update_cache();
        self.rebuild_active_slots();
    }

    /// Samples overlapping ripples composited additively over `bg_color` with soft-clipping.
    pub fn sample_with_bg(
        &self,
        led: LedSpatialInfo,
        ctx: &EffectContext,
        params: &EffectParams,
        bg_color: RgbColor,
    ) -> RgbColor {
        if self.active_len == 0 {
            return bg_color;
        }

        let mut acc_r = bg_color.r as f32;
        let mut acc_g = bg_color.g as f32;
        let mut acc_b = bg_color.b as f32;

        for &slot in &self.active_slots[..self.active_len] {
            let ripple = &self.ripples[slot as usize];
            if !ripple.active || ripple.max_radius <= 0.0 || ripple.ring_thickness <= 0.0 {
                continue;
            }

            let dx = led.x - ripple.origin_x;
            let dy = led.y - ripple.origin_y;
            if dx.abs() >= ripple.cached_outer_r || dy.abs() >= ripple.cached_outer_r {
                continue;
            }

            let dist_sq = dx * dx + dy * dy;
            if dist_sq < ripple.cached_inner_sq || dist_sq >= ripple.cached_outer_sq {
                continue;
            }

            let d = dist_sq.sqrt();
            let delta = (d - ripple.cached_radius).abs();
            if delta >= ripple.ring_thickness {
                continue;
            }

            let t = (delta * ripple.cached_inv_thickness).clamp(0.0, 1.0);
            let ring = 0.5 * (1.0 + (std::f32::consts::PI * t).cos());
            let intensity = ring * ripple.cached_edge_fade;

            match params.ripple_color_mode {
                RippleColorMode::Rainbow => {
                    let hue = (ripple.hue_seed + ctx.phase_deg + d * 22.0).rem_euclid(360.0);
                    let (r, g, b) = hsv_to_rgb_f32(hue, 1.0, intensity);
                    acc_r += r;
                    acc_g += g;
                    acc_b += b;
                }
                RippleColorMode::Static => {
                    acc_r += params.ripple_color.r as f32 * intensity;
                    acc_g += params.ripple_color.g as f32 * intensity;
                    acc_b += params.ripple_color.b as f32 * intensity;
                }
            }
        }

        rgb_f32_to_u8(soft_clip_ripple_rgb(acc_r, acc_g, acc_b))
    }

    /// Returns `true` if at least one ripple is currently expanding.
    #[inline]
    pub fn has_active_ripples(&self) -> bool {
        self.active_len > 0
    }

    /// Returns the number of currently active ripples.
    #[inline]
    pub fn active_count(&self) -> usize {
        self.active_len
    }
}

impl Effect for ReactiveRippleEffect {
    fn name(&self) -> &'static str {
        "reactive_ripple"
    }

    fn tick(&mut self, dt_secs: f32, _ctx: &EffectContext, _params: &EffectParams) {
        if self.active_len == 0 || dt_secs <= 0.0 || !dt_secs.is_finite() {
            return;
        }

        let mut any_expired = false;
        for i in 0..self.active_len {
            let slot = self.active_slots[i] as usize;
            let ripple = &mut self.ripples[slot];
            if !ripple.active {
                any_expired = true;
                continue;
            }
            ripple.age_secs += dt_secs;
            let radius = ripple.age_secs * ripple.speed;
            if radius - ripple.ring_thickness > ripple.max_radius
                || ripple.age_secs >= ripple.max_ttl_secs
            {
                ripple.active = false;
                any_expired = true;
            } else {
                ripple.update_cache();
            }
        }
        if any_expired {
            self.rebuild_active_slots();
        }
    }

    fn sample(&self, led: LedSpatialInfo, ctx: &EffectContext, params: &EffectParams) -> RgbColor {
        self.sample_with_bg(led, ctx, params, RgbColor::new(0, 0, 0))
    }
}

/// Maps a PS/2 Set-1 hardware scan code and extended-key flag to the exact
/// physical index in [`KEYS`], independent of the active OS keyboard layout.
pub fn map_scan_code_to_key_index(scan_code: u32, is_extended: bool) -> Option<usize> {
    match scan_code {
        0x01 => Some(37), // Escape
        0x02..=0x0A => Some(26 + (scan_code - 0x02) as usize), // 1..=9
        0x0B => Some(35), // 0
        0x0C => Some(41), // Minus / IT '
        0x0D => Some(42), // Equal / IT ì
        0x0E => Some(38), // Backspace
        0x0F => Some(39), // Tab

        // Top alpha row: Q W E R T Y U I O P
        0x10 => Some(16), // Q
        0x11 => Some(22), // W
        0x12 => Some(4),  // E
        0x13 => Some(17), // R
        0x14 => Some(19), // T
        0x15 => Some(24), // Y
        0x16 => Some(20), // U
        0x17 => Some(8),  // I
        0x18 => Some(14), // O
        0x19 => Some(15), // P
        0x1A => Some(43), // Left Bracket / IT è
        0x1B => Some(44), // Right Bracket / IT +

        0x1C => Some(if is_extended { 75 } else { 36 }), // Numpad Enter / Enter
        0x1D => Some(if is_extended { 93 } else { 89 }), // Right Ctrl / Left Ctrl

        // Home alpha row: A S D F G H J K L
        0x1E => Some(0),  // A
        0x1F => Some(18), // S
        0x20 => Some(3),  // D
        0x21 => Some(5),  // F
        0x22 => Some(6),  // G
        0x23 => Some(7),  // H
        0x24 => Some(9),  // J
        0x25 => Some(10), // K
        0x26 => Some(11), // L
        0x27 => Some(46), // Semicolon / IT ò
        0x28 => Some(47), // Quote / IT à
        0x29 => Some(48), // Grave / IT \
        0x2A => Some(90), // Left Shift
        0x2B => Some(45), // Backslash / IT ù

        // Bottom alpha row: Z X C V B N M
        0x2C => Some(25), // Z
        0x2D => Some(23), // X
        0x2E => Some(2),  // C
        0x2F => Some(21), // V
        0x30 => Some(1),  // B
        0x31 => Some(13), // N
        0x32 => Some(12), // M
        0x33 => Some(49), // Comma
        0x34 => Some(50), // Period
        0x35 => Some(if is_extended { 71 } else { 51 }), // Numpad Divide / Slash (IT -)
        0x36 => Some(94), // Right Shift (is_extended == false on Windows hardware)
        0x37 => (!is_extended).then_some(72), // Numpad Multiply
        0x38 => Some(if is_extended { 95 } else { 91 }), // Right Alt / Left Alt
        0x39 => Some(40), // Space
        0x3A => Some(52), // Caps Lock

        // Function row
        0x3B..=0x44 => Some(53 + (scan_code - 0x3B) as usize), // F1..=F10
        0x57 => Some(63), // F11
        0x58 => Some(64), // F12

        // Numpad & navigation
        0x45 => Some(70), // Num Lock
        0x47 => Some(82), // Numpad 7
        0x48 => Some(if is_extended { 69 } else { 83 }), // Arrow Up / Numpad 8
        0x49 => Some(84), // Numpad 9
        0x4A => Some(73), // Numpad Minus
        0x4B => Some(if is_extended { 67 } else { 79 }), // Arrow Left / Numpad 4
        0x4C => Some(80), // Numpad 5
        0x4D => Some(if is_extended { 66 } else { 81 }), // Arrow Right / Numpad 6
        0x4E => Some(74), // Numpad Plus
        0x4F => Some(76), // Numpad 1
        0x50 => Some(if is_extended { 68 } else { 77 }), // Arrow Down / Numpad 2
        0x51 => Some(78), // Numpad 3
        0x52 => Some(85), // Numpad 0
        0x53 => Some(if is_extended { 65 } else { 86 }), // Delete / Numpad Decimal

        // ISO / Turkish special keys
        0x56 => Some(87), // ISO Key Left Of Z
        0x73 => Some(88), // Turkish Key Above Right Shift (0x65)

        // Windows key (map RWin to LWin slot so RWin works cleanly)
        0x5B | 0x5C if is_extended => Some(92), // Left Win / Right Win

        _ => None,
    }
}

/// Returns `true` for the synthetic Left Ctrl keystroke Windows emits
/// immediately before Right Alt when the user presses AltGr.
#[inline]
pub fn is_synthetic_altgr_lctrl(vk_code: u32, scan_code: u32) -> bool {
    vk_code == 0xA2
        && (scan_code == 0x21D || ((scan_code & 0xFF) == 0x1D && (scan_code & 0xFF00) != 0))
}

/// Maps a keyboard hook event to a key index in [`KEYS`], preferring the
/// physical PS/2 Set-1 `scan_code` first and falling back to `vk_code`.
pub fn map_key_event_to_key_index(
    vk_code: u32,
    scan_code: u32,
    is_extended: bool,
) -> Option<usize> {
    if is_synthetic_altgr_lctrl(vk_code, scan_code) {
        return None;
    }
    let sc = scan_code & 0xFF;
    if sc != 0 {
        if let Some(idx) = map_scan_code_to_key_index(sc, is_extended) {
            return Some(idx);
        }
    }
    map_vk_to_key_index(vk_code, is_extended)
}

/// Maps a Windows Virtual Key code (`vk`) and extended-key flag to the exact
/// index in [`KEYS`].
pub fn map_vk_to_key_index(vk: u32, is_extended: bool) -> Option<usize> {
    match vk {
        // A-Z -> indices 0..=25
        0x41..=0x5A => Some((vk - 0x41) as usize),

        // Number row 1-9 -> indices 26..=34, 0 -> index 35
        0x31..=0x39 => Some(26 + (vk - 0x31) as usize),
        0x30 => Some(35),

        // F1-F12 -> indices 53..=64
        0x70..=0x7B => Some(53 + (vk - 0x70) as usize),

        // Main block
        0x0D => Some(if is_extended { 75 } else { 36 }), // VK_RETURN (Numpad Enter / Enter)
        0x1B => Some(37),                               // VK_ESCAPE
        0x08 => Some(38),                               // VK_BACK
        0x09 => Some(39),                               // VK_TAB
        0x20 => Some(40),                               // VK_SPACE
        0xBD => Some(41),                               // VK_OEM_MINUS
        0xBB => Some(42),                               // VK_OEM_PLUS
        0xDB => Some(43),                               // VK_OEM_4 ('[')
        0xDD => Some(44),                               // VK_OEM_6 (']')
        0xDC => Some(45),                               // VK_OEM_5 ('\')
        0xBA => Some(46),                               // VK_OEM_1 (';')
        0xDE => Some(47),                               // VK_OEM_7 ('\'')
        0xC0 => Some(48),                               // VK_OEM_3 ('`')
        0xBC => Some(49),                               // VK_OEM_COMMA
        0xBE => Some(50),                               // VK_OEM_PERIOD
        0xBF => Some(51),                               // VK_OEM_2 ('/')
        0x14 => Some(52),                               // VK_CAPITAL

        // Navigation
        0x2E => Some(65), // VK_DELETE
        0x27 => Some(66), // VK_RIGHT
        0x25 => Some(67), // VK_LEFT
        0x28 => Some(68), // VK_DOWN
        0x26 => Some(69), // VK_UP

        // Numpad
        0x90 => Some(70), // VK_NUMLOCK
        0x6F => Some(71), // VK_DIVIDE
        0x6A => Some(72), // VK_MULTIPLY
        0x6D => Some(73), // VK_SUBTRACT
        0x6B => Some(74), // VK_ADD
        0x61 => Some(76), // VK_NUMPAD1
        0x62 => Some(77), // VK_NUMPAD2
        0x63 => Some(78), // VK_NUMPAD3
        0x64 => Some(79), // VK_NUMPAD4
        0x65 => Some(80), // VK_NUMPAD5
        0x66 => Some(81), // VK_NUMPAD6
        0x67 => Some(82), // VK_NUMPAD7
        0x68 => Some(83), // VK_NUMPAD8
        0x69 => Some(84), // VK_NUMPAD9
        0x60 => Some(85), // VK_NUMPAD0
        0x6E => Some(86), // VK_DECIMAL

        // ISO / Turkish special keys
        0xE2 => Some(87), // VK_OEM_102
        0xC1 => Some(88), // VK_ABNT_C1 / Turkish Key Above Right Shift (0x65)

        // Modifiers
        0xA2 => Some(89),                               // VK_LCONTROL
        0xA0 => Some(90),                               // VK_LSHIFT
        0xA4 => Some(91),                               // VK_LMENU
        0x5B | 0x5C => Some(92),                        // VK_LWIN / VK_RWIN
        0xA3 => Some(93),                               // VK_RCONTROL
        0xA1 => Some(94),                               // VK_RSHIFT
        0xA5 => Some(95),                               // VK_RMENU
        0x11 => Some(if is_extended { 93 } else { 89 }), // VK_CONTROL
        0x10 => Some(if is_extended { 94 } else { 90 }), // VK_SHIFT
        0x12 => Some(if is_extended { 95 } else { 91 }), // VK_MENU

        _ => None,
    }
}

/// Lock-free single-producer / single-consumer atomic ring buffer for passing
/// key indices from the keyboard hook thread to the render thread.
#[cfg(any(windows, test))]
struct LockFreeKeyQueue {
    slots: [AtomicUsize; KEY_QUEUE_CAPACITY],
    head: AtomicUsize, // consumer (render thread)
    tail: AtomicUsize, // producer (hook thread)
}

#[cfg(any(windows, test))]
impl LockFreeKeyQueue {
    fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| AtomicUsize::new(0)),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    #[inline]
    fn push(&self, key_index: usize) -> bool {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);
        if tail.wrapping_sub(head) >= KEY_QUEUE_CAPACITY {
            return false;
        }
        self.slots[tail & KEY_QUEUE_MASK].store(key_index, Ordering::Relaxed);
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        true
    }

    #[inline]
    fn drain_into(&self, out: &mut Vec<usize>) {
        out.clear();
        let mut head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);
        while head != tail {
            out.push(self.slots[head & KEY_QUEUE_MASK].load(Ordering::Relaxed));
            head = head.wrapping_add(1);
        }
        self.head.store(head, Ordering::Release);
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::thread::{self, JoinHandle};

    const WH_KEYBOARD_LL: i32 = 13;
    const HC_ACTION: i32 = 0;
    const WM_KEYDOWN: usize = 0x0100;
    const WM_KEYUP: usize = 0x0101;
    const WM_SYSKEYDOWN: usize = 0x0104;
    const WM_SYSKEYUP: usize = 0x0105;
    const WM_QUIT: u32 = 0x0012;
    const LLKHF_EXTENDED: u32 = 0x01;
    const LLKHF_UP: u32 = 0x80;

    type Hhook = *mut c_void;
    type Hmodule = *mut c_void;
    type Hwnd = *mut c_void;
    type Wparam = usize;
    type Lparam = isize;
    type Lresult = isize;
    type HookProc = unsafe extern "system" fn(i32, Wparam, Lparam) -> Lresult;

    #[repr(C)]
    struct KbdLlHookStruct {
        vk_code: u32,
        scan_code: u32,
        flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        w_param: Wparam,
        l_param: Lparam,
        time: u32,
        pt: Point,
        l_private: u32,
    }

    #[link(name = "user32")]
    #[allow(clashing_extern_declarations)]
    extern "system" {
        fn SetWindowsHookExW(
            id_hook: i32,
            lpfn: HookProc,
            hmod: Hmodule,
            dw_thread_id: u32,
        ) -> Hhook;
        fn UnhookWindowsHookEx(hhk: Hhook) -> i32;
        fn CallNextHookEx(hhk: Hhook, n_code: i32, w_param: Wparam, l_param: Lparam) -> Lresult;
        fn GetMessageW(
            lp_msg: *mut Msg,
            h_wnd: Hwnd,
            w_msg_filter_min: u32,
            w_msg_filter_max: u32,
        ) -> i32;
        fn PostThreadMessageW(id_thread: u32, msg: u32, w_param: Wparam, l_param: Lparam) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> Hmodule;
        fn GetCurrentThreadId() -> u32;
    }

    struct HookSharedState {
        queue: Arc<LockFreeKeyQueue>,
        signal: Arc<RenderSignal>,
        repeat_filter: KeyRepeatFilter,
    }

    static HOOK_STATE: Mutex<Option<HookSharedState>> = Mutex::new(None);

    unsafe extern "system" fn keyboard_hook_proc(
        code: i32,
        w_param: Wparam,
        l_param: Lparam,
    ) -> Lresult {
        if code == HC_ACTION && l_param != 0 {
            let kb = &*(l_param as *const KbdLlHookStruct);
            let is_llkhf_up = (kb.flags & LLKHF_UP) != 0;
            let is_keyup = w_param == WM_KEYUP || w_param == WM_SYSKEYUP || is_llkhf_up;
            let is_keydown = (w_param == WM_KEYDOWN || w_param == WM_SYSKEYDOWN) && !is_llkhf_up;

            if is_keydown || is_keyup {
                let is_extended = (kb.flags & LLKHF_EXTENDED) != 0;

                if let Some(key_index) =
                    map_key_event_to_key_index(kb.vk_code, kb.scan_code, is_extended)
                {
                    let mut notify_signal: Option<Arc<RenderSignal>> = None;
                    let mut accepted = false;

                    if let Ok(mut guard) = HOOK_STATE.try_lock() {
                        if let Some(state) = guard.as_mut() {
                            if is_keyup {
                                state.repeat_filter.on_keyup(key_index);
                            } else {
                                let now = Instant::now();
                                if state.repeat_filter.should_accept_keydown(key_index, now)
                                    && state.queue.push(key_index)
                                {
                                    state.repeat_filter.mark_accepted(key_index, now);
                                    notify_signal = Some(Arc::clone(&state.signal));
                                    accepted = true;
                                }
                            }
                        }
                    }

                    if accepted && ripple_debug_enabled() {
                        let key_name = KEYS
                            .get(key_index)
                            .map(|k| k.name)
                            .unwrap_or("unknown");
                        let (origin_x, origin_y) = KeyLayout::global()
                            .key(key_index)
                            .map(|k| (k.x, k.y))
                            .unwrap_or((0.0, 0.0));
                        logger::info(
                            "ripple",
                            &format!(
                                "keydown key_index={key_index} key_name={key_name:?} origin=({origin_x:.2}, {origin_y:.2}) timestamp_ms={}",
                                kb.time
                            ),
                        );
                    }

                    if let Some(signal) = notify_signal {
                        signal.try_notify();
                    }
                }
            }
        }

        CallNextHookEx(std::ptr::null_mut(), code, w_param, l_param)
    }

    /// Background low-level keyboard hook listener for Windows.
    pub struct GlobalKeyListener {
        queue: Arc<LockFreeKeyQueue>,
        active: Arc<AtomicBool>,
        thread_id: u32,
        thread: Option<JoinHandle<()>>,
    }

    impl GlobalKeyListener {
        pub fn start(signal: Arc<RenderSignal>) -> Self {
            let queue = Arc::new(LockFreeKeyQueue::new());
            let active = Arc::new(AtomicBool::new(false));
            let (ready_tx, ready_rx) = mpsc::sync_channel::<(u32, bool)>(1);

            let queue_for_thread = Arc::clone(&queue);
            let active_for_thread = Arc::clone(&active);

            let spawn_result = thread::Builder::new()
                .name("g316x-key-hook".to_string())
                .spawn(move || {
                    let tid = unsafe { GetCurrentThreadId() };

                    {
                        let mut guard = match HOOK_STATE.lock() {
                            Ok(g) => g,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                        *guard = Some(HookSharedState {
                            queue: queue_for_thread,
                            signal,
                            repeat_filter: KeyRepeatFilter::new(),
                        });
                    }

                    let hook = unsafe {
                        let hmod = GetModuleHandleW(std::ptr::null());
                        SetWindowsHookExW(WH_KEYBOARD_LL, keyboard_hook_proc, hmod, 0)
                    };

                    if hook.is_null() {
                        logger::warn(
                            "ripple",
                            "Impossibile installare l'hook globale tastiera (WH_KEYBOARD_LL); ripple disattivato.",
                        );
                        let mut guard = match HOOK_STATE.lock() {
                            Ok(g) => g,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                        *guard = None;
                        let _ = ready_tx.send((0, false));
                        return;
                    }

                    active_for_thread.store(true, Ordering::Release);
                    let _ = ready_tx.send((tid, true));
                    logger::info("ripple", "Hook globale tastiera WH_KEYBOARD_LL avviato.");

                    let mut msg = Msg {
                        hwnd: std::ptr::null_mut(),
                        message: 0,
                        w_param: 0,
                        l_param: 0,
                        time: 0,
                        pt: Point { x: 0, y: 0 },
                        l_private: 0,
                    };

                    unsafe {
                        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
                        let _ = UnhookWindowsHookEx(hook);
                    }

                    active_for_thread.store(false, Ordering::Release);
                    {
                        let mut guard = match HOOK_STATE.lock() {
                            Ok(g) => g,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                        *guard = None;
                    }
                    logger::info("ripple", "Hook globale tastiera WH_KEYBOARD_LL terminato.");
                });

            let (thread_id, thread) = match spawn_result {
                Ok(handle) => {
                    let (tid, _ok) = ready_rx.recv().unwrap_or((0, false));
                    (tid, Some(handle))
                }
                Err(err) => {
                    logger::warn(
                        "ripple",
                        &format!("Impossibile avviare thread g316x-key-hook: {err}"),
                    );
                    (0, None)
                }
            };

            Self {
                queue,
                active,
                thread_id,
                thread,
            }
        }

        pub fn drain_pressed_keys(&self, out: &mut Vec<usize>) {
            self.queue.drain_into(out);
        }

        pub fn is_active(&self) -> bool {
            self.active.load(Ordering::Acquire)
        }

        pub fn shutdown(&mut self) {
            if self.thread_id != 0 {
                unsafe {
                    let _ = PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
                }
                self.thread_id = 0;
            }
            if let Some(handle) = self.thread.take() {
                let _ = handle.join();
            }
            self.active.store(false, Ordering::Release);
        }
    }

    impl Drop for GlobalKeyListener {
        fn drop(&mut self) {
            self.shutdown();
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    /// No-op global keyboard listener stub for non-Windows platforms.
    pub struct GlobalKeyListener;

    impl GlobalKeyListener {
        pub fn start(_signal: Arc<RenderSignal>) -> Self {
            Self
        }

        pub fn drain_pressed_keys(&self, _out: &mut Vec<usize>) {}

        pub fn is_active(&self) -> bool {
            false
        }

        pub fn shutdown(&mut self) {}
    }
}

pub use platform::GlobalKeyListener;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::{
        led_spatial_info, DEFAULT_RIPPLE_FADE_MS, DEFAULT_RIPPLE_SPEED,
    };
    use crate::layout::{KEYS, LIGHT_BAR_COUNT};
    use crate::state::LedIndex;

    fn default_params() -> EffectParams {
        EffectParams {
            ripple_color_mode: RippleColorMode::Rainbow,
            ripple_color: RgbColor::new(0, 200, 255),
            ripple_fade_ms: DEFAULT_RIPPLE_FADE_MS,
            ripple_speed: DEFAULT_RIPPLE_SPEED,
            ..EffectParams::default()
        }
    }

    fn key_spatial(key_index: usize) -> LedSpatialInfo {
        led_spatial_info(LedIndex::Key(key_index))
    }

    fn bar_spatial(bar_index: usize) -> LedSpatialInfo {
        led_spatial_info(LedIndex::LightBar(bar_index))
    }

    fn is_lit(c: RgbColor) -> bool {
        c.r > 0 || c.g > 0 || c.b > 0
    }

    #[test]
    fn test_idle_is_black() {
        let effect = ReactiveRippleEffect::new();
        let params = default_params();
        let ctx = EffectContext {
            phase_deg: 0.0,
            time_secs: 0.0,
            speed_deg_per_sec: 0.0,
        };

        assert!(!effect.has_active_ripples());
        assert_eq!(effect.active_count(), 0);

        for i in 0..KEY_COUNT {
            assert_eq!(
                effect.sample(key_spatial(i), &ctx, &params),
                RgbColor::new(0, 0, 0),
                "expected key {} ({}) to be black when idle",
                i,
                KEYS[i].name
            );
        }
        for i in 0..LIGHT_BAR_COUNT {
            assert_eq!(
                effect.sample(bar_spatial(i), &ctx, &params),
                RgbColor::new(0, 0, 0),
                "expected light bar zone {} to be black when idle",
                i
            );
        }
    }

    #[test]
    fn test_pressed_key_lit_initially_then_returns_to_exact_black() {
        let mut effect = ReactiveRippleEffect::new();
        let mut params = default_params();
        params.ripple_color_mode = RippleColorMode::Static;
        params.ripple_color = RgbColor::new(0, 220, 255);
        params.ripple_fade_ms = DEFAULT_RIPPLE_FADE_MS;
        params.ripple_speed = 12.0;

        let ctx = EffectContext {
            phase_deg: 0.0,
            time_secs: 0.0,
            speed_deg_per_sec: 0.0,
        };

        let w_idx = map_vk_to_key_index(0x57, false).expect("W key index");
        effect.trigger_key_index(w_idx, 0.0, &params);
        let ripple = effect.ripples.iter().find(|r| r.active).expect("active ripple");
        let ring_thickness = ripple.ring_thickness;
        let speed = ripple.speed;
        assert!((MIN_RING_THICKNESS..=MAX_RING_THICKNESS).contains(&ring_thickness));

        // Initially (radius == 0.0), the pressed key is at peak brightness.
        let initial = effect.sample(key_spatial(w_idx), &ctx, &params);
        assert_eq!(initial, params.ripple_color);

        // At t = 0, immediate neighbors within ring_thickness are lit and all
        // distant keys (and light bar zones) are exact (0, 0, 0).
        let layout = KeyLayout::global();
        let origin_led = key_spatial(w_idx);
        let mut black_distant = 0usize;
        for i in 0..KEY_COUNT {
            let led = key_spatial(i);
            let dist = layout.distance(led.x, led.y, origin_led.x, origin_led.y);
            let color = effect.sample(led, &ctx, &params);
            if dist < ring_thickness {
                assert!(
                    is_lit(color),
                    "key {} ({}) at dist={dist:.3} < ring_thickness={ring_thickness:.3} should be lit at t=0",
                    i,
                    KEYS[i].name
                );
            } else {
                assert_eq!(
                    color,
                    RgbColor::new(0, 0, 0),
                    "distant key {} ({}) at dist={dist:.3} >= ring_thickness={ring_thickness:.3} must be exact black at t=0",
                    i,
                    KEYS[i].name
                );
                black_distant += 1;
            }
        }
        assert!(black_distant > 0, "expected distant keys to remain black at t=0");
        for i in 0..LIGHT_BAR_COUNT {
            let led = bar_spatial(i);
            let dist = layout.distance(led.x, led.y, origin_led.x, origin_led.y);
            let color = effect.sample(led, &ctx, &params);
            if dist >= ring_thickness {
                assert_eq!(
                    color,
                    RgbColor::new(0, 0, 0),
                    "distant light bar zone {} at dist={dist:.3} must be exact black at t=0",
                    i
                );
            }
        }

        // With MAX_RIPPLE_FADE_MS (ring_thickness == 1.25 > 1.0), immediate neighbors
        // at distance 1.0 are also lit at t = 0 while distant keys stay exact (0, 0, 0).
        let mut wide_effect = ReactiveRippleEffect::new();
        let mut wide_params = params.clone();
        wide_params.ripple_fade_ms = MAX_RIPPLE_FADE_MS;
        wide_effect.trigger_key_index(w_idx, 0.0, &wide_params);
        let wide_thickness = wide_effect
            .ripples
            .iter()
            .find(|r| r.active)
            .expect("active wide ripple")
            .ring_thickness;
        let mut wide_lit_neighbors = 0usize;
        for i in 0..KEY_COUNT {
            let led = key_spatial(i);
            let dist = layout.distance(led.x, led.y, origin_led.x, origin_led.y);
            let color = wide_effect.sample(led, &ctx, &wide_params);
            if dist < wide_thickness {
                if i != w_idx {
                    assert!(
                        is_lit(color),
                        "neighbor key {} ({}) at dist={dist:.3} < ring_thickness={wide_thickness:.3} should be lit at t=0",
                        i,
                        KEYS[i].name
                    );
                    wide_lit_neighbors += 1;
                }
            } else {
                assert_eq!(
                    color,
                    RgbColor::new(0, 0, 0),
                    "distant key {} ({}) at dist={dist:.3} >= ring_thickness={wide_thickness:.3} must be exact black at t=0",
                    i,
                    KEYS[i].name
                );
            }
        }
        assert!(
            wide_lit_neighbors > 0,
            "expected immediate neighbors within ring_thickness={wide_thickness:.3} to be lit at t=0"
        );

        // Exactly at radius == ring_thickness, delta == ring_thickness -> exact black.
        let dt_to_tail = ring_thickness / speed;
        effect.tick(dt_to_tail, &ctx, &params);
        assert_eq!(
            effect.sample(key_spatial(w_idx), &ctx, &params),
            RgbColor::new(0, 0, 0),
            "pressed key must return to exact (0, 0, 0) as soon as radius >= ring_thickness"
        );
    }

    #[test]
    fn test_strict_black_ahead_and_behind_wavefront() {
        let mut effect = ReactiveRippleEffect::new();
        let mut params = default_params();
        params.ripple_color_mode = RippleColorMode::Static;
        params.ripple_color = RgbColor::new(255, 80, 40);
        params.ripple_fade_ms = DEFAULT_RIPPLE_FADE_MS;
        params.ripple_speed = 10.0;

        let ctx = EffectContext {
            phase_deg: 0.0,
            time_secs: 0.0,
            speed_deg_per_sec: 0.0,
        };

        let layout = KeyLayout::global();
        let origin_idx = map_vk_to_key_index(0x47, false).expect("G key index"); // Near center
        effect.trigger_key_index(origin_idx, 0.0, &params);

        let (speed, origin_x, origin_y, ring_thickness) = {
            let ripple = effect.ripples.iter().find(|r| r.active).expect("active ripple");
            (ripple.speed, ripple.origin_x, ripple.origin_y, ripple.ring_thickness)
        };
        let target_radius = 4.0;
        let dt = target_radius / speed;
        effect.tick(dt, &ctx, &params);

        let radius = speed * dt;
        let mut lit_on_front = 0usize;
        let mut black_behind = 0usize;
        let mut black_ahead = 0usize;

        // Explicitly verify origin key is exact (0, 0, 0) behind the wavefront.
        assert_eq!(
            effect.sample(key_spatial(origin_idx), &ctx, &params),
            RgbColor::new(0, 0, 0),
            "origin key {} ({}) must be exact black behind the wavefront",
            origin_idx,
            KEYS[origin_idx].name
        );

        for i in 0..KEY_COUNT {
            let led = key_spatial(i);
            let dist = layout.distance(led.x, led.y, origin_x, origin_y);
            let color = effect.sample(led, &ctx, &params);

            if dist <= radius - ring_thickness {
                assert_eq!(
                    color,
                    RgbColor::new(0, 0, 0),
                    "key {} ({}) behind ring dist={dist:.3} <= {:.3} must be black, got {color:?}",
                    i,
                    KEYS[i].name,
                    radius - ring_thickness
                );
                black_behind += 1;
            } else if dist >= radius + ring_thickness {
                assert_eq!(
                    color,
                    RgbColor::new(0, 0, 0),
                    "key {} ({}) ahead of ring dist={dist:.3} >= {:.3} must be black, got {color:?}",
                    i,
                    KEYS[i].name,
                    radius + ring_thickness
                );
                black_ahead += 1;
            } else if (dist - radius).abs() < 0.45 {
                assert!(
                    is_lit(color),
                    "key {} ({}) near wavefront dist={dist:.3} (r={radius:.3}) should be lit",
                    i,
                    KEYS[i].name
                );
                lit_on_front += 1;
            }
        }
        assert!(lit_on_front > 0, "expected at least one key lit on the wavefront");
        assert!(black_behind > 0, "expected keys behind the wavefront to be exact black");
        assert!(black_ahead > 0, "expected keys ahead of the wavefront to be exact black");
    }

    #[test]
    fn test_ripple_travels_to_farthest_corner_and_expires() {
        let mut effect = ReactiveRippleEffect::new();
        let mut params = default_params();
        params.ripple_speed = MIN_RIPPLE_SPEED;
        params.ripple_fade_ms = MIN_RIPPLE_FADE_MS;

        let ctx = EffectContext {
            phase_deg: 0.0,
            time_secs: 0.0,
            speed_deg_per_sec: 0.0,
        };

        let layout = KeyLayout::global();
        let esc_idx = 37; // Escape (top-left)
        let numpad_enter_idx = 75; // Numpad Enter (bottom-right)
        let bar_30_idx = 29; // Bar 30 (far right bottom)

        effect.trigger_key_index(esc_idx, 0.0, &params);
        assert!(effect.has_active_ripples());
        assert_eq!(effect.active_count(), 1);

        let (origin_x, origin_y, speed, ring_thickness, max_radius) = {
            let r = effect.ripples.iter().find(|r| r.active).expect("active ripple");
            (r.origin_x, r.origin_y, r.speed, r.ring_thickness, r.max_radius)
        };

        // Wave reaches Numpad Enter and lights it up.
        let numpad_led = key_spatial(numpad_enter_idx);
        let numpad_dist = layout.distance(numpad_led.x, numpad_led.y, origin_x, origin_y);
        let dt_numpad = numpad_dist / speed;
        effect.tick(dt_numpad, &ctx, &params);
        assert!(effect.has_active_ripples());
        assert!(
            is_lit(effect.sample(numpad_led, &ctx, &params)),
            "expected Numpad Enter (idx 75) to be lit when wavefront arrives"
        );

        // Wave reaches Bar 30 and lights it up.
        let bar_led = bar_spatial(bar_30_idx);
        let bar_dist = layout.distance(bar_led.x, bar_led.y, origin_x, origin_y);
        let dt_bar = (bar_dist / speed) - dt_numpad;
        if dt_bar > 0.0 {
            effect.tick(dt_bar, &ctx, &params);
        }
        assert!(effect.has_active_ripples());
        assert!(
            is_lit(effect.sample(bar_led, &ctx, &params)),
            "expected Bar 30 (idx 29) to be lit when wavefront arrives"
        );

        // Still active right at max_radius + ring_thickness (expiration is strictly >).
        let current_age = effect.ripples.iter().find(|r| r.active).unwrap().age_secs;
        let age_at_boundary = (max_radius + ring_thickness) / speed;
        if age_at_boundary > current_age {
            effect.tick(age_at_boundary - current_age - 0.001, &ctx, &params);
        }
        assert!(
            effect.has_active_ripples(),
            "ripple should remain active until radius > max_radius + ring_thickness"
        );

        // Step past max_radius + ring_thickness: ripple expires and cleans up completely.
        effect.tick(0.05, &ctx, &params);
        assert!(!effect.has_active_ripples());
        assert_eq!(effect.active_count(), 0);
        for i in 0..KEY_COUNT {
            assert_eq!(
                effect.sample(key_spatial(i), &ctx, &params),
                RgbColor::new(0, 0, 0),
                "expected key {} ({}) to be black after expiration",
                i,
                KEYS[i].name
            );
        }
        for i in 0..LIGHT_BAR_COUNT {
            assert_eq!(
                effect.sample(bar_spatial(i), &ctx, &params),
                RgbColor::new(0, 0, 0),
                "expected light bar zone {} to be black after expiration",
                i
            );
        }
    }

    #[test]
    fn test_multiple_overlapping_ripples_fuse_without_overflow() {
        let mut effect = ReactiveRippleEffect::new();
        let mut params = default_params();
        params.ripple_color_mode = RippleColorMode::Static;
        params.ripple_color = RgbColor::new(200, 180, 150);

        let ctx = EffectContext {
            phase_deg: 0.0,
            time_secs: 0.0,
            speed_deg_per_sec: 0.0,
        };

        let a_idx = map_vk_to_key_index(0x41, false).expect("A key index");
        let s_idx = map_vk_to_key_index(0x53, false).expect("S key index");
        let d_idx = map_vk_to_key_index(0x44, false).expect("D key index");

        // Trigger overlapping ripples; soft-clipping preserves hue ratios without clipping to flat white.
        effect.trigger_key_index(a_idx, 0.0, &params);
        effect.trigger_key_index(a_idx, 60.0, &params);
        effect.trigger_key_index(s_idx, 120.0, &params);
        effect.trigger_key_index(d_idx, 180.0, &params);
        assert_eq!(effect.active_count(), 4);

        let saturated = effect.sample(key_spatial(a_idx), &ctx, &params);
        assert!(saturated.r >= saturated.g && saturated.g >= saturated.b);
        assert!(saturated.r > 0 && saturated.r <= 255);
        assert_ne!(saturated, RgbColor::new(255, 255, 255));

        // Verify all MAX_RIPPLES + overflow recycling works cleanly without panic.
        for i in 0..(MAX_RIPPLES + 8) {
            effect.trigger_key_index(i % KEY_COUNT, i as f32 * 15.0, &params);
            effect.tick(0.005, &ctx, &params);
        }
        assert_eq!(effect.active_count(), MAX_RIPPLES);
        let _ = effect.sample(key_spatial(a_idx), &ctx, &params);
    }

    #[test]
    fn test_two_concurrent_expanding_rings_do_not_cancel() {
        let mut effect = ReactiveRippleEffect::new();
        let mut params = default_params();
        params.ripple_color_mode = RippleColorMode::Static;
        params.ripple_color = RgbColor::new(100, 180, 220);
        params.ripple_speed = 10.0;

        let ctx = EffectContext {
            phase_deg: 0.0,
            time_secs: 0.0,
            speed_deg_per_sec: 0.0,
        };

        let layout = KeyLayout::global();
        let left_idx = map_vk_to_key_index(0x51, false).expect("Q key index");
        let right_idx = 84; // Numpad 9

        // Two keypresses close in time (50 ms apart).
        effect.trigger_key_index(left_idx, 0.0, &params);
        effect.tick(0.05, &ctx, &params);
        effect.trigger_key_index(right_idx, 120.0, &params);
        assert_eq!(effect.active_count(), 2);

        // Advance so both rings have expanded and remain distinct across the board.
        effect.tick(0.15, &ctx, &params);
        assert_eq!(effect.active_count(), 2);

        let r1 = effect.ripples.iter().find(|r| r.active && (r.origin_x - key_spatial(left_idx).x).abs() < 1e-4).unwrap();
        let r2 = effect.ripples.iter().find(|r| r.active && (r.origin_x - key_spatial(right_idx).x).abs() < 1e-4).unwrap();
        let rad1 = r1.age_secs * r1.speed;
        let rad2 = r2.age_secs * r2.speed;
        assert!(rad1 > rad2, "first ripple should have a larger radius than second");

        let mut lit_only_r1 = 0usize;
        let mut lit_only_r2 = 0usize;
        for i in 0..KEY_COUNT {
            let led = key_spatial(i);
            let d1 = layout.distance(led.x, led.y, r1.origin_x, r1.origin_y);
            let d2 = layout.distance(led.x, led.y, r2.origin_x, r2.origin_y);
            let on_r1 = (d1 - rad1).abs() < r1.ring_thickness;
            let on_r2 = (d2 - rad2).abs() < r2.ring_thickness;
            let color = effect.sample(led, &ctx, &params);

            if on_r1 && !on_r2 && (d1 - rad1).abs() < 0.45 {
                assert!(is_lit(color), "key {} ({}) on ring 1 must remain lit", i, KEYS[i].name);
                lit_only_r1 += 1;
            } else if on_r2 && !on_r1 && (d2 - rad2).abs() < 0.45 {
                assert!(is_lit(color), "key {} ({}) on ring 2 must remain lit", i, KEYS[i].name);
                lit_only_r2 += 1;
            } else if !on_r1 && !on_r2 {
                assert_eq!(color, RgbColor::new(0, 0, 0), "key {} ({}) outside both rings must be exact black", i, KEYS[i].name);
            }
        }
        assert!(lit_only_r1 > 0, "expected keys lit exclusively by ring 1");
        assert!(lit_only_r2 > 0, "expected keys lit exclusively by ring 2");
    }

    #[test]
    fn test_vk_mapping_core_keys() {
        let cases = [
            (0x41, false, "A"),
            (0x57, false, "W"),
            (0x53, false, "S"),
            (0x44, false, "D"),
            (0x31, false, "1"),
            (0x30, false, "0"),
            (0x20, false, "Space"),
            (0x0D, false, "Enter"),
            (0x0D, true, "Numpad Enter"),
            (0x1B, false, "Escape"),
            (0x70, false, "F1"),
            (0x7B, false, "F12"),
            (0x26, true, "Arrow Up"),
            (0x28, true, "Arrow Down"),
            (0x25, true, "Arrow Left"),
            (0x27, true, "Arrow Right"),
            (0xA2, false, "Left Ctrl"),
            (0xA3, true, "Right Ctrl"),
            (0x11, false, "Left Ctrl"),
            (0x11, true, "Right Ctrl"),
        ];

        for (vk, extended, expected_name) in cases {
            let idx = map_vk_to_key_index(vk, extended)
                .unwrap_or_else(|| panic!("VK 0x{vk:02X} (ext={extended}) returned None"));
            assert_eq!(
                KEYS[idx].name, expected_name,
                "VK 0x{vk:02X} (ext={extended}) mapped to index {idx} ({}), expected {expected_name}",
                KEYS[idx].name
            );
        }
    }

    #[test]
    fn test_scan_code_mapping_and_fallback() {
        let cases = [
            (0x01, false, "Escape"),
            (0x02, false, "1"),
            (0x0A, false, "9"),
            (0x0B, false, "0"),
            (0x0C, false, "Minus"),
            (0x0D, false, "Equal"),
            (0x0E, false, "Backspace"),
            (0x0F, false, "Tab"),
            (0x10, false, "Q"),
            (0x11, false, "W"),
            (0x12, false, "E"),
            (0x19, false, "P"),
            (0x1A, false, "Left Bracket"),
            (0x1B, false, "Right Bracket"),
            (0x1C, false, "Enter"),
            (0x1C, true, "Numpad Enter"),
            (0x1D, false, "Left Ctrl"),
            (0x1D, true, "Right Ctrl"),
            (0x1E, false, "A"),
            (0x26, false, "L"),
            (0x27, false, "Semicolon"),
            (0x28, false, "Quote"),
            (0x29, false, "Grave"),
            (0x2A, false, "Left Shift"),
            (0x2B, false, "Backslash"),
            (0x2C, false, "Z"),
            (0x32, false, "M"),
            (0x33, false, "Comma"),
            (0x34, false, "Period"),
            (0x35, false, "Slash"),
            (0x35, true, "Numpad Divide"),
            (0x36, false, "Right Shift"),
            (0x37, false, "Numpad Multiply"),
            (0x38, false, "Left Alt"),
            (0x38, true, "Right Alt"),
            (0x39, false, "Space"),
            (0x3A, false, "Caps Lock"),
            (0x3B, false, "F1"),
            (0x44, false, "F10"),
            (0x57, false, "F11"),
            (0x58, false, "F12"),
            (0x45, false, "Num Lock"),
            (0x47, false, "Numpad 7"),
            (0x48, false, "Numpad 8"),
            (0x48, true, "Arrow Up"),
            (0x49, false, "Numpad 9"),
            (0x4A, false, "Numpad Minus"),
            (0x4B, false, "Numpad 4"),
            (0x4B, true, "Arrow Left"),
            (0x4C, false, "Numpad 5"),
            (0x4D, false, "Numpad 6"),
            (0x4D, true, "Arrow Right"),
            (0x4E, false, "Numpad Plus"),
            (0x4F, false, "Numpad 1"),
            (0x50, false, "Numpad 2"),
            (0x50, true, "Arrow Down"),
            (0x51, false, "Numpad 3"),
            (0x52, false, "Numpad 0"),
            (0x53, false, "Numpad Decimal"),
            (0x53, true, "Delete"),
            (0x56, false, "ISO Key Left Of Z"),
            (0x5B, true, "Left Win"),
        ];

        for (sc, extended, expected_name) in cases {
            let idx = map_scan_code_to_key_index(sc, extended)
                .unwrap_or_else(|| panic!("scan_code 0x{sc:02X} (ext={extended}) returned None"));
            assert_eq!(
                KEYS[idx].name, expected_name,
                "scan_code 0x{sc:02X} (ext={extended}) mapped to index {idx} ({}), expected {expected_name}",
                KEYS[idx].name
            );
        }

        assert_eq!(map_scan_code_to_key_index(0x37, true), None);

        // Scan code takes precedence over VK (ISO Italian: physical `;` key sends VK_OEM_3/different VK).
        assert_eq!(
            map_key_event_to_key_index(0xC0, 0x27, false),
            Some(46),
            "scan_code 0x27 must take precedence over vk_code"
        );
        // Falls back to VK when scan_code is 0 or unmapped.
        assert_eq!(map_key_event_to_key_index(0x41, 0, false), Some(0));
        assert_eq!(map_key_event_to_key_index(0x41, 0xFF, false), Some(0));
    }

    #[test]
    fn test_key_repeat_filter_handles_keyup_and_stuck_reset() {
        let mut filter = KeyRepeatFilter::new();
        let t0 = Instant::now();
        let key_idx = 0; // A

        // Initial keydown is accepted only after mark_accepted.
        assert!(filter.should_accept_keydown(key_idx, t0));
        // Simulates failed enqueue (not marked): next keydown is still accepted.
        assert!(filter.should_accept_keydown(key_idx, t0 + Duration::from_millis(5)));

        // Mark accepted: OS auto-repeats are suppressed while held,
        // refreshing the idle timer on each suppressed repeat.
        filter.mark_accepted(key_idx, t0);
        assert!(!filter.should_accept_keydown(key_idx, t0 + Duration::from_millis(300)));
        // Because the previous repeat at +300ms refreshed the timer, +700ms is still suppressed.
        assert!(!filter.should_accept_keydown(key_idx, t0 + Duration::from_millis(700)));

        // Rapid real double-tap after keyup (<90 ms) is accepted immediately.
        filter.on_keyup(key_idx);
        let t_tap = t0 + Duration::from_millis(740);
        assert!(filter.should_accept_keydown(key_idx, t_tap));
        filter.mark_accepted(key_idx, t_tap);

        // Missing keyup self-heals automatically after REPEAT_IDLE_RESET (600 ms).
        assert!(!filter.should_accept_keydown(key_idx, t_tap + Duration::from_millis(300)));
        assert!(filter.should_accept_keydown(key_idx, t_tap + Duration::from_millis(300) + REPEAT_IDLE_RESET));

        // Out-of-range key index is safely rejected.
        assert!(!filter.should_accept_keydown(KEY_COUNT, t0));
    }

    #[test]
    fn test_altgr_synthetic_lctrl_and_rwin_mapping() {
        // Synthetic AltGr Left Ctrl emitted by Windows must be ignored.
        assert!(is_synthetic_altgr_lctrl(0xA2, 0x21D));
        assert!(is_synthetic_altgr_lctrl(0xA2, 0xE01D));
        assert_eq!(map_key_event_to_key_index(0xA2, 0x21D, false), None);

        // Real Left Ctrl is unaffected.
        assert!(!is_synthetic_altgr_lctrl(0xA2, 0x1D));
        assert_eq!(map_key_event_to_key_index(0xA2, 0x1D, false), Some(89));

        // High-byte driver flags are masked after the synthetic AltGr check.
        assert_eq!(map_key_event_to_key_index(0xA0, 0x12A, false), Some(90));

        // RWin maps cleanly to slot 92 (LWin).
        assert_eq!(map_scan_code_to_key_index(0x5C, true), Some(92));
        assert_eq!(map_vk_to_key_index(0x5C, true), Some(92));
    }

    #[test]
    fn test_all_modifiers_fire_and_forget_without_keyup_return_to_black() {
        // Synthetic AltGr Left Ctrl must be ignored.
        assert_eq!(map_key_event_to_key_index(0xA2, 0x21D, false), None);

        // (label, vk_code, scan_code, is_extended, expected_key_index)
        let modifiers = [
            ("LShift", 0xA0, 0x2A, false, 90),
            ("RShift", 0xA1, 0x36, false, 94),
            ("LCtrl", 0xA2, 0x1D, false, 89),
            ("RCtrl", 0xA3, 0x1D, true, 93),
            ("LAlt", 0xA4, 0x38, false, 91),
            ("RAlt/AltGr", 0xA5, 0x38, true, 95),
            ("LWin", 0x5B, 0x5B, true, 92),
            ("RWin", 0x5C, 0x5C, true, 92),
        ];

        let mut effect = ReactiveRippleEffect::new();
        let mut filter = KeyRepeatFilter::new();
        let mut params = default_params();
        params.ripple_color_mode = RippleColorMode::Static;
        params.ripple_color = RgbColor::new(0, 220, 255);
        params.ripple_speed = 16.0;
        params.ripple_fade_ms = DEFAULT_RIPPLE_FADE_MS;

        let ctx = EffectContext {
            phase_deg: 0.0,
            time_secs: 0.0,
            speed_deg_per_sec: 0.0,
        };

        let t0 = Instant::now();
        let mut unique_indices = Vec::new();

        // Press every modifier with NO key_up event sent (simulating swallowed WM_KEYUP / WM_SYSKEYUP).
        for (i, (label, vk, sc, extended, expected_idx)) in modifiers.iter().enumerate() {
            let idx = map_key_event_to_key_index(*vk, *sc, *extended)
                .unwrap_or_else(|| panic!("{label} failed to map"));
            assert_eq!(idx, *expected_idx, "{label} mapped to unexpected index {idx}");

            if !unique_indices.contains(&idx) {
                assert!(
                    filter.should_accept_keydown(idx, t0),
                    "{label} initial keydown should be accepted"
                );
                filter.mark_accepted(idx, t0);
                // Immediate duplicate without key_up is suppressed.
                assert!(
                    !filter.should_accept_keydown(idx, t0 + Duration::from_millis(50)),
                    "{label} repeat without keyup should be suppressed initially"
                );
                unique_indices.push(idx);
            }

            effect.trigger_key_index(idx, i as f32 * 40.0, &params);
            assert!(
                is_lit(effect.sample(key_spatial(idx), &ctx, &params)),
                "{label} (idx {idx}) should be lit immediately on press"
            );
        }

        assert!(effect.has_active_ripples());
        assert_eq!(effect.active_count(), modifiers.len());

        // Advance simulation across keyboard until all fire-and-forget ripples expire.
        for _ in 0..400 {
            effect.tick(0.02, &ctx, &params);
        }

        assert!(
            !effect.has_active_ripples(),
            "all modifier ripples must expire without key_up"
        );
        assert_eq!(effect.active_count(), 0);

        for i in 0..KEY_COUNT {
            assert_eq!(
                effect.sample(key_spatial(i), &ctx, &params),
                RgbColor::new(0, 0, 0),
                "key {i} ({}) must return to exact (0, 0, 0)",
                KEYS[i].name
            );
        }
        for i in 0..LIGHT_BAR_COUNT {
            assert_eq!(
                effect.sample(bar_spatial(i), &ctx, &params),
                RgbColor::new(0, 0, 0),
                "light bar zone {i} must return to exact (0, 0, 0)"
            );
        }

        // Verify KeyRepeatFilter self-heals after REPEAT_IDLE_RESET (600 ms) with NO key_up.
        let t_healed = t0 + Duration::from_millis(50) + REPEAT_IDLE_RESET;
        for idx in unique_indices {
            assert!(
                filter.should_accept_keydown(idx, t_healed),
                "key index {idx} ({}) must self-heal after REPEAT_IDLE_RESET without key_up",
                KEYS[idx].name
            );
        }
    }
}
