//! Procedural TMEM textures (32x32 RGBA16) and crisp 8x8 bitmap font (128x32 IA8).
//! Generated once into RDRAM at startup and flushed from VR4300 D-cache.

use crate::hw;

// Physical addresses in TEX_ARENA_PHYS (each 32x32 RGBA16 = 2048 bytes, 128x32 IA8 = 4096 bytes)
pub const TEX_NEON_GRID_PHYS: u32 = hw::TEX_ARENA_PHYS + 0x0000;
pub const TEX_TEMPLE_STONE_PHYS: u32 = hw::TEX_ARENA_PHYS + 0x0800;
pub const TEX_WATER_CAUSTIC_PHYS: u32 = hw::TEX_ARENA_PHYS + 0x1000;
pub const TEX_TECH_STRIPE_PHYS: u32 = hw::TEX_ARENA_PHYS + 0x1800;
pub const TEX_CITY_WINDOW_PHYS: u32 = hw::TEX_ARENA_PHYS + 0x2000;
pub const TEX_FONT_IA8_PHYS: u32 = hw::TEX_ARENA_PHYS + 0x2800; // 4096 bytes (128x32)
const TEX_ARENA_USED: u32 = 0x3800;

#[inline(always)]
fn rgba5551(r: u8, g: u8, b: u8, a: bool) -> u16 {
    (((r as u16 >> 3) & 0x1F) << 11)
        | (((g as u16 >> 3) & 0x1F) << 6)
        | (((b as u16 >> 3) & 0x1F) << 1)
        | (if a { 1 } else { 0 })
}

#[inline(always)]
fn tex_slice_u16(phys: u32, len: usize) -> &'static mut [u16] {
    unsafe { core::slice::from_raw_parts_mut(hw::phys_to_kseg0(phys) as *mut u16, len) }
}

#[inline(always)]
fn tex_slice_u8(phys: u32, len: usize) -> &'static mut [u8] {
    unsafe { core::slice::from_raw_parts_mut(hw::phys_to_kseg0(phys) as *mut u8, len) }
}

/// Generate all procedural textures and font atlas into RDRAM and flush D-cache.
pub fn init_textures() {
    gen_neon_grid(tex_slice_u16(TEX_NEON_GRID_PHYS, 32 * 32));
    gen_temple_stone(tex_slice_u16(TEX_TEMPLE_STONE_PHYS, 32 * 32));
    gen_water_caustic(tex_slice_u16(TEX_WATER_CAUSTIC_PHYS, 32 * 32));
    gen_tech_stripe(tex_slice_u16(TEX_TECH_STRIPE_PHYS, 32 * 32));
    gen_city_window(tex_slice_u16(TEX_CITY_WINDOW_PHYS, 32 * 32));
    gen_font_atlas(tex_slice_u8(TEX_FONT_IA8_PHYS, 128 * 32));

    hw::dcache_writeback(hw::phys_to_kseg0(hw::TEX_ARENA_PHYS), TEX_ARENA_USED);
}

/// Texture 0: Glowing synthwave neon perspective grid (32x32 RGBA16).
fn gen_neon_grid(dst: &mut [u16]) {
    for y in 0..32usize {
        for x in 0..32usize {
            let dx = x.min(32 - x);
            let dy = y.min(32 - y);
            let d = dx.min(dy);
            let sub_dx = (x & 15).min(16 - (x & 15));
            let sub_dy = (y & 15).min(16 - (y & 15));
            let sub_d = sub_dx.min(sub_dy);

            let (r, g, b) = if d == 0 {
                // Bright electric cyan/white major grid line
                (230, 255, 255)
            } else if d == 1 {
                // Cyan bloom halo
                (60, 210, 255)
            } else if d == 2 {
                // Soft magenta/violet falloff
                (90, 60, 175)
            } else if sub_d == 0 {
                // Subtle magenta sub-grid line
                (170, 55, 195)
            } else {
                // Deep cosmic indigo floor tile with subtle center shimmer
                let cx = (x as i32 - 16).abs();
                let cy = (y as i32 - 16).abs();
                let glow = (16 - (cx + cy) / 2).max(0) as u8;
                (18 + glow, 10 + glow / 2, 48 + glow * 2)
            };
            dst[y * 32 + x] = rgba5551(r, g, b, true);
        }
    }
}

