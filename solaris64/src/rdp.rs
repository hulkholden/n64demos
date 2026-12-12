//! Direct hardware N64 RDP command list builder.
//! Generates standard 64-bit-aligned RDP packets consumed by real N64 RDP hardware
//! via DPC_START/DPC_END and by n64js's WebGL-accelerated RDPGraphics backend.

use crate::hw;

// RDP image formats & sizes
pub const FMT_RGBA: u32 = 0;
pub const FMT_IA: u32 = 3;
pub const SIZ_8B: u32 = 1;
pub const SIZ_16B: u32 = 2;

// Color combiner presets (1-cycle mode: both cycle 1 and cycle 2 configured identically)
// CC fields: (A - B) * C + D
// RGB: 0=COMBINED, 1=TEXEL0, 2=TEXEL1, 3=PRIM, 4=SHADE, 5=ENV, 6=1, 31(C)/15(A,B)/7(D)=0
// Alpha: 0=COMBINED, 1=TEXEL0, 2=TEXEL1, 3=PRIM, 4=SHADE, 5=ENV, 6=1, 7=0
const fn make_combine(
    a0: u32, b0: u32, c0: u32, d0: u32,
    aa0: u32, ab0: u32, ac0: u32, ad0: u32,
    a1: u32, b1: u32, c1: u32, d1: u32,
    aa1: u32, ab1: u32, ac1: u32, ad1: u32,
) -> (u32, u32) {
    let hi = ((a0 & 0xF) << 20)
        | ((c0 & 0x1F) << 15)
        | ((aa0 & 0x7) << 12)
        | ((ac0 & 0x7) << 9)
        | ((a1 & 0xF) << 5)
        | (c1 & 0x1F);
    let lo = ((b0 & 0xF) << 28)
        | ((b1 & 0xF) << 24)
        | ((aa1 & 0x7) << 21)
        | ((ac1 & 0x7) << 18)
        | ((d0 & 0x7) << 15)
        | ((ab0 & 0x7) << 12)
        | ((ad0 & 0x7) << 9)
        | ((d1 & 0x7) << 6)
        | ((ab1 & 0x7) << 3)
        | (ad1 & 0x7);
    (hi, lo)
}

/// Pure Gouraud shaded color & alpha: RGB = SHADE, A = SHADE
pub const COMBINE_SHADE: (u32, u32) = make_combine(
    15, 15, 31, 4, 7, 7, 7, 4,
    15, 15, 31, 4, 7, 7, 7, 4,
);

/// Textured modulated by Gouraud shade: RGB = TEXEL0 * SHADE, A = SHADE
pub const COMBINE_TEX_SHADE: (u32, u32) = make_combine(
    1, 15, 4, 7, 7, 7, 7, 4,
    1, 15, 4, 7, 7, 7, 7, 4,
);

/// Textured modulated by Primitive color & alpha (for HUD text / glowing sprites):
/// RGB = TEXEL0 * PRIMITIVE, A = TEXEL0 * PRIMITIVE
pub const COMBINE_TEX_PRIM: (u32, u32) = make_combine(
    1, 15, 3, 7, 1, 7, 3, 7,
    1, 15, 3, 7, 1, 7, 3, 7,
);

// SetOtherModes High word constants (bits 23..0 of cmd0)
const OM_ATOMIC_PRIM: u32 = 1 << 23;
const OM_CYC_1CYCLE: u32 = 0 << 20;
const OM_CYC_FILL: u32 = 3 << 20;
const OM_PERSP_TEX: u32 = 1 << 19;
const OM_TF_POINT: u32 = 0 << 12;
const OM_TF_BILERP: u32 = 2 << 12;
const OM_TC_FILT: u32 = 6 << 9; // G_TC_FILT (standard texture filter convert)

// SetOtherModes Low word constants
const RM_Z_CMP: u32 = 0x0010;
const RM_Z_UPD: u32 = 0x0020;
const RM_IM_RD: u32 = 0x0040;
const RM_ZMODE_OPA: u32 = 0x0000;
const RM_ZMODE_XLU: u32 = 0x0800;
const RM_FORCE_BL: u32 = 0x4000;

