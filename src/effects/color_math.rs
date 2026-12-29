//! Pure, allocation-free color pipeline helpers for LED hardware output.

use crate::state::RgbColor;

/// Exact gamma 2.2 lookup table mapping `0..=255` to perceptual LED intensity.
/// `0 -> 0`, and non-zero inputs `1..=255` are monotonic with a floor of `1`
/// so ultra-dim LEDs do not abruptly extinguish.
pub const GAMMA_22_LUT: [u8; 256] = [
      0,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,
      1,   1,   1,   1,   1,   1,   1,   1,   1,   2,   2,   2,   2,   2,   2,   2,
      3,   3,   3,   3,   3,   4,   4,   4,   4,   5,   5,   5,   5,   6,   6,   6,
      6,   7,   7,   7,   8,   8,   8,   9,   9,   9,  10,  10,  11,  11,  11,  12,
     12,  13,  13,  13,  14,  14,  15,  15,  16,  16,  17,  17,  18,  18,  19,  19,
     20,  20,  21,  22,  22,  23,  23,  24,  25,  25,  26,  26,  27,  28,  28,  29,
     30,  30,  31,  32,  33,  33,  34,  35,  35,  36,  37,  38,  39,  39,  40,  41,
     42,  43,  43,  44,  45,  46,  47,  48,  49,  49,  50,  51,  52,  53,  54,  55,
     56,  57,  58,  59,  60,  61,  62,  63,  64,  65,  66,  67,  68,  69,  70,  71,
     73,  74,  75,  76,  77,  78,  79,  81,  82,  83,  84,  85,  87,  88,  89,  90,
     91,  93,  94,  95,  97,  98,  99, 100, 102, 103, 105, 106, 107, 109, 110, 111,
    113, 114, 116, 117, 119, 120, 121, 123, 124, 126, 127, 129, 130, 132, 133, 135,
    137, 138, 140, 141, 143, 145, 146, 148, 149, 151, 153, 154, 156, 158, 159, 161,
    163, 165, 166, 168, 170, 172, 173, 175, 177, 179, 181, 182, 184, 186, 188, 190,
    192, 194, 196, 197, 199, 201, 203, 205, 207, 209, 211, 213, 215, 217, 219, 221,
    223, 225, 227, 229, 231, 234, 236, 238, 240, 242, 244, 246, 248, 251, 253, 255,
];

/// Scales an `RgbColor` by `brightness_pct` (clamped to `0..=100`).
#[inline]
pub fn apply_brightness(color: RgbColor, brightness_pct: u8) -> RgbColor {
    let pct = brightness_pct.min(100) as u32;
    if pct == 100 {
        return color;
    }
    if pct == 0 {
        return RgbColor::new(0, 0, 0);
    }
    RgbColor::new(
        ((color.r as u32 * pct + 50) / 100) as u8,
        ((color.g as u32 * pct + 50) / 100) as u8,
        ((color.b as u32 * pct + 50) / 100) as u8,
    )
}

/// Applies the exact gamma 2.2 LUT to a single 8-bit channel.
#[inline]
pub fn apply_gamma_u8(v: u8) -> u8 {
    GAMMA_22_LUT[v as usize]
}

/// Full hardware output color pipeline: brightness scaling followed by optional gamma 2.2.
#[inline]
pub fn apply_hardware_color_pipeline(
    color: RgbColor,
    brightness_pct: u8,
    gamma_enabled: bool,
) -> RgbColor {
    let scaled = apply_brightness(color, brightness_pct);
    if gamma_enabled {
        RgbColor::new(
            apply_gamma_u8(scaled.r),
            apply_gamma_u8(scaled.g),
            apply_gamma_u8(scaled.b),
        )
    } else {
        scaled
    }
}