/// Texture 1: Hyperborean carved marble & gold circuit temple stone (32x32 RGBA16).
fn gen_temple_stone(dst: &mut [u16]) {
    for y in 0..32usize {
        for x in 0..32usize {
            // Simple deterministic stone grain hash
            let h = ((x.wrapping_mul(73) ^ y.wrapping_mul(151) ^ (x * y).wrapping_mul(19)) & 31) as i32;
            let border = x == 0 || y == 0 || x == 31 || y == 31;
            let bevel = x == 1 || y == 1;
            let gold_inlay = ((x == 4 || x == 27) && (y >= 4 && y <= 27))
                || ((y == 4 || y == 27) && (x >= 4 && x <= 27))
                || (x == 15 && y >= 8 && y <= 23)
                || (y == 15 && x >= 8 && x <= 23);

            let (r, g, b) = if border {
                (42, 48, 70)
            } else if gold_inlay {
                (245, 200, 90)
            } else if bevel {
                (180, 195, 225)
            } else {
                let base = 108 + (h - 16);
                let wave = (((x + y * 2) & 15) as i32 - 8).abs() * 3;
                (
                    (base + wave).clamp(50, 220) as u8,
                    (base + wave + 8).clamp(55, 230) as u8,
                    (base + wave + 28).clamp(70, 250) as u8,
                )
            };
            dst[y * 32 + x] = rgba5551(r, g, b, true);
        }
    }
}

/// Texture 2: Shimmering crystal water caustics (32x32 RGBA16).
fn gen_water_caustic(dst: &mut [u16]) {
    for y in 0..32usize {
        for x in 0..32usize {
            // Dual-frequency diamond interference pattern for crisp caustics
            let u1 = ((x + y) & 15) as i32 - 8;
            let v1 = ((x + 32 - y) & 15) as i32 - 8;
            let u2 = ((x * 2 + y + 5) & 31) as i32 - 16;
            let v2 = ((y * 2 + 32 - x + 11) & 31) as i32 - 16;
            let ridge1 = 8 - u1.abs().min(v1.abs());
            let ridge2 = (16 - u2.abs().min(v2.abs())) / 2;
            let c = (ridge1 * 2 + ridge2).clamp(0, 24) as u32;
            let bright = (c * c) >> 2; // sharpen caustic filaments
            let r = (25 + (bright * 150) / 144).min(245) as u8;
            let g = (110 + (bright * 145) / 144).min(255) as u8;
            let b = (175 + (bright * 80) / 144).min(255) as u8;
            dst[y * 32 + x] = rgba5551(r, g, b, true);
        }
    }
}

/// Texture 3: Iridescent metallic ribbed sci-fi tech panels (32x32 RGBA16).
fn gen_tech_stripe(dst: &mut [u16]) {
    for y in 0..32usize {
        for x in 0..32usize {
            let seam_y = y == 0 || y == 15 || y == 16 || y == 31;
            let seam_x = x == 0 || x == 31;
            let glow_band = y == 7 || y == 8 || y == 23 || y == 24;
            let (r, g, b) = if seam_y || seam_x {
                (30, 35, 55)
            } else if glow_band {
                let pulse = if (x & 7) < 5 { 255 } else { 150 };
                (pulse, 225, 255)
            } else {
                // Brushed metallic sheen
                let grad = 140 + (((y & 15) as i32 - 7).abs() * 12);
                let stripe = if (x & 3) == 0 { 18 } else { 0 };
                (
                    (grad + stripe).min(240) as u8,
                    (grad + stripe + 10).min(250) as u8,
                    (grad + stripe + 28).min(255) as u8,
                )
            };
            dst[y * 32 + x] = rgba5551(r, g, b, true);
        }
    }
}