// Blender encodings (both cycle 1 & cycle 2):
// Pass-through opaque: GBL_c1(CLR_IN, 0, CLR_IN, 1) | GBL_c2(CLR_IN, 0, CLR_IN, 1) = 0x0F0A_0000
const BL_OPAQUE: u32 = 0x0F0A_0000;
// Alpha blend: GBL_c1(CLR_IN, A_IN, CLR_MEM, 1MA) | GBL_c2(CLR_IN, A_IN, CLR_MEM, 1MA) = 0x0050_0000
const BL_ALPHA: u32 = 0x0050_0000;

pub const MODE_FILL: (u32, u32) = (OM_ATOMIC_PRIM | OM_CYC_FILL, 0);
pub const MODE_OPA_NOZ: (u32, u32) = (
    OM_CYC_1CYCLE | OM_TC_FILT,
    BL_OPAQUE | RM_FORCE_BL | RM_ZMODE_OPA,
);
pub const MODE_OPA_Z: (u32, u32) = (
    OM_CYC_1CYCLE | OM_PERSP_TEX | OM_TF_BILERP | OM_TC_FILT,
    BL_OPAQUE | RM_FORCE_BL | RM_Z_CMP | RM_Z_UPD | RM_ZMODE_OPA,
);
pub const MODE_XLU_NOZ: (u32, u32) = (
    OM_CYC_1CYCLE | OM_PERSP_TEX | OM_TF_BILERP | OM_TC_FILT,
    BL_ALPHA | RM_FORCE_BL | RM_IM_RD | RM_ZMODE_XLU,
);
pub const MODE_XLU_Z: (u32, u32) = (
    OM_CYC_1CYCLE | OM_PERSP_TEX | OM_TF_BILERP | OM_TC_FILT,
    BL_ALPHA | RM_FORCE_BL | RM_IM_RD | RM_Z_CMP | RM_ZMODE_XLU,
);
pub const MODE_HUD_TEX: (u32, u32) = (
    OM_CYC_1CYCLE | OM_TF_POINT | OM_TC_FILT,
    BL_ALPHA | RM_FORCE_BL | RM_IM_RD | RM_ZMODE_XLU,
);

/// Pack 8-bit RGB to a duplicated 16-bit RGBA5551 fill color word for `SetFillColor`.
#[inline(always)]
pub const fn fill_color_rgba16(r: u8, g: u8, b: u8) -> u32 {
    let c = (((r as u32 >> 3) & 0x1F) << 11)
        | (((g as u32 >> 3) & 0x1F) << 6)
        | (((b as u32 >> 3) & 0x1F) << 1)
        | 1;
    (c << 16) | c
}

/// Screen-space vertex for direct hardware RDP triangle emission.
#[derive(Clone, Copy)]
pub struct ScreenVert {
    pub x: f32,
    pub y: f32,
    pub z: f32,     // Normalized depth in [0.0, 1.0] (0 = near, 1 = far)
    pub inv_w: f32, // 1 / clip_w (> 0)
    pub u: f32,     // Texture S in texels
    pub v: f32,     // Texture T in texels
    pub r: f32,     // [0..255]
    pub g: f32,     // [0..255]
    pub b: f32,     // [0..255]
    pub a: f32,     // [0..255]
}

/// Direct hardware RDP command buffer writer.
pub struct RdpList {
    base_phys: u32,
    ptr: *mut u32,
    len: usize,
    cap: usize,
}

impl RdpList {
    pub fn new(base_phys: u32, cap_words: usize) -> Self {
        Self {
            base_phys,
            ptr: hw::phys_to_kseg0(base_phys) as *mut u32,
            len: 0,
            cap: cap_words,
        }
    }

    #[inline(always)]
    pub fn reset(&mut self) {
        self.len = 0;
    }

    #[inline(always)]
    pub fn start_phys(&self) -> u32 {
        self.base_phys
    }

    #[inline(always)]
    pub fn end_phys(&self) -> u32 {
        self.base_phys + (self.len as u32) * 4
    }