/// Reinhard-style channel-preserving luminance compression for values in `0..inf`.
/// Keeps values `<= 255.0` untouched when `max_c <= 255.0`, and smoothly compresses
/// HDR sums without shifting hue toward white when overlapping effects stack.
#[inline]
pub fn soft_clip_rgb(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let r = r.max(0.0);
    let g = g.max(0.0);
    let b = b.max(0.0);
    let max_c = r.max(g).max(b);
    if max_c <= 255.0 || !max_c.is_finite() {
        return (r.min(255.0), g.min(255.0), b.min(255.0));
    }
    let scale = (max_c / (255.0 + max_c)) * (255.0 / max_c);
    // Normalized Reinhard so that at max_c = 255 it stays bounded smoothly below 255.
    let knee = 255.0;
    let compressed = knee * (max_c / (max_c + knee * 0.5));
    let k = if max_c > 0.0 {
        (compressed / max_c).max(scale)
    } else {
        1.0
    };
    (
        (r * k).clamp(0.0, 255.0),
        (g * k).clamp(0.0, 255.0),
        (b * k).clamp(0.0, 255.0),
    )
}

/// Linearly interpolates between two `RgbColor` values using clamped `t` in `[0.0, 1.0]`.
#[inline]
pub fn lerp_rgb(a: RgbColor, b: RgbColor, t: f32) -> (f32, f32, f32) {
    let t = t.clamp(0.0, 1.0);
    let ar = a.r as f32;
    let ag = a.g as f32;
    let ab = a.b as f32;
    (
        ar + (b.r as f32 - ar) * t,
        ag + (b.g as f32 - ag) * t,
        ab + (b.b as f32 - ab) * t,
    )
}

/// Packs an `RgbColor` into a `0x00RRGGBB` integer for fast comparisons and UI snapshots.
#[inline]
pub fn pack_rgb_u32(c: RgbColor) -> u32 {
    ((c.r as u32) << 16) | ((c.g as u32) << 8) | (c.b as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gamma_lut_monotonic_and_bounded() {
        assert_eq!(GAMMA_22_LUT[0], 0);
        assert_eq!(GAMMA_22_LUT[255], 255);
        for i in 1..256 {
            assert!(
                GAMMA_22_LUT[i] >= 1,
                "non-zero gamma input {i} must stay >= 1"
            );
            assert!(
                GAMMA_22_LUT[i] >= GAMMA_22_LUT[i - 1],
                "gamma LUT not monotonic at {i}: {} < {}",
                GAMMA_22_LUT[i],
                GAMMA_22_LUT[i - 1]
            );
        }
        assert_eq!(apply_gamma_u8(128), GAMMA_22_LUT[128]);
    }

    #[test]
    fn test_apply_brightness_and_pipeline() {
        let white = RgbColor::new(255, 200, 100);
        assert_eq!(apply_brightness(white, 0), RgbColor::new(0, 0, 0));
        assert_eq!(apply_brightness(white, 100), white);
        assert_eq!(apply_brightness(white, 250), white);
        assert_eq!(apply_brightness(white, 50), RgbColor::new(128, 100, 50));

        assert_eq!(
            apply_hardware_color_pipeline(white, 50, false),
            RgbColor::new(128, 100, 50)
        );
        assert_eq!(
            apply_hardware_color_pipeline(white, 50, true),
            RgbColor::new(GAMMA_22_LUT[128], GAMMA_22_LUT[100], GAMMA_22_LUT[50])
        );
    }

    #[test]
    fn test_soft_clip_preserves_ratio_and_bounds() {
        assert_eq!(soft_clip_rgb(100.0, 50.0, 0.0), (100.0, 50.0, 0.0));
        let (r, g, b) = soft_clip_rgb(510.0, 255.0, 0.0);
        assert!((0.0..=255.0).contains(&r));
        assert!((0.0..=255.0).contains(&g));
        assert_eq!(b, 0.0);
        let ratio = r / g;
        assert!((ratio - 2.0).abs() < 1e-4, "expected ratio 2.0, got {ratio}");
    }

    #[test]
    fn test_lerp_and_pack_rgb() {
        let a = RgbColor::new(0, 100, 200);
        let b = RgbColor::new(200, 100, 0);
        assert_eq!(lerp_rgb(a, b, 0.5), (100.0, 100.0, 100.0));
        assert_eq!(lerp_rgb(a, b, -2.0), (0.0, 100.0, 200.0));
        assert_eq!(lerp_rgb(a, b, 3.0), (200.0, 100.0, 0.0));
        assert_eq!(pack_rgb_u32(RgbColor::new(0x12, 0x34, 0x56)), 0x0012_3456);
    }
}
