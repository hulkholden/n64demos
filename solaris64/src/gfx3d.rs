//! 3D transformation, lighting, near-plane & guard-band clipping, and HUD rendering.

use crate::hw;
use crate::math::{Mat4, Vec3, Vec4, clampf, lerpf};
use crate::rdp::{RdpList, ScreenVert};

#[derive(Clone, Copy)]
pub struct ClipVert {
    pub clip: Vec4,
    pub u: f32,
    pub v: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl ClipVert {
    #[inline(always)]
    fn lerp(a: &Self, b: &Self, t: f32) -> Self {
        Self {
            clip: Vec4::new(
                lerpf(a.clip.x, b.clip.x, t),
                lerpf(a.clip.y, b.clip.y, t),
                lerpf(a.clip.z, b.clip.z, t),
                lerpf(a.clip.w, b.clip.w, t),
            ),
            u: lerpf(a.u, b.u, t),
            v: lerpf(a.v, b.v, t),
            r: lerpf(a.r, b.r, t),
            g: lerpf(a.g, b.g, t),
            b: lerpf(a.b, b.b, t),
            a: lerpf(a.a, b.a, t),
        }
    }
}

/// Multi-light Gouraud + rim + distance fog lighting configuration.
#[derive(Clone, Copy)]
pub struct LightRig {
    pub key_dir: Vec3,
    pub key_col: [f32; 3],
    pub fill_dir: Vec3,
    pub fill_col: [f32; 3],
    pub ambient: [f32; 3],
    pub point_pos: Vec3,
    pub point_col: [f32; 3],
    pub point_strength: f32,
    pub fog_col: [f32; 3],
    pub fog_near: f32,
    pub fog_inv_range: f32,
    pub cam_pos: Vec3,
}

impl LightRig {
    /// Compute Gouraud RGB (0..255) for a world-space point & normal with base albedo `[0..1]`.
    #[inline]
    pub fn shade(&self, world_pos: Vec3, world_norm: Vec3, albedo: [f32; 3], spec_pow: f32) -> [f32; 3] {
        let mut r = self.ambient[0];
        let mut g = self.ambient[1];
        let mut b = self.ambient[2];

        // Key directional light (wrapped diffuse for softer transitions)
        let kd = clampf(world_norm.dot(self.key_dir) * 0.75 + 0.25, 0.0, 1.0);
        r += self.key_col[0] * kd;
        g += self.key_col[1] * kd;
        b += self.key_col[2] * kd;

        // Fill/rim directional light
        let fd = clampf(world_norm.dot(self.fill_dir), 0.0, 1.0);
        r += self.fill_col[0] * fd;
        g += self.fill_col[1] * fd;
        b += self.fill_col[2] * fd;

        // Dynamic orbiting colored point light
        if self.point_strength > 0.001 {
            let to_light = self.point_pos.sub(world_pos);
            let dist_sq = to_light.dot(to_light) + 2.5;
            let atten = self.point_strength / dist_sq;
            let ndl = clampf(world_norm.dot(to_light.normalize()) * 0.65 + 0.35, 0.0, 1.0);
            let p = atten * ndl;
            r += self.point_col[0] * p;
            g += self.point_col[1] * p;
            b += self.point_col[2] * p;
        }

        // Apply surface albedo
        r *= albedo[0];
        g *= albedo[1];
        b *= albedo[2];

        // Specular / Fresnel highlight for metallic/crystal sparkle
        let view_vec = self.cam_pos.sub(world_pos);
        let dist = view_vec.length();
        if spec_pow > 0.0 && dist > 0.01 {
            let vdir = view_vec.scale(1.0 / dist);
            let half = self.key_dir.add(vdir).normalize();
            let ndh = clampf(world_norm.dot(half), 0.0, 1.0);
            let s2 = ndh * ndh;
            let s4 = s2 * s2;
            let s8 = s4 * s4;
            let spec = s8 * spec_pow;
            r += self.key_col[0] * spec;
            g += self.key_col[1] * spec;
            b += self.key_col[2] * spec;
        }

        // Atmospheric distance fog blend
        if self.fog_inv_range > 0.0 {
            let f = clampf((dist - self.fog_near) * self.fog_inv_range, 0.0, 1.0);
            r = lerpf(r, self.fog_col[0], f);
            g = lerpf(g, self.fog_col[1], f);
            b = lerpf(b, self.fog_col[2], f);
        }

        [
            clampf(r * 255.0, 0.0, 255.0),
            clampf(g * 255.0, 0.0, 255.0),
            clampf(b * 255.0, 0.0, 255.0),
        ]
    }
}

/// Clip polygon against a single plane defined by signed distance function `d >= 0` is inside.
fn clip_plane<F: Fn(&ClipVert) -> f32>(
    src: &[ClipVert],
    src_len: usize,
    dst: &mut [ClipVert; 12],
    dist_fn: F,
) -> usize {
    if src_len == 0 {
        return 0;
    }
    let mut out_len = 0usize;
    let mut prev = src[src_len - 1];
    let mut prev_d = dist_fn(&prev);

    for i in 0..src_len {
        let cur = src[i];
        let cur_d = dist_fn(&cur);
        let prev_in = prev_d >= 0.0;
        let cur_in = cur_d >= 0.0;

        if cur_in != prev_in {
            let denom = prev_d - cur_d;
            let t = if denom > 1e-6 || denom < -1e-6 { prev_d / denom } else { 0.5 };
            if out_len < 12 {
                dst[out_len] = ClipVert::lerp(&prev, &cur, clampf(t, 0.0, 1.0));
                out_len += 1;
            }
        }
        if cur_in && out_len < 12 {
            dst[out_len] = cur;
            out_len += 1;
        }
        prev = cur;
        prev_d = cur_d;
    }
    out_len
}

/// Clip a clip-space triangle against near plane + RDP guard-band, then project and emit to RDP.
pub fn submit_clip_triangle(
    rdp: &mut RdpList,
    v0: ClipVert,
    v1: ClipVert,
    v2: ClipVert,
    textured: bool,
    zbuffer: bool,
    tile: u32,
    cull_back: bool,
) {
    // Fast trivial reject: all 3 vertices behind near plane or outside same frustum side
    if v0.clip.w <= 0.15 && v1.clip.w <= 0.15 && v2.clip.w <= 0.15 {
        return;
    }
    if v0.clip.x < -v0.clip.w && v1.clip.x < -v1.clip.w && v2.clip.x < -v2.clip.w {
        return;
    }
    if v0.clip.x > v0.clip.w && v1.clip.x > v1.clip.w && v2.clip.x > v2.clip.w {
        return;
    }
    if v0.clip.y < -v0.clip.w && v1.clip.y < -v1.clip.w && v2.clip.y < -v2.clip.w {
        return;
    }
    if v0.clip.y > v0.clip.w && v1.clip.y > v1.clip.w && v2.clip.y > v2.clip.w {
        return;
    }
    if v0.clip.z > v0.clip.w && v1.clip.z > v1.clip.w && v2.clip.z > v2.clip.w {
        return;
    }

    // Fast path: if completely inside guard-band & in front of near plane, skip polygon clipping!
    let guard = 1.25;
    let fast_ok = v0.clip.w > 0.25 && v1.clip.w > 0.25 && v2.clip.w > 0.25
        && v0.clip.z >= 0.0 && v1.clip.z >= 0.0 && v2.clip.z >= 0.0
        && v0.clip.x >= -guard * v0.clip.w && v0.clip.x <= guard * v0.clip.w
        && v1.clip.x >= -guard * v1.clip.w && v1.clip.x <= guard * v1.clip.w
        && v2.clip.x >= -guard * v2.clip.w && v2.clip.x <= guard * v2.clip.w
        && v0.clip.y >= -guard * v0.clip.w && v0.clip.y <= guard * v0.clip.w
        && v1.clip.y >= -guard * v1.clip.w && v1.clip.y <= guard * v1.clip.w
        && v2.clip.y >= -guard * v2.clip.w && v2.clip.y <= guard * v2.clip.w;

    if fast_ok {
        let s0 = project(&v0);
        let s1 = project(&v1);
        let s2 = project(&v2);
        if cull_back && is_backface(&s0, &s1, &s2) {
            return;
        }
        rdp.draw_triangle(&s0, &s1, &s2, textured, zbuffer, tile);
        return;
    }

    // Sutherland-Hodgman clip against near (w >= 0.2, z >= 0) and guard-band planes
    let mut buf_a = [v0; 12];
    let mut buf_b = [v0; 12];
    buf_a[0] = v0;
    buf_a[1] = v1;
    buf_a[2] = v2;
    let mut n = 3usize;

    n = clip_plane(&buf_a, n, &mut buf_b, |v| v.clip.z);
    if n < 3 { return; }
    n = clip_plane(&buf_b, n, &mut buf_a, |v| v.clip.w - 0.2);
    if n < 3 { return; }
    n = clip_plane(&buf_a, n, &mut buf_b, |v| v.clip.x + guard * v.clip.w);
    if n < 3 { return; }
    n = clip_plane(&buf_b, n, &mut buf_a, |v| guard * v.clip.w - v.clip.x);
    if n < 3 { return; }
    n = clip_plane(&buf_a, n, &mut buf_b, |v| v.clip.y + guard * v.clip.w);
    if n < 3 { return; }
    n = clip_plane(&buf_b, n, &mut buf_a, |v| guard * v.clip.w - v.clip.y);
    if n < 3 { return; }

    let s0 = project(&buf_a[0]);
    for i in 1..(n - 1) {
        let s1 = project(&buf_a[i]);
        let s2 = project(&buf_a[i + 1]);
        if cull_back && is_backface(&s0, &s1, &s2) {
            continue;
        }
        rdp.draw_triangle(&s0, &s1, &s2, textured, zbuffer, tile);
    }
}

#[inline(always)]
fn project(v: &ClipVert) -> ScreenVert {
    let inv_w = 1.0 / v.clip.w;
    let ndc_x = v.clip.x * inv_w;
    let ndc_y = v.clip.y * inv_w;
    let ndc_z = clampf(v.clip.z * inv_w, 0.001, 0.999);
    ScreenVert {
        x: (ndc_x + 1.0) * (hw::SCREEN_W as f32 * 0.5),
        y: (1.0 - ndc_y) * (hw::SCREEN_H as f32 * 0.5),
        z: ndc_z,
        inv_w,
        u: v.u,
        v: v.v,
        r: v.r,
        g: v.g,
        b: v.b,
        a: v.a,
    }
}

#[inline(always)]
fn is_backface(s0: &ScreenVert, s1: &ScreenVert, s2: &ScreenVert) -> bool {
    // Counter-clockwise in NDC (Y up) => clockwise in screen space (Y down) => negative cross is front
    let cross = (s1.x - s0.x) * (s2.y - s0.y) - (s1.y - s0.y) * (s2.x - s0.x);
    cross >= 0.0
}

/// Helper to build a pre-lit `ClipVert` from world position and color.
#[inline(always)]
pub fn make_clip_vert(vp: &Mat4, world_pos: Vec3, u: f32, v: f32, rgb: [f32; 3], a: f32) -> ClipVert {
    ClipVert {
        clip: vp.transform_point(world_pos),
        u,
        v,
        r: rgb[0],
        g: rgb[1],
        b: rgb[2],
        a,
    }
}

/// Emit a 3D quad split into two triangles (`v0-v1-v2`, `v0-v2-v3`).
#[inline]
pub fn submit_clip_quad(
    rdp: &mut RdpList,
    v0: ClipVert,
    v1: ClipVert,
    v2: ClipVert,
    v3: ClipVert,
    textured: bool,
    zbuffer: bool,
    tile: u32,
    cull_back: bool,
) {
    submit_clip_triangle(rdp, v0, v1, v2, textured, zbuffer, tile, cull_back);
    submit_clip_triangle(rdp, v0, v2, v3, textured, zbuffer, tile, cull_back);
}

/// Draw a smooth 3-stop Gouraud sky gradient covering the entire 320x240 viewport (no Z-test).
pub fn draw_sky_gradient(
    rdp: &mut RdpList,
    top: [f32; 3],
    horizon: [f32; 3],
    bottom: [f32; 3],
    horizon_y: f32,
) {
    let w = hw::SCREEN_W as f32;
    let h = hw::SCREEN_H as f32;
    let sv = |x: f32, y: f32, c: [f32; 3]| ScreenVert {
        x, y, z: 0.999, inv_w: 1.0, u: 0.0, v: 0.0, r: c[0], g: c[1], b: c[2], a: 255.0,
    };

    // Upper sky: 0 -> horizon_y
    let tl = sv(0.0, 0.0, top);
    let tr = sv(w, 0.0, top);
    let ml = sv(0.0, horizon_y, horizon);
    let mr = sv(w, horizon_y, horizon);
    rdp.draw_triangle(&tl, &tr, &mr, false, false, 0);
    rdp.draw_triangle(&tl, &mr, &ml, false, false, 0);

    // Lower sky/ground: horizon_y -> 240
    let bl = sv(0.0, h, bottom);
    let br = sv(w, h, bottom);
    rdp.draw_triangle(&ml, &mr, &br, false, false, 0);
    rdp.draw_triangle(&ml, &br, &bl, false, false, 0);
}

/// Draw a crisp 2D Gouraud-shaded circle/sun (for the synthwave horizon sun & lens glows).
pub fn draw_2d_gradient_disc(
    rdp: &mut RdpList,
    cx: f32,
    cy: f32,
    radius: f32,
    top_col: [f32; 3],
    bot_col: [f32; 3],
    alpha: f32,
    segments: usize,
) {
    let mid_col = [
        (top_col[0] + bot_col[0]) * 0.5,
        (top_col[1] + bot_col[1]) * 0.5,
        (top_col[2] + bot_col[2]) * 0.5,
    ];
    let center = ScreenVert {
        x: cx, y: cy, z: 0.99, inv_w: 1.0, u: 0.0, v: 0.0,
        r: mid_col[0], g: mid_col[1], b: mid_col[2], a: alpha,
    };
    let step = crate::math::TAU / (segments as f32);
    for i in 0..segments {
        let a0 = (i as f32) * step;
        let a1 = ((i + 1) as f32) * step;
        let x0 = cx + crate::math::cosf(a0) * radius;
        let y0 = cy + crate::math::sinf(a0) * radius;
        let x1 = cx + crate::math::cosf(a1) * radius;
        let y1 = cy + crate::math::sinf(a1) * radius;
        let t0 = clampf((y0 - (cy - radius)) / (2.0 * radius), 0.0, 1.0);
        let t1 = clampf((y1 - (cy - radius)) / (2.0 * radius), 0.0, 1.0);
        let v0 = ScreenVert {
            x: x0, y: y0, z: 0.99, inv_w: 1.0, u: 0.0, v: 0.0,
            r: lerpf(top_col[0], bot_col[0], t0),
            g: lerpf(top_col[1], bot_col[1], t0),
            b: lerpf(top_col[2], bot_col[2], t0),
            a: alpha,
        };
        let v1 = ScreenVert {
            x: x1, y: y1, z: 0.99, inv_w: 1.0, u: 0.0, v: 0.0,
            r: lerpf(top_col[0], bot_col[0], t1),
            g: lerpf(top_col[1], bot_col[1], t1),
            b: lerpf(top_col[2], bot_col[2], t1),
            a: alpha,
        };
        rdp.draw_triangle(&center, &v0, &v1, false, false, 0);
    }
}

/// Draw ASCII uppercase text using the 128x32 IA8 bitmap font loaded into `tile`.
pub fn draw_text(
    rdp: &mut RdpList,
    tile: u32,
    mut x: u32,
    y: u32,
    text: &[u8],
    scale: u32,
    r: u8,
    g: u8,
    b: u8,
    a: u8,
) {
    rdp.set_prim_color(r, g, b, a);
    let step_x = 7 * scale;
    let gw = 8 * scale;
    let gh = 8 * scale;
    // In 1-cycle TextureRectangle: dsdx = 1024 / scale (s5.10 fixed-point texels per pixel)
    let dsdx = (1024 / scale) as i32;
    let dtdy = (1024 / scale) as i32;

    for &byte in text {
        let ch = if byte >= b'a' && byte <= b'z' { byte - 32 } else { byte };
        if ch > 0x20 && ch <= 0x5F {
            let idx = (ch - 0x20) as i32;
            let s0 = (idx & 15) * 8;
            let t0 = (idx >> 4) * 8;
            if x + gw <= hw::SCREEN_W as u32 && y + gh <= hw::SCREEN_H as u32 {
                rdp.tex_rect(tile, x, y, x + gw, y + gh, s0, t0, dsdx, dtdy);
            }
        }
        x += step_x;
    }
}