    #[inline(always)]
    pub fn has_space(&self, words: usize) -> bool {
        self.len + words + 16 <= self.cap
    }

    #[inline(always)]
    fn push2(&mut self, w0: u32, w1: u32) {
        if self.len + 2 <= self.cap {
            unsafe {
                self.ptr.add(self.len).write(w0);
                self.ptr.add(self.len + 1).write(w1);
            }
            self.len += 2;
        }
    }

    #[inline(always)]
    fn push4(&mut self, w0: u32, w1: u32, w2: u32, w3: u32) {
        if self.len + 4 <= self.cap {
            unsafe {
                let p = self.ptr.add(self.len);
                p.write(w0);
                p.add(1).write(w1);
                p.add(2).write(w2);
                p.add(3).write(w3);
            }
            self.len += 4;
        }
    }

    #[inline(always)]
    pub fn sync_load(&mut self) {
        self.push2(0xE600_0000, 0);
    }

    #[inline(always)]
    pub fn sync_pipe(&mut self) {
        self.push2(0xE700_0000, 0);
    }

    #[inline(always)]
    pub fn sync_full(&mut self) {
        self.push2(0xE900_0000, 0);
    }

    #[inline(always)]
    pub fn set_scissor(&mut self, x0: u32, y0: u32, x1: u32, y1: u32) {
        let w0 = 0xED00_0000 | (((x0 << 2) & 0xFFF) << 12) | ((y0 << 2) & 0xFFF);
        let w1 = (((x1 << 2) & 0xFFF) << 12) | ((y1 << 2) & 0xFFF);
        self.push2(w0, w1);
    }

    #[inline(always)]
    pub fn set_other_modes(&mut self, mode: (u32, u32)) {
        self.push2(0xEF00_0000 | (mode.0 & 0x00FF_FFFF), mode.1);
    }

    #[inline(always)]
    pub fn set_combine(&mut self, combine: (u32, u32)) {
        self.push2(0xFC00_0000 | (combine.0 & 0x00FF_FFFF), combine.1);
    }

    #[inline(always)]
    pub fn set_fill_color(&mut self, color: u32) {
        self.push2(0xF700_0000, color);
    }

    #[inline(always)]
    pub fn set_prim_color(&mut self, r: u8, g: u8, b: u8, a: u8) {
        let rgba = ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (a as u32);
        self.push2(0xFA00_0000, rgba);
    }

    #[inline(always)]
    pub fn set_color_image(&mut self, fmt: u32, siz: u32, width: u32, phys_addr: u32) {
        let w0 = 0xFF00_0000 | ((fmt & 7) << 21) | ((siz & 3) << 19) | ((width - 1) & 0xFFF);
        self.push2(w0, phys_addr & 0x03FF_FFFF);
    }

    #[inline(always)]
    pub fn set_mask_image(&mut self, phys_addr: u32) {
        self.push2(0xFE00_0000, phys_addr & 0x03FF_FFFF);
    }

    #[inline(always)]
    pub fn set_texture_image(&mut self, fmt: u32, siz: u32, width: u32, phys_addr: u32) {
        let w0 = 0xFD00_0000 | ((fmt & 7) << 21) | ((siz & 3) << 19) | ((width - 1) & 0xFFF);
        self.push2(w0, phys_addr & 0x03FF_FFFF);
    }

    #[inline(always)]
    pub fn set_tile(
        &mut self,
        fmt: u32,
        siz: u32,
        line_words64: u32,
        tmem_words64: u32,
        tile: u32,
        palette: u32,
        cmt: u32,
        maskt: u32,
        shiftt: u32,
        cms: u32,
        masks: u32,
        shifts: u32,
    ) {
        let w0 = 0xF500_0000
            | ((fmt & 7) << 21)
            | ((siz & 3) << 19)
            | ((line_words64 & 0x1FF) << 9)
            | (tmem_words64 & 0x1FF);
        let w1 = ((tile & 7) << 24)
            | ((palette & 0xF) << 20)
            | ((cmt & 3) << 18)
            | ((maskt & 0xF) << 14)
            | ((shiftt & 0xF) << 10)
            | ((cms & 3) << 8)
            | ((masks & 0xF) << 4)
            | (shifts & 0xF);
        self.push2(w0, w1);
    }

