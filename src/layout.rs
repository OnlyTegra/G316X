//! Static layout definition for the Logitech G316 X 98 keyboard.
//!
//! Hardware IDs, key names, SignalRGB canvas coordinates, and light bar zone
//! IDs are transcribed verbatim from `Logitech_G316_X_98.js` (v2.0.0).

use std::sync::OnceLock;

pub const VENDOR_ID: u16 = 0x046D;
pub const PRODUCT_ID: u16 = 0xC36B;
pub const HID_INTERFACE: i32 = 2;
pub const HID_USAGE_PAGE: u16 = 0xFF00;
pub const HID_USAGE_SHORT: u16 = 0x0001;
pub const HID_USAGE_LONG: u16 = 0x0002;
pub const CANVAS_WIDTH: u8 = 21;
#[cfg(test)]
pub const CANVAS_HEIGHT: u8 = 6;
pub const KEY_COUNT: usize = 97;
pub const LIGHT_BAR_COUNT: usize = 30;
pub const TOTAL_LED_SLOTS: usize = KEY_COUNT + LIGHT_BAR_COUNT;
pub const UI_GRID_WIDTH: f32 = 21.25;
pub const UI_GRID_HEIGHT: f32 = 6.25;
/// Physical vertical spacing between the top-edge lightbar and the top of the F-row keys.
pub const LIGHT_BAR_OFFSET_Y: f32 = 0.75;
/// Total physical matrix height including the top-edge lightbar.
pub const PHYSICAL_HEIGHT: f32 = UI_GRID_HEIGHT + LIGHT_BAR_OFFSET_Y;

/// Precomputed spatial metadata for a single addressable LED (key or light bar zone).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LedSpatialInfo {
    pub slot: usize,        // 0..97 keys, 97..127 light bar zones
    pub index: usize,       // 0..97 for keys, 0..30 for light bar zones
    pub is_light_bar: bool,
    pub x: f32,             // physical X in key units [0.0..=21.25]
    pub y: f32,             // physical Y in key units [0.0..=PHYSICAL_HEIGHT]
    pub nx: f32,            // normalized X [0.0..=1.0]
    pub ny: f32,            // normalized Y [0.0..=1.0]
    pub radial_norm: f32,   // aspect-correct physical distance from center / half_diagonal [0.0..=1.0]
}

/// Unified physical keyboard and light bar matrix cached once via [`OnceLock`].
#[derive(Debug, Clone)]
pub struct KeyLayout {
    pub width: f32,
    pub height: f32,
    pub center_x: f32,
    pub center_y: f32,
    pub diagonal: f32,
    pub half_diagonal: f32,
    pub keys: [LedSpatialInfo; KEY_COUNT],
    pub light_bar: [LedSpatialInfo; LIGHT_BAR_COUNT],
}

impl KeyLayout {
    fn build() -> Self {
        let width = UI_GRID_WIDTH;
        let height = PHYSICAL_HEIGHT;
        let center_x = width * 0.5;
        let center_y = height * 0.5;
        let diagonal = width.hypot(height);
        let half_diagonal = diagonal * 0.5;

        let zero = LedSpatialInfo {
            slot: 0,
            index: 0,
            is_light_bar: false,
            x: 0.0,
            y: 0.0,
            nx: 0.0,
            ny: 0.0,
            radial_norm: 0.0,
        };

        let mut keys = [zero; KEY_COUNT];
        for (i, key) in KEYS.iter().enumerate() {
            let (rx, ry, rw, rh) = key.ui_rect;
            let x = rx + rw * 0.5;
            let y = LIGHT_BAR_OFFSET_Y + ry + rh * 0.5;
            let nx = (x / width).clamp(0.0, 1.0);
            let ny = (y / height).clamp(0.0, 1.0);
            let radial_norm = ((x - center_x).hypot(y - center_y) / half_diagonal).clamp(0.0, 1.0);
            keys[i] = LedSpatialInfo {
                slot: i,
                index: i,
                is_light_bar: false,
                x,
                y,
                nx,
                ny,
                radial_norm,
            };
        }

        let mut light_bar = [zero; LIGHT_BAR_COUNT];
        let denom = (LIGHT_BAR_COUNT - 1) as f32;
        for z in 0..LIGHT_BAR_COUNT {
            let nx = (z as f32) / denom;
            let x = nx * width;
            let y = 0.0;
            let radial_norm = ((x - center_x).hypot(y - center_y) / half_diagonal).clamp(0.0, 1.0);
            light_bar[z] = LedSpatialInfo {
                slot: KEY_COUNT + z,
                index: z,
                is_light_bar: true,
                x,
                y,
                nx,
                ny: 0.0,
                radial_norm,
            };
        }

        Self {
            width,
            height,
            center_x,
            center_y,
            diagonal,
            half_diagonal,
            keys,
            light_bar,
        }
    }