/// Texture 4: Cyberpunk skyscraper window grid facade (32x32 RGBA16).
fn gen_city_window(dst: &mut [u16]) {
    for y in 0..32usize {
        for x in 0..32usize {
            let cell_x = x >> 2;
            let cell_y = y >> 2;
            let in_x = x & 3;
            let in_y = y & 3;
            let is_window = in_x >= 1 && in_x <= 2 && in_y >= 1 && in_y <= 2;
            let hash = (cell_x.wrapping_mul(37) ^ cell_y.wrapping_mul(91) ^ (cell_x + cell_y).wrapping_mul(17)) & 15;
            let (r, g, b) = if !is_window {
                // Dark steel mullions & concrete frame
                (20, 22, 38)
            } else if hash < 5 {
                // Warm amber/gold lit apartment window
                (255, 200, 95)
            } else if hash < 8 {
                // Neon cyan office window
                (90, 235, 255)
            } else if hash == 8 {
                // Hot magenta neon sign accent
                (255, 75, 210)
            } else {
                // Dark unlit glass reflecting night sky
                (34, 42, 74)
            };
            dst[y * 32 + x] = rgba5551(r, g, b, true);
        }
    }
}

/// Compact 5x7 uppercase + digits + punctuation bitmap font packed into a 128x32 IA8 atlas.
/// Characters 0x20..=0x5F laid out in 16 columns x 4 rows of 8x8 pixel cells.
fn gen_font_atlas(dst: &mut [u8]) {
    for b in dst.iter_mut() {
        *b = 0;
    }

    for ch in 0x20u8..=0x5Fu8 {
        let idx = (ch - 0x20) as usize;
        let cell_x = (idx & 15) * 8;
        let cell_y = (idx >> 4) * 8;
        let rows = glyph_5x7(ch);
        for ry in 0..7usize {
            let bits = rows[ry];
            for rx in 0..5usize {
                if (bits & (1 << (4 - rx))) != 0 {
                    // IA8: upper nibble = intensity (0xF = white), lower nibble = alpha (0xF = opaque)
                    dst[(cell_y + ry) * 128 + (cell_x + rx + 1)] = 0xFF;
                    // Subtle drop shadow 1px down-right for crisp readability over 3D scenes
                    let sx = cell_x + rx + 2;
                    let sy = cell_y + ry + 1;
                    if sx < cell_x + 8 && sy < cell_y + 8 && dst[sy * 128 + sx] == 0 {
                        dst[sy * 128 + sx] = 0x0A; // dark intensity=0, semi-opaque shadow alpha=10
                    }
                }
            }
        }
    }
}

/// Returns 7 rows of 5-bit patterns (MSB = left pixel) for ASCII `0x20..=0x5F`.
fn glyph_5x7(ch: u8) -> [u8; 7] {
    match ch {
        b'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        b'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        b'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        b'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        b'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        b'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        b'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        b'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        b'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        b'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        b'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        b'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        b'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        b'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        b'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        b'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        b'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        b'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        b'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        b'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        b'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        b'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        b'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        b'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        b'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        b'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        b'0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        b'1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        b'2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        b'3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        b'4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        b'5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        b'6' => [0x0E, 0x10, 0x1E, 0x11, 0x11, 0x11, 0x0E],
        b'7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        b'8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        b'9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        b'-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        b'+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        b':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        b'.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x06, 0x06],
        b'/' => [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10],
        b'!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        b'*' => [0x00, 0x15, 0x0E, 0x1F, 0x0E, 0x15, 0x00],
        b'(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        b')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        _ => [0x00; 7],
    }
}