    #[inline(always)]
    pub fn set_tile_size(&mut self, tile: u32, uls_10_2: u32, ult_10_2: u32, lrs_10_2: u32, lrt_10_2: u32) {
        let w0 = 0xF200_0000 | ((uls_10_2 & 0xFFF) << 12) | (ult_10_2 & 0xFFF);
        let w1 = ((tile & 7) << 24) | ((lrs_10_2 & 0xFFF) << 12) | (lrt_10_2 & 0xFFF);
        self.push2(w0, w1);
    }

    #[inline(always)]
    pub fn load_tile(&mut self, tile: u32, uls_10_2: u32, ult_10_2: u32, lrs_10_2: u32, lrt_10_2: u32) {
        let w0 = 0xF400_0000 | ((uls_10_2 & 0xFFF) << 12) | (ult_10_2 & 0xFFF);
        let w1 = ((tile & 7) << 24) | ((lrs_10_2 & 0xFFF) << 12) | (lrt_10_2 & 0xFFF);
        self.push2(w0, w1);
    }

    /// Upload an RGBA16 texture of size `w x h` (power-of-two, `w * h * 2 <= 4096` bytes) into TMEM
    /// at `tmem_words64` and bind it to `tile` with wrap/mirror masks.
    pub fn load_rgba16_texture(
        &mut self,
        phys_addr: u32,
        w: u32,
        h: u32,
        mask_s: u32,
        mask_t: u32,
        tmem_words64: u32,
        tile: u32,
    ) {
        let line_words64 = (w * 2) >> 3; // 2 bytes per pixel / 8 bytes per 64-bit TMEM word
        self.sync_pipe();
        self.set_texture_image(FMT_RGBA, SIZ_16B, w, phys_addr);
        self.set_tile(FMT_RGBA, SIZ_16B, line_words64, tmem_words64, 7, 0, 0, 0, 0, 0, 0, 0);
        self.sync_load();
        self.load_tile(7, 0, 0, (w - 1) << 2, (h - 1) << 2);
        self.sync_pipe();
        self.set_tile(FMT_RGBA, SIZ_16B, line_words64, tmem_words64, tile, 0, 0, mask_t, 0, 0, mask_s, 0);
        self.set_tile_size(tile, 0, 0, (w - 1) << 2, (h - 1) << 2);
    }

    /// Upload an I8 or IA8 texture (e.g., 128x32 bitmap font atlas = 4096 bytes) into TMEM.
    pub fn load_ia8_texture(
        &mut self,
        phys_addr: u32,
        w: u32,
        h: u32,
        tmem_words64: u32,
        tile: u32,
    ) {
        let line_words64 = w >> 3; // 1 byte per pixel / 8 bytes per 64-bit TMEM word
        self.sync_pipe();
        self.set_texture_image(FMT_IA, SIZ_8B, w, phys_addr);
        self.set_tile(FMT_IA, SIZ_8B, line_words64, tmem_words64, 7, 0, 0, 0, 0, 0, 0, 0);
        self.sync_load();
        self.load_tile(7, 0, 0, (w - 1) << 2, (h - 1) << 2);
        self.sync_pipe();
        // Clamp mode (cm=2) so glyphs never bleed
        self.set_tile(FMT_IA, SIZ_8B, line_words64, tmem_words64, tile, 0, 2, 0, 0, 2, 0, 0);
        self.set_tile_size(tile, 0, 0, (w - 1) << 2, (h - 1) << 2);
    }

    /// FillRectangle in Fill mode (inclusive pixel coordinates `x0..=x1`, `y0..=y1`).
    #[inline(always)]
    pub fn fill_rect(&mut self, x0: u32, y0: u32, x1: u32, y1: u32) {
        let w0 = 0xF600_0000 | (((x1 << 2) & 0xFFF) << 12) | ((y1 << 2) & 0xFFF);
        let w1 = (((x0 << 2) & 0xFFF) << 12) | ((y0 << 2) & 0xFFF);
        self.push2(w0, w1);
    }