    pub fn global() -> &'static KeyLayout {
        static LAYOUT: OnceLock<KeyLayout> = OnceLock::new();
        LAYOUT.get_or_init(Self::build)
    }

    pub fn key(&self, index: usize) -> Option<LedSpatialInfo> {
        self.keys.get(index).copied()
    }

    pub fn light_bar_zone(&self, index: usize) -> Option<LedSpatialInfo> {
        self.light_bar.get(index).copied()
    }

    pub fn by_slot(&self, slot: usize) -> Option<LedSpatialInfo> {
        if slot < KEY_COUNT {
            self.key(slot)
        } else {
            self.light_bar_zone(slot - KEY_COUNT)
        }
    }

    pub fn corners(&self) -> [(f32, f32); 4] {
        [
            (0.0, 0.0),
            (self.width, 0.0),
            (0.0, self.height),
            (self.width, self.height),
        ]
    }

    pub fn max_corner_distance(&self, origin_x: f32, origin_y: f32) -> f32 {
        self.corners()
            .into_iter()
            .map(|(cx, cy)| self.distance(origin_x, origin_y, cx, cy))
            .fold(0.0_f32, f32::max)
    }

    pub fn distance(&self, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
        (ax - bx).hypot(ay - by)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyDef {
    pub index: usize,
    pub id: u8,
    pub name: &'static str,
    pub short_label: &'static str,
    pub canvas_pos: (u8, u8),
    /// Logical GUI rectangle: (x, y, width, height) in UI_GRID units.
    pub ui_rect: (f32, f32, f32, f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightBarZoneDef {
    pub zone_index: usize,
    pub id: u8,
    pub name: &'static str,
    pub canvas_x: u8,
}

/// All 97 per-key LEDs in the exact order of `vLedIds`/`vLedNames`/`vLedPositions`
/// in `Logitech_G316_X_98.js`.
///
/// Order and grouping (specifically indices 87, 88, 89 -> IDs `0x61`, `0x65`, `0x68`)
/// must be preserved for correct HID++ framing.
/// Both `B` and `N` intentionally retain canvas position `(7, 4)` verbatim from JS.
pub const KEYS: [KeyDef; KEY_COUNT] = [
    // A-Z (indices 0..=25, IDs 0x01..=0x1A)
    KeyDef { index: 0,  id: 0x01, name: "A", short_label: "A", canvas_pos: (2, 3),  ui_rect: (1.75, 3.25, 1.0, 1.0) },
    KeyDef { index: 1,  id: 0x02, name: "B", short_label: "B", canvas_pos: (7, 4),  ui_rect: (6.25, 4.25, 1.0, 1.0) },
    KeyDef { index: 2,  id: 0x03, name: "C", short_label: "C", canvas_pos: (5, 4),  ui_rect: (4.25, 4.25, 1.0, 1.0) },
    KeyDef { index: 3,  id: 0x04, name: "D", short_label: "D", canvas_pos: (4, 3),  ui_rect: (3.75, 3.25, 1.0, 1.0) },
    KeyDef { index: 4,  id: 0x05, name: "E", short_label: "E", canvas_pos: (4, 2),  ui_rect: (3.5, 2.25, 1.0, 1.0) },
    KeyDef { index: 5,  id: 0x06, name: "F", short_label: "F", canvas_pos: (5, 3),  ui_rect: (4.75, 3.25, 1.0, 1.0) },
    KeyDef { index: 6,  id: 0x07, name: "G", short_label: "G", canvas_pos: (6, 3),  ui_rect: (5.75, 3.25, 1.0, 1.0) },
    KeyDef { index: 7,  id: 0x08, name: "H", short_label: "H", canvas_pos: (7, 3),  ui_rect: (6.75, 3.25, 1.0, 1.0) },
    KeyDef { index: 8,  id: 0x09, name: "I", short_label: "I", canvas_pos: (9, 2),  ui_rect: (8.5, 2.25, 1.0, 1.0) },
    KeyDef { index: 9,  id: 0x0A, name: "J", short_label: "J", canvas_pos: (8, 3),  ui_rect: (7.75, 3.25, 1.0, 1.0) },
    KeyDef { index: 10, id: 0x0B, name: "K", short_label: "K", canvas_pos: (9, 3),  ui_rect: (8.75, 3.25, 1.0, 1.0) },
    KeyDef { index: 11, id: 0x0C, name: "L", short_label: "L", canvas_pos: (10, 3), ui_rect: (9.75, 3.25, 1.0, 1.0) },
    KeyDef { index: 12, id: 0x0D, name: "M", short_label: "M", canvas_pos: (8, 4),  ui_rect: (8.25, 4.25, 1.0, 1.0) },
    KeyDef { index: 13, id: 0x0E, name: "N", short_label: "N", canvas_pos: (7, 4),  ui_rect: (7.25, 4.25, 1.0, 1.0) },
    KeyDef { index: 14, id: 0x0F, name: "O", short_label: "O", canvas_pos: (10, 2), ui_rect: (9.5, 2.25, 1.0, 1.0) },
    KeyDef { index: 15, id: 0x10, name: "P", short_label: "P", canvas_pos: (11, 2), ui_rect: (10.5, 2.25, 1.0, 1.0) },
    KeyDef { index: 16, id: 0x11, name: "Q", short_label: "Q", canvas_pos: (2, 2),  ui_rect: (1.5, 2.25, 1.0, 1.0) },
    KeyDef { index: 17, id: 0x12, name: "R", short_label: "R", canvas_pos: (5, 2),  ui_rect: (4.5, 2.25, 1.0, 1.0) },
    KeyDef { index: 18, id: 0x13, name: "S", short_label: "S", canvas_pos: (3, 3),  ui_rect: (2.75, 3.25, 1.0, 1.0) },
    KeyDef { index: 19, id: 0x14, name: "T", short_label: "T", canvas_pos: (6, 2),  ui_rect: (5.5, 2.25, 1.0, 1.0) },
    KeyDef { index: 20, id: 0x15, name: "U", short_label: "U", canvas_pos: (8, 2),  ui_rect: (7.5, 2.25, 1.0, 1.0) },
    KeyDef { index: 21, id: 0x16, name: "V", short_label: "V", canvas_pos: (6, 4),  ui_rect: (5.25, 4.25, 1.0, 1.0) },
    KeyDef { index: 22, id: 0x17, name: "W", short_label: "W", canvas_pos: (3, 2),  ui_rect: (2.5, 2.25, 1.0, 1.0) },
    KeyDef { index: 23, id: 0x18, name: "X", short_label: "X", canvas_pos: (4, 4),  ui_rect: (3.25, 4.25, 1.0, 1.0) },
    KeyDef { index: 24, id: 0x19, name: "Y", short_label: "Y", canvas_pos: (7, 2),  ui_rect: (6.5, 2.25, 1.0, 1.0) },
    KeyDef { index: 25, id: 0x1A, name: "Z", short_label: "Z", canvas_pos: (3, 4),  ui_rect: (2.25, 4.25, 1.0, 1.0) },

    // Number row 1-0 (indices 26..=35, IDs 0x1B..=0x24)
    KeyDef { index: 26, id: 0x1B, name: "1", short_label: "1", canvas_pos: (2, 1),  ui_rect: (1.0, 1.25, 1.0, 1.0) },
    KeyDef { index: 27, id: 0x1C, name: "2", short_label: "2", canvas_pos: (3, 1),  ui_rect: (2.0, 1.25, 1.0, 1.0) },
    KeyDef { index: 28, id: 0x1D, name: "3", short_label: "3", canvas_pos: (4, 1),  ui_rect: (3.0, 1.25, 1.0, 1.0) },
    KeyDef { index: 29, id: 0x1E, name: "4", short_label: "4", canvas_pos: (5, 1),  ui_rect: (4.0, 1.25, 1.0, 1.0) },
    KeyDef { index: 30, id: 0x1F, name: "5", short_label: "5", canvas_pos: (6, 1),  ui_rect: (5.0, 1.25, 1.0, 1.0) },
    KeyDef { index: 31, id: 0x20, name: "6", short_label: "6", canvas_pos: (7, 1),  ui_rect: (6.0, 1.25, 1.0, 1.0) },
    KeyDef { index: 32, id: 0x21, name: "7", short_label: "7", canvas_pos: (8, 1),  ui_rect: (7.0, 1.25, 1.0, 1.0) },
    KeyDef { index: 33, id: 0x22, name: "8", short_label: "8", canvas_pos: (9, 1),  ui_rect: (8.0, 1.25, 1.0, 1.0) },
    KeyDef { index: 34, id: 0x23, name: "9", short_label: "9", canvas_pos: (10, 1), ui_rect: (9.0, 1.25, 1.0, 1.0) },
    KeyDef { index: 35, id: 0x24, name: "0", short_label: "0", canvas_pos: (11, 1), ui_rect: (10.0, 1.25, 1.0, 1.0) },

    // Main block (indices 36..=52, IDs 0x25..=0x2E and 0x30..=0x36; 0x2F unused)
    KeyDef { index: 36, id: 0x25, name: "Enter",         short_label: "Enter", canvas_pos: (14, 3), ui_rect: (13.75, 2.25, 1.25, 2.0) },
    KeyDef { index: 37, id: 0x26, name: "Escape",        short_label: "Esc",   canvas_pos: (0, 0),  ui_rect: (0.0, 0.0, 1.0, 1.0) },
    KeyDef { index: 38, id: 0x27, name: "Backspace",     short_label: "Bksp",  canvas_pos: (14, 1), ui_rect: (13.0, 1.25, 2.0, 1.0) },
    KeyDef { index: 39, id: 0x28, name: "Tab",           short_label: "Tab",   canvas_pos: (1, 2),  ui_rect: (0.0, 2.25, 1.5, 1.0) },
    KeyDef { index: 40, id: 0x29, name: "Space",         short_label: "Space", canvas_pos: (7, 5),  ui_rect: (3.75, 5.25, 6.5, 1.0) },
    KeyDef { index: 41, id: 0x2A, name: "Minus",         short_label: "-",     canvas_pos: (12, 1), ui_rect: (11.0, 1.25, 1.0, 1.0) },
    KeyDef { index: 42, id: 0x2B, name: "Equal",         short_label: "=",     canvas_pos: (13, 1), ui_rect: (12.0, 1.25, 1.0, 1.0) },
    KeyDef { index: 43, id: 0x2C, name: "Left Bracket",  short_label: "[",     canvas_pos: (12, 2), ui_rect: (11.5, 2.25, 1.0, 1.0) },
    KeyDef { index: 44, id: 0x2D, name: "Right Bracket", short_label: "]",     canvas_pos: (13, 2), ui_rect: (12.5, 2.25, 1.0, 1.0) },
    KeyDef { index: 45, id: 0x2E, name: "Backslash",     short_label: "\\",    canvas_pos: (13, 3), ui_rect: (12.75, 3.25, 1.0, 1.0) },
    // 0x2F intentionally not used.
    KeyDef { index: 46, id: 0x30, name: "Semicolon",     short_label: ";",     canvas_pos: (11, 3), ui_rect: (10.75, 3.25, 1.0, 1.0) },
    KeyDef { index: 47, id: 0x31, name: "Quote",         short_label: "'",     canvas_pos: (12, 3), ui_rect: (11.75, 3.25, 1.0, 1.0) },
    KeyDef { index: 48, id: 0x32, name: "Grave",         short_label: "`",     canvas_pos: (1, 1),  ui_rect: (0.0, 1.25, 1.0, 1.0) },
    KeyDef { index: 49, id: 0x33, name: "Comma",         short_label: ",",     canvas_pos: (10, 4), ui_rect: (9.25, 4.25, 1.0, 1.0) },
    KeyDef { index: 50, id: 0x34, name: "Period",        short_label: ".",     canvas_pos: (11, 4), ui_rect: (10.25, 4.25, 1.0, 1.0) },
    KeyDef { index: 51, id: 0x35, name: "Slash",         short_label: "/",     canvas_pos: (12, 4), ui_rect: (11.25, 4.25, 1.0, 1.0) },
    KeyDef { index: 52, id: 0x36, name: "Caps Lock",     short_label: "Caps",  canvas_pos: (1, 3),  ui_rect: (0.0, 3.25, 1.75, 1.0) },

    // F1-F12 (indices 53..=64, IDs 0x37..=0x42)
    KeyDef { index: 53, id: 0x37, name: "F1",  short_label: "F1",  canvas_pos: (2, 0),  ui_rect: (1.5, 0.0, 1.0, 1.0) },
    KeyDef { index: 54, id: 0x38, name: "F2",  short_label: "F2",  canvas_pos: (3, 0),  ui_rect: (2.5, 0.0, 1.0, 1.0) },
    KeyDef { index: 55, id: 0x39, name: "F3",  short_label: "F3",  canvas_pos: (4, 0),  ui_rect: (3.5, 0.0, 1.0, 1.0) },
    KeyDef { index: 56, id: 0x3A, name: "F4",  short_label: "F4",  canvas_pos: (5, 0),  ui_rect: (4.5, 0.0, 1.0, 1.0) },
    KeyDef { index: 57, id: 0x3B, name: "F5",  short_label: "F5",  canvas_pos: (6, 0),  ui_rect: (5.75, 0.0, 1.0, 1.0) },
    KeyDef { index: 58, id: 0x3C, name: "F6",  short_label: "F6",  canvas_pos: (7, 0),  ui_rect: (6.75, 0.0, 1.0, 1.0) },
    KeyDef { index: 59, id: 0x3D, name: "F7",  short_label: "F7",  canvas_pos: (8, 0),  ui_rect: (7.75, 0.0, 1.0, 1.0) },
    KeyDef { index: 60, id: 0x3E, name: "F8",  short_label: "F8",  canvas_pos: (9, 0),  ui_rect: (8.75, 0.0, 1.0, 1.0) },
    KeyDef { index: 61, id: 0x3F, name: "F9",  short_label: "F9",  canvas_pos: (10, 0), ui_rect: (10.0, 0.0, 1.0, 1.0) },
    KeyDef { index: 62, id: 0x40, name: "F10", short_label: "F10", canvas_pos: (11, 0), ui_rect: (11.0, 0.0, 1.0, 1.0) },
    KeyDef { index: 63, id: 0x41, name: "F11", short_label: "F11", canvas_pos: (12, 0), ui_rect: (12.0, 0.0, 1.0, 1.0) },
    KeyDef { index: 64, id: 0x42, name: "F12", short_label: "F12", canvas_pos: (13, 0), ui_rect: (13.0, 0.0, 1.0, 1.0) },

    // Navigation (indices 65..=69)
    KeyDef { index: 65, id: 0x49, name: "Delete",      short_label: "Del",   canvas_pos: (15, 0), ui_rect: (14.5, 0.0, 1.0, 1.0) },
    KeyDef { index: 66, id: 0x4C, name: "Arrow Right", short_label: "Right", canvas_pos: (16, 5), ui_rect: (15.75, 5.25, 1.0, 1.0) },
    KeyDef { index: 67, id: 0x4D, name: "Arrow Left",  short_label: "Left",  canvas_pos: (14, 5), ui_rect: (13.75, 5.25, 1.0, 1.0) },
    KeyDef { index: 68, id: 0x4E, name: "Arrow Down",  short_label: "Down",  canvas_pos: (15, 5), ui_rect: (14.75, 5.25, 1.0, 1.0) },
    KeyDef { index: 69, id: 0x4F, name: "Arrow Up",    short_label: "Up",    canvas_pos: (15, 4), ui_rect: (14.75, 4.25, 1.0, 1.0) },

    // Numpad (indices 70..=86, IDs 0x50..=0x60)
    KeyDef { index: 70, id: 0x50, name: "Num Lock",        short_label: "Num", canvas_pos: (17, 1), ui_rect: (17.25, 1.25, 1.0, 1.0) },
    KeyDef { index: 71, id: 0x51, name: "Numpad Divide",   short_label: "/",   canvas_pos: (18, 1), ui_rect: (18.25, 1.25, 1.0, 1.0) },
    KeyDef { index: 72, id: 0x52, name: "Numpad Multiply", short_label: "*",   canvas_pos: (19, 1), ui_rect: (19.25, 1.25, 1.0, 1.0) },
    KeyDef { index: 73, id: 0x53, name: "Numpad Minus",    short_label: "-",   canvas_pos: (20, 1), ui_rect: (20.25, 1.25, 1.0, 1.0) },
    KeyDef { index: 74, id: 0x54, name: "Numpad Plus",     short_label: "+",   canvas_pos: (20, 2), ui_rect: (20.25, 2.25, 1.0, 2.0) },
    KeyDef { index: 75, id: 0x55, name: "Numpad Enter",    short_label: "Ent", canvas_pos: (20, 4), ui_rect: (20.25, 4.25, 1.0, 2.0) },
    KeyDef { index: 76, id: 0x56, name: "Numpad 1",        short_label: "1",   canvas_pos: (17, 4), ui_rect: (17.25, 4.25, 1.0, 1.0) },
    KeyDef { index: 77, id: 0x57, name: "Numpad 2",        short_label: "2",   canvas_pos: (18, 4), ui_rect: (18.25, 4.25, 1.0, 1.0) },
    KeyDef { index: 78, id: 0x58, name: "Numpad 3",        short_label: "3",   canvas_pos: (19, 4), ui_rect: (19.25, 4.25, 1.0, 1.0) },
    KeyDef { index: 79, id: 0x59, name: "Numpad 4",        short_label: "4",   canvas_pos: (17, 3), ui_rect: (17.25, 3.25, 1.0, 1.0) },
    KeyDef { index: 80, id: 0x5A, name: "Numpad 5",        short_label: "5",   canvas_pos: (18, 3), ui_rect: (18.25, 3.25, 1.0, 1.0) },
    KeyDef { index: 81, id: 0x5B, name: "Numpad 6",        short_label: "6",   canvas_pos: (19, 3), ui_rect: (19.25, 3.25, 1.0, 1.0) },
    KeyDef { index: 82, id: 0x5C, name: "Numpad 7",        short_label: "7",   canvas_pos: (17, 2), ui_rect: (17.25, 2.25, 1.0, 1.0) },
    KeyDef { index: 83, id: 0x5D, name: "Numpad 8",        short_label: "8",   canvas_pos: (18, 2), ui_rect: (18.25, 2.25, 1.0, 1.0) },
    KeyDef { index: 84, id: 0x5E, name: "Numpad 9",        short_label: "9",   canvas_pos: (19, 2), ui_rect: (19.25, 2.25, 1.0, 1.0) },
    KeyDef { index: 85, id: 0x5F, name: "Numpad 0",        short_label: "0",   canvas_pos: (17, 5), ui_rect: (17.25, 5.25, 2.0, 1.0) },
    KeyDef { index: 86, id: 0x60, name: "Numpad Decimal",  short_label: ".",   canvas_pos: (19, 5), ui_rect: (19.25, 5.25, 1.0, 1.0) },

    // ISO / Turkish special keys (indices 87..=88)
    KeyDef { index: 87, id: 0x61, name: "ISO Key Left Of Z",             short_label: "ISO", canvas_pos: (1, 4),  ui_rect: (1.25, 4.25, 1.0, 1.0) },
    KeyDef { index: 88, id: 0x65, name: "Turkish Key Above Right Shift", short_label: "TR",  canvas_pos: (13, 4), ui_rect: (12.25, 4.25, 1.0, 1.0) },

    // Modifiers (indices 89..=96, IDs 0x68..=0x6F)
    KeyDef { index: 89, id: 0x68, name: "Left Ctrl",   short_label: "LCtrl",  canvas_pos: (0, 5),  ui_rect: (0.0, 5.25, 1.25, 1.0) },
    KeyDef { index: 90, id: 0x69, name: "Left Shift",  short_label: "LShift", canvas_pos: (0, 4),  ui_rect: (0.0, 4.25, 1.25, 1.0) },
    KeyDef { index: 91, id: 0x6A, name: "Left Alt",    short_label: "LAlt",   canvas_pos: (2, 5),  ui_rect: (2.5, 5.25, 1.25, 1.0) },
    KeyDef { index: 92, id: 0x6B, name: "Left Win",    short_label: "LWin",   canvas_pos: (1, 5),  ui_rect: (1.25, 5.25, 1.25, 1.0) },
    KeyDef { index: 93, id: 0x6C, name: "Right Ctrl",  short_label: "RCtrl",  canvas_pos: (13, 5), ui_rect: (12.25, 5.25, 1.0, 1.0) },
    KeyDef { index: 94, id: 0x6D, name: "Right Shift", short_label: "RShift", canvas_pos: (14, 4), ui_rect: (13.25, 4.25, 1.25, 1.0) },
    KeyDef { index: 95, id: 0x6E, name: "Right Alt",   short_label: "RAlt",   canvas_pos: (11, 5), ui_rect: (10.25, 5.25, 1.0, 1.0) },
    KeyDef { index: 96, id: 0x6F, name: "Fn",          short_label: "Fn",     canvas_pos: (12, 5), ui_rect: (11.25, 5.25, 1.0, 1.0) },
];

/// All 30 RGB light bar zones ordered left (`0xA0`) to right (`0xDD`).
///
/// `canvas_x` equals `Math.round((zone_index * 20) / 29)` from `Logitech_G316_X_98.js`.
pub const LIGHT_BAR_ZONES: [LightBarZoneDef; LIGHT_BAR_COUNT] = [
    // Zones 1-20 (IDs 0xA0..=0xB3)
    LightBarZoneDef { zone_index: 0,  id: 0xA0, name: "Bar 1",  canvas_x: 0 },
    LightBarZoneDef { zone_index: 1,  id: 0xA1, name: "Bar 2",  canvas_x: 1 },
    LightBarZoneDef { zone_index: 2,  id: 0xA2, name: "Bar 3",  canvas_x: 1 },
    LightBarZoneDef { zone_index: 3,  id: 0xA3, name: "Bar 4",  canvas_x: 2 },
    LightBarZoneDef { zone_index: 4,  id: 0xA4, name: "Bar 5",  canvas_x: 3 },
    LightBarZoneDef { zone_index: 5,  id: 0xA5, name: "Bar 6",  canvas_x: 3 },
    LightBarZoneDef { zone_index: 6,  id: 0xA6, name: "Bar 7",  canvas_x: 4 },
    LightBarZoneDef { zone_index: 7,  id: 0xA7, name: "Bar 8",  canvas_x: 5 },
    LightBarZoneDef { zone_index: 8,  id: 0xA8, name: "Bar 9",  canvas_x: 6 },
    LightBarZoneDef { zone_index: 9,  id: 0xA9, name: "Bar 10", canvas_x: 6 },
    LightBarZoneDef { zone_index: 10, id: 0xAA, name: "Bar 11", canvas_x: 7 },
    LightBarZoneDef { zone_index: 11, id: 0xAB, name: "Bar 12", canvas_x: 8 },
    LightBarZoneDef { zone_index: 12, id: 0xAC, name: "Bar 13", canvas_x: 8 },
    LightBarZoneDef { zone_index: 13, id: 0xAD, name: "Bar 14", canvas_x: 9 },
    LightBarZoneDef { zone_index: 14, id: 0xAE, name: "Bar 15", canvas_x: 10 },
    LightBarZoneDef { zone_index: 15, id: 0xAF, name: "Bar 16", canvas_x: 10 },
    LightBarZoneDef { zone_index: 16, id: 0xB0, name: "Bar 17", canvas_x: 11 },
    LightBarZoneDef { zone_index: 17, id: 0xB1, name: "Bar 18", canvas_x: 12 },
    LightBarZoneDef { zone_index: 18, id: 0xB2, name: "Bar 19", canvas_x: 12 },
    LightBarZoneDef { zone_index: 19, id: 0xB3, name: "Bar 20", canvas_x: 13 },

    // Zones 21-30 (IDs 0xD4..=0xDD)
    LightBarZoneDef { zone_index: 20, id: 0xD4, name: "Bar 21", canvas_x: 14 },
    LightBarZoneDef { zone_index: 21, id: 0xD5, name: "Bar 22", canvas_x: 14 },
    LightBarZoneDef { zone_index: 22, id: 0xD6, name: "Bar 23", canvas_x: 15 },
    LightBarZoneDef { zone_index: 23, id: 0xD7, name: "Bar 24", canvas_x: 16 },
    LightBarZoneDef { zone_index: 24, id: 0xD8, name: "Bar 25", canvas_x: 17 },
    LightBarZoneDef { zone_index: 25, id: 0xD9, name: "Bar 26", canvas_x: 17 },
    LightBarZoneDef { zone_index: 26, id: 0xDA, name: "Bar 27", canvas_x: 18 },
    LightBarZoneDef { zone_index: 27, id: 0xDB, name: "Bar 28", canvas_x: 19 },
    LightBarZoneDef { zone_index: 28, id: 0xDC, name: "Bar 29", canvas_x: 19 },
    LightBarZoneDef { zone_index: 29, id: 0xDD, name: "Bar 30", canvas_x: 20 },
];

/// Returns the array index in [`KEYS`] matching the given Logitech LED ID, if present.
pub fn find_key_index_by_id(id: u8) -> Option<usize> {
    KEYS.iter().position(|k| k.id == id)
}

/// Returns the array index in [`LIGHT_BAR_ZONES`] matching the given zone LED ID, if present.
pub fn find_light_bar_index_by_id(id: u8) -> Option<usize> {
    LIGHT_BAR_ZONES.iter().position(|z| z.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_match_constants() {
        assert_eq!(KEYS.len(), 97);
        assert_eq!(KEYS.len(), KEY_COUNT);
        assert_eq!(LIGHT_BAR_ZONES.len(), 30);
        assert_eq!(LIGHT_BAR_ZONES.len(), LIGHT_BAR_COUNT);
    }

    #[test]
    fn unused_id_0x2f_is_absent() {
        assert!(find_key_index_by_id(0x2F).is_none());
        assert!(find_light_bar_index_by_id(0x2F).is_none());
    }

    #[test]
    fn special_group_indices_preserved() {
        assert_eq!(KEYS[87].id, 0x61);
        assert_eq!(KEYS[88].id, 0x65);
        assert_eq!(KEYS[89].id, 0x68);
        assert_eq!(find_key_index_by_id(0x61), Some(87));
        assert_eq!(find_key_index_by_id(0x65), Some(88));
        assert_eq!(find_key_index_by_id(0x68), Some(89));
    }

    #[test]
    fn b_and_n_share_canvas_pos_verbatim() {
        assert_eq!(KEYS[1].name, "B");
        assert_eq!(KEYS[1].canvas_pos, (7, 4));
        assert_eq!(KEYS[13].name, "N");
        assert_eq!(KEYS[13].canvas_pos, (7, 4));
    }

    #[test]
    fn indices_match_positions() {
        for (i, key) in KEYS.iter().enumerate() {
            assert_eq!(key.index, i);
            assert_eq!(find_key_index_by_id(key.id), Some(i));
        }
        for (i, zone) in LIGHT_BAR_ZONES.iter().enumerate() {
            assert_eq!(zone.zone_index, i);
            assert_eq!(find_light_bar_index_by_id(zone.id), Some(i));
        }
    }

    #[test]
    fn ids_are_unique_and_disjoint() {
        for (i, key_a) in KEYS.iter().enumerate() {
            for key_b in KEYS.iter().skip(i + 1) {
                assert_ne!(
                    key_a.id, key_b.id,
                    "duplicate key ID 0x{:02X} for {} and {}",
                    key_a.id, key_a.name, key_b.name
                );
            }
            for zone in LIGHT_BAR_ZONES.iter() {
                assert_ne!(
                    key_a.id, zone.id,
                    "key {} collides with light bar {} on ID 0x{:02X}",
                    key_a.name, zone.name, key_a.id
                );
            }
        }
        for (i, zone_a) in LIGHT_BAR_ZONES.iter().enumerate() {
            for zone_b in LIGHT_BAR_ZONES.iter().skip(i + 1) {
                assert_ne!(
                    zone_a.id, zone_b.id,
                    "duplicate light bar ID 0x{:02X} for {} and {}",
                    zone_a.id, zone_a.name, zone_b.name
                );
            }
        }
    }

    #[test]
    fn ui_rects_fit_grid_and_do_not_overlap() {
        let eps: f32 = 1e-4;
        for (i, key_a) in KEYS.iter().enumerate() {
            let (ax, ay, aw, ah) = key_a.ui_rect;
            assert!(aw > 0.0 && ah > 0.0, "non-positive size on {}", key_a.name);
            assert!(ax >= -eps, "{} starts left of 0: {}", key_a.name, ax);
            assert!(ay >= -eps, "{} starts above 0: {}", key_a.name, ay);
            assert!(
                ax + aw <= UI_GRID_WIDTH + eps,
                "{} exceeds grid width: {}",
                key_a.name,
                ax + aw
            );
            assert!(
                ay + ah <= UI_GRID_HEIGHT + eps,
                "{} exceeds grid height: {}",
                key_a.name,
                ay + ah
            );

            for key_b in KEYS.iter().skip(i + 1) {
                let (bx, by, bw, bh) = key_b.ui_rect;
                let overlap_x = (ax + aw).min(bx + bw) - ax.max(bx);
                let overlap_y = (ay + ah).min(by + bh) - ay.max(by);
                let overlaps = overlap_x > eps && overlap_y > eps;
                assert!(
                    !overlaps,
                    "ui_rect overlap between {} {:?} and {} {:?} (dx={}, dy={})",
                    key_a.name, key_a.ui_rect, key_b.name, key_b.ui_rect, overlap_x, overlap_y
                );
            }
        }
    }

    #[test]
    fn light_bar_canvas_x_matches_formula() {
        for (zone, def) in LIGHT_BAR_ZONES.iter().enumerate() {
            let expected = ((zone * 20) as f32 / 29.0).round() as u8;
            assert_eq!(
                def.canvas_x, expected,
                "zone {} ({}) canvas_x mismatch: got {}, expected {}",
                zone, def.name, def.canvas_x, expected
            );
        }
    }

    #[test]
    fn key_layout_dimensions_and_corner_distances() {
        let layout = KeyLayout::global();
        let eps = 1e-4;
        assert!((layout.width - 21.25).abs() < eps);
        assert!((layout.height - 7.0).abs() < eps);
        assert!((layout.center_x - 10.625).abs() < eps);
        assert!((layout.center_y - 3.5).abs() < eps);
        let expected_diag = 21.25_f32.hypot(7.0);
        assert!((layout.diagonal - expected_diag).abs() < eps);
        assert!((layout.half_diagonal - expected_diag * 0.5).abs() < eps);
        assert_eq!(TOTAL_LED_SLOTS, 127);

        let from_center = layout.max_corner_distance(layout.center_x, layout.center_y);
        assert!((from_center - layout.half_diagonal).abs() < eps);

        let from_tl = layout.max_corner_distance(0.0, 0.0);
        assert!((from_tl - layout.diagonal).abs() < eps);

        let from_br = layout.max_corner_distance(layout.width, layout.height);
        assert!((from_br - layout.diagonal).abs() < eps);
    }

    #[test]
    fn key_layout_bounds_and_slot_uniqueness() {
        let layout = KeyLayout::global();
        let mut seen = [false; TOTAL_LED_SLOTS];

        for slot in 0..TOTAL_LED_SLOTS {
            let info = layout
                .by_slot(slot)
                .expect("every slot in 0..TOTAL_LED_SLOTS must resolve");
            assert_eq!(info.slot, slot);
            assert!(!seen[slot], "duplicate slot {slot}");
            seen[slot] = true;

            assert!(info.x.is_finite() && info.y.is_finite());
            assert!(info.nx.is_finite() && info.ny.is_finite() && info.radial_norm.is_finite());
            assert!((0.0..=layout.width).contains(&info.x));
            assert!((0.0..=layout.height).contains(&info.y));
            assert!((0.0..=1.0).contains(&info.nx));
            assert!((0.0..=1.0).contains(&info.ny));
            assert!((0.0..=1.0).contains(&info.radial_norm));

            if slot < KEY_COUNT {
                assert!(!info.is_light_bar);
                assert_eq!(info.index, slot);
                assert_eq!(layout.key(info.index), Some(info));
                assert!(info.y >= LIGHT_BAR_OFFSET_Y);
            } else {
                assert!(info.is_light_bar);
                assert_eq!(info.index, slot - KEY_COUNT);
                assert_eq!(layout.light_bar_zone(info.index), Some(info));
                assert!(info.y.abs() < 1e-6);
                assert!(info.ny.abs() < 1e-6);
            }
        }
        assert!(layout.by_slot(TOTAL_LED_SLOTS).is_none());
        assert!(layout.key(KEY_COUNT).is_none());
        assert!(layout.light_bar_zone(LIGHT_BAR_COUNT).is_none());
    }

    #[test]
    fn key_layout_row_and_light_bar_ordering() {
        let layout = KeyLayout::global();
        let f1 = layout.key(find_key_index_by_id(0x37).unwrap()).unwrap();
        let num1 = layout.key(find_key_index_by_id(0x1B).unwrap()).unwrap();
        let q = layout.key(find_key_index_by_id(0x11).unwrap()).unwrap();
        let a = layout.key(find_key_index_by_id(0x01).unwrap()).unwrap();
        let z = layout.key(find_key_index_by_id(0x1A).unwrap()).unwrap();
        let space = layout.key(find_key_index_by_id(0x29).unwrap()).unwrap();

        assert!(layout.light_bar[0].y < f1.y);
        assert!(f1.y < num1.y);
        assert!(num1.y < q.y);
        assert!(q.y < a.y);
        assert!(a.y < z.y);
        assert!(z.y < space.y);

        assert!((layout.light_bar[0].nx - 0.0).abs() < 1e-6);
        assert!((layout.light_bar[LIGHT_BAR_COUNT - 1].nx - 1.0).abs() < 1e-6);
        for w in layout.light_bar.windows(2) {
            assert!(w[0].x < w[1].x, "light bar X must be strictly increasing");
        }
    }
}