    /// Hardware 4-word RDP TextureRectangle (1-cycle mode, 1:1 texel mapping).
    #[inline(always)]
    pub fn tex_rect(
        &mut self,
        tile: u32,
        x0: u32,
        y0: u32,
        x1: u32,
        y1: u32,
        s0_texels: i32,
        t0_texels: i32,
        dsdx_s5_10: i32,
        dtdy_s5_10: i32,
    ) {
        let w0 = 0xE400_0000 | (((x1 << 2) & 0xFFF) << 12) | ((y1 << 2) & 0xFFF);
        let w1 = ((tile & 7) << 24) | (((x0 << 2) & 0xFFF) << 12) | ((y0 << 2) & 0xFFF);
        let w2 = (((s0_texels << 5) as u32 & 0xFFFF) << 16) | ((t0_texels << 5) as u32 & 0xFFFF);
        let w3 = (((dsdx_s5_10 as u32) & 0xFFFF) << 16) | ((dtdy_s5_10 as u32) & 0xFFFF);
        self.push4(w0, w1, w2, w3);
    }

    /// Clear Z-buffer and Color buffer at the start of a frame using standard hardware RDP FillRects.
    pub fn begin_frame(&mut self, fb_phys: u32, clear_color_rgba16: u32) {
        self.sync_pipe();
        self.set_scissor(0, 0, hw::SCREEN_W as u32, hw::SCREEN_H as u32);
        self.set_other_modes(MODE_FILL);

        // Clear 16-bit Z-buffer (recognized as WebGL depth clear by n64js when colorImage == depthImage)
        self.set_mask_image(hw::ZBUF_PHYS);
        self.set_color_image(FMT_RGBA, SIZ_16B, hw::SCREEN_W as u32, hw::ZBUF_PHYS);
        self.set_fill_color(0xFFFC_FFFC);
        self.fill_rect(0, 0, (hw::SCREEN_W - 1) as u32, (hw::SCREEN_H - 1) as u32);

        // Bind active framebuffer and clear it
        self.sync_pipe();
        self.set_color_image(FMT_RGBA, SIZ_16B, hw::SCREEN_W as u32, fb_phys);
        self.set_fill_color(clear_color_rgba16);
        self.fill_rect(0, 0, (hw::SCREEN_W - 1) as u32, (hw::SCREEN_H - 1) as u32);
        self.sync_pipe();
    }

    /// Emit a hardware RDP triangle packet (shaded, optionally textured and/or Z-buffered).
    /// Vertices are automatically sorted by Y and snapped to integer scanlines so both
    /// real N64 RDP edge stepping and n64js's RDPGraphics agree to sub-pixel precision.
    #[inline]
    pub fn draw_triangle(
        &mut self,
        v0: &ScreenVert,
        v1: &ScreenVert,
        v2: &ScreenVert,
        textured: bool,
        zbuffer: bool,
        tile: u32,
    ) {
        // Reserve worst-case packet size: 44 words (ShadeTextureZBuffer = 176 bytes)
        if !self.has_space(48) {
            return;
        }

        // Sort vertices top-to-bottom by Y: vh.y <= vm.y <= vl.y
        let mut vh = *v0;
        let mut vm = *v1;
        let mut vl = *v2;
        if vh.y > vm.y {
            core::mem::swap(&mut vh, &mut vm);
        }
        if vm.y > vl.y {
            core::mem::swap(&mut vm, &mut vl);
        }
        if vh.y > vm.y {
            core::mem::swap(&mut vh, &mut vm);
        }

        // Snap Y coordinates to integer scanlines (s12.2 with frac == 0) so
        // floor(yh) == yh and floor(ym) == ym on both real RDP hardware and n64js.
        let yh_i = fast_round(vh.y).clamp(-128, 384);
        let ym_i = fast_round(vm.y).clamp(-128, 384);
        let yl_i = fast_round(vl.y).clamp(-128, 384);

        if yl_i <= yh_i {
            return;
        }

        let yh = yh_i as f32;
        let ym = ym_i as f32;
        let yl = yl_i as f32;

        // Compute signed area in screen space (with snapped Y)
        let dy_hl = yl - yh;
        let dy_hm = ym - yh;
        let dy_ml = yl - ym;

        let dx_hl = vl.x - vh.x;
        let dx_hm = vm.x - vh.x;
        let dx_ml = vl.x - vm.x;

        // Cross product: positive => vm is to the LEFT of edge vh->vl (right-major = 1)
        //                negative => vm is to the RIGHT of edge vh->vl (left-major = 0)
        // Note: On screen, Y goes down, X goes right:
        // x_major_at_ym = vh.x + dx_hl * (dy_hm / dy_hl)
        // diff = x_major_at_ym - vm.x = (dx_hl * dy_hm - dx_hm * dy_hl) / dy_hl
        let area = dx_hl * dy_hm - dx_hm * dy_hl;
        if area > -0.25 && area < 0.25 {
            return;
        }

        let right_major: u32 = if area > 0.0 { 1 } else { 0 };
        let inv_area = 1.0 / area;

        // Edge slopes (s12.16 fixed point)
        let dxhdy = dx_hl / dy_hl;
        let dxmdy = if ym_i > yh_i { dx_hm / dy_hm } else { 0.0 };
        let dxldy = if yl_i > ym_i { dx_ml / dy_ml } else { 0.0 };

        // Start X values at snapped integer scanlines
        let xh = vh.x;
        let xm = vh.x;
        let xl = vm.x;

        // Opcode: 0xC8 | (shade=4) | (tex?2:0) | (z?1:0)
        let opcode = 0xCCu32 | (if textured { 2 } else { 0 }) | (if zbuffer { 1 } else { 0 });

        let yl_14 = ((yl_i << 2) as u32) & 0x3FFF;
        let ym_14 = ((ym_i << 2) as u32) & 0x3FFF;
        let yh_14 = ((yh_i << 2) as u32) & 0x3FFF;

        // Emit Edge Coefficients (8 words = 32 bytes)
        let w0 = (opcode << 24) | (right_major << 23) | ((tile & 7) << 16) | yl_14;
        let w1 = (ym_14 << 16) | yh_14;
        self.push4(w0, w1, to_s12_16(xl), to_s12_16(dxldy));
        self.push4(to_s12_16(xh), to_s12_16(dxhdy), to_s12_16(xm), to_s12_16(dxmdy));

        // Precompute plane gradient helpers:
        // Given attribute f(vh), f(vm), f(vl):
        // df_dx = ((fh - fl)*(ym - yh) - (fh - fm)*(yl - yh)) / ((xh - xl)*(ym - yh) - (xh - xm)*(yl - yh))
        // Note: denominator = (dx_hl * dy_hm - dx_hm * dy_hl) = area
        //Wait: let's verify sign carefully!
        // Let d1 = (vm - vh) = (dx_hm, dy_hm, df_hm)
        // Let d2 = (vl - vh) = (dx_hl, dy_hl, df_hl)
        // We want df_dx * dx_hm + df_dy * dy_hm = df_hm
        //         df_dx * dx_hl + df_dy * dy_hl = df_hl
        // Det = dx_hm * dy_hl - dx_hl * dy_hm = -area!
        // Therefore:
        //   df_dx = (df_hm * dy_hl - df_hl * dy_hm) / (-area)
        //         = (df_hl * dy_hm - df_hm * dy_hl) * inv_area
        //   df_dy = (dx_hm * df_hl - dx_hl * df_hm) / (-area)
        //         = (dx_hl * df_hm - dx_hm * df_hl) * inv_area
        //   df_de = df_dy + dxhdy * df_dx
        //         = df_hl / dy_hl!  <-- Exact identity along the major edge vh->vl!!
        let inv_dy_hl = 1.0 / dy_hl;

        // Subpixel X offset from floor(xh) to vh.x so base attribute at floor(xh) is exact
        let xh_floor_dx = fast_floor(xh) - xh;

        // Emit Shade Coefficients (16 words = 64 bytes)
        let (r_dx, r_de, r_dy) = grad(vh.r, vm.r, vl.r, dx_hm, dy_hm, dx_hl, dy_hl, inv_area, inv_dy_hl);
        let (g_dx, g_de, g_dy) = grad(vh.g, vm.g, vl.g, dx_hm, dy_hm, dx_hl, dy_hl, inv_area, inv_dy_hl);
        let (b_dx, b_de, b_dy) = grad(vh.b, vm.b, vl.b, dx_hm, dy_hm, dx_hl, dy_hl, inv_area, inv_dy_hl);
        let (a_dx, a_de, a_dy) = grad(vh.a, vm.a, vl.a, dx_hm, dy_hm, dx_hl, dy_hl, inv_area, inv_dy_hl);

        let r0 = vh.r + r_dx * xh_floor_dx;
        let g0 = vh.g + g_dx * xh_floor_dx;
        let b0 = vh.b + b_dx * xh_floor_dx;
        let a0 = vh.a + a_dx * xh_floor_dx;

        self.emit_ivec4_coeffs(
            [to_s15_16(r0), to_s15_16(g0), to_s15_16(b0), to_s15_16(a0)],
            [to_s15_16(r_dx), to_s15_16(g_dx), to_s15_16(b_dx), to_s15_16(a_dx)],
            [to_s15_16(r_de), to_s15_16(g_de), to_s15_16(b_de), to_s15_16(a_de)],
            [to_s15_16(r_dy), to_s15_16(g_dy), to_s15_16(b_dy), to_s15_16(a_dy)],
        );

        // Emit Texture Coefficients (16 words = 64 bytes) if textured
        if textured {
            // Normalize inv_w per triangle so max(inv_w) = 0.90 (never overflows s0.15 = 32767!)
            let mut max_iw = vh.inv_w;
            if vm.inv_w > max_iw { max_iw = vm.inv_w; }
            if vl.inv_w > max_iw { max_iw = vl.inv_w; }
            let norm = if max_iw > 1e-6 { 0.90 / max_iw } else { 0.90 };

            let iwh = vh.inv_w * norm;
            let iwm = vm.inv_w * norm;
            let iwl = vl.inv_w * norm;

            // S, T are in s10.5 * inv_w; W is in s0.15 (32768 * inv_w)
            let sh = vh.u * 32.0 * iwh;
            let sm = vm.u * 32.0 * iwm;
            let sl = vl.u * 32.0 * iwl;

            let th = vh.v * 32.0 * iwh;
            let tm = vm.v * 32.0 * iwm;
            let tl = vl.v * 32.0 * iwl;

            let wh = iwh * 32768.0;
            let wm = iwm * 32768.0;
            let wl = iwl * 32768.0;

            let (s_dx, s_de, s_dy) = grad(sh, sm, sl, dx_hm, dy_hm, dx_hl, dy_hl, inv_area, inv_dy_hl);
            let (t_dx, t_de, t_dy) = grad(th, tm, tl, dx_hm, dy_hm, dx_hl, dy_hl, inv_area, inv_dy_hl);
            let (w_dx, w_de, w_dy) = grad(wh, wm, wl, dx_hm, dy_hm, dx_hl, dy_hl, inv_area, inv_dy_hl);

            let s0 = sh + s_dx * xh_floor_dx;
            let t0 = th + t_dx * xh_floor_dx;
            let w0_val = wh + w_dx * xh_floor_dx;

            self.emit_ivec4_coeffs(
                [to_s15_16(s0), to_s15_16(t0), to_s15_16(w0_val), 0],
                [to_s15_16(s_dx), to_s15_16(t_dx), to_s15_16(w_dx), 0],
                [to_s15_16(s_de), to_s15_16(t_de), to_s15_16(w_de), 0],
                [to_s15_16(s_dy), to_s15_16(t_dy), to_s15_16(w_dy), 0],
            );
        }

        // Emit Z-Buffer Coefficients (4 words = 16 bytes) if zbuffer enabled
        if zbuffer {
            // RDP Z is s15.16 where [0..1] maps to [0 .. 0x7FFF_0000] (32767.0 * 65536.0)
            let zh = vh.z * 32767.0;
            let zm = vm.z * 32767.0;
            let zl = vl.z * 32767.0;
            let (z_dx, z_de, z_dy) = grad(zh, zm, zl, dx_hm, dy_hm, dx_hl, dy_hl, inv_area, inv_dy_hl);
            let z0 = zh + z_dx * xh_floor_dx;
            self.push4(
                to_s15_16(z0) as u32,
                to_s15_16(z_dx) as u32,
                to_s15_16(z_de) as u32,
                to_s15_16(z_dy) as u32,
            );
        }
    }

    #[inline(always)]
    fn emit_ivec4_coeffs(&mut self, base: [i32; 4], dx: [i32; 4], de: [i32; 4], dy: [i32; 4]) {
        // SGI RDP split-halfword layout:
        // [base_int_01, base_int_23, dx_int_01, dx_int_23,
        //  base_frc_01, base_frc_23, dx_frc_01, dx_frc_23,
        //  de_int_01,   de_int_23,   dy_int_01, dy_int_23,
        //  de_frc_01,   de_frc_23,   dy_frc_01, dy_frc_23]
        self.push4(
            pack_hi(base[0], base[1]),
            pack_hi(base[2], base[3]),
            pack_hi(dx[0], dx[1]),
            pack_hi(dx[2], dx[3]),
        );
        self.push4(
            pack_lo(base[0], base[1]),
            pack_lo(base[2], base[3]),
            pack_lo(dx[0], dx[1]),
            pack_lo(dx[2], dx[3]),
        );
        self.push4(
            pack_hi(de[0], de[1]),
            pack_hi(de[2], de[3]),
            pack_hi(dy[0], dy[1]),
            pack_hi(dy[2], dy[3]),
        );
        self.push4(
            pack_lo(de[0], de[1]),
            pack_lo(de[2], de[3]),
            pack_lo(dy[0], dy[1]),
            pack_lo(dy[2], dy[3]),
        );
    }
}

#[inline(always)]
fn grad(
    fh: f32,
    fm: f32,
    fl: f32,
    dx_hm: f32,
    dy_hm: f32,
    dx_hl: f32,
    dy_hl: f32,
    inv_area: f32,
    inv_dy_hl: f32,
) -> (f32, f32, f32) {
    let df_hm = fm - fh;
    let df_hl = fl - fh;
    let df_dx = (df_hl * dy_hm - df_hm * dy_hl) * inv_area;
    let df_dy = (dx_hl * df_hm - dx_hm * df_hl) * inv_area;
    let df_de = df_hl * inv_dy_hl;
    (df_dx, df_de, df_dy)
}

#[inline(always)]
fn pack_hi(a: i32, b: i32) -> u32 {
    ((a as u32) & 0xFFFF_0000) | (((b as u32) >> 16) & 0xFFFF)
}

#[inline(always)]
fn pack_lo(a: i32, b: i32) -> u32 {
    (((a as u32) & 0xFFFF) << 16) | ((b as u32) & 0xFFFF)
}

#[inline(always)]
fn to_s12_16(v: f32) -> u32 {
    let scaled = (v * 65536.0).clamp(-134_217_728.0, 134_217_727.0) as i32;
    (scaled as u32) & 0x0FFF_FFFF
}

#[inline(always)]
fn to_s15_16(v: f32) -> i32 {
    (v * 65536.0).clamp(-2_147_483_520.0, 2_147_483_520.0) as i32
}

#[inline(always)]
fn fast_round(v: f32) -> i32 {
    if v >= 0.0 {
        (v + 0.5) as i32
    } else {
        (v - 0.5) as i32
    }
}

#[inline(always)]
fn fast_floor(v: f32) -> f32 {
    let i = v as i32;
    if v < (i as f32) {
        (i - 1) as f32
    } else {
        i as f32
    }
}
