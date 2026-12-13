//! Single-cycle material pipeline with perspective STW, RGB shading and Z.
//! Camera-space polygons are clipped before any division.
use crate::{hw, ASSETS};

#[derive(Clone, Copy, Default)]
pub struct V {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub u: f32,
    pub v: f32,
    pub light: f32,
}

impl V {
    fn lerp(self, b: Self, t: f32) -> Self {
        let a = self;
        let f = |x, y| x + (y - x) * t;
        Self {
            x: f(a.x, b.x),
            y: f(a.y, b.y),
            z: f(a.z, b.z),
            u: f(a.u, b.u),
            v: f(a.v, b.v),
            light: f(a.light, b.light),
        }
    }
}

pub const FLAT: u32 = 100;
pub fn rgba16(id: u32) -> bool {
    (12..16).contains(&id) || (id >= 18 && id != FLAT)
}
pub const FOCAL: f32 = 167.;
pub struct List {
    pos: u32,
    material: u32,
    pub horizon: f32,
}

impl List {
    #[inline(always)]
    fn cmd(&mut self, x: u32, y: u32) {
        let p = (0xa0000000 | self.pos) as i32 as *mut u32;
        unsafe {
            p.write_volatile(x);
            p.add(1).write_volatile(y);
        }
        self.pos += 8;
    }
    fn pipe(&mut self) {
        self.cmd(0xe7000000, 0)
    }
    pub fn begin(frame: u32, horizon: f32) -> Self {
        let mut l = Self {
            pos: hw::LIST,
            material: !0,
            horizon,
        };
        l.pipe();
        l.cmd(0xed000000, (320 << 14) | (240 << 2));
        l.cmd(0xefb00000, 0);
        l.cmd(0xfe000000, hw::Z);
        for (address, colour) in [(hw::Z, 0xfffcfffc), (frame, 0x08430843)] {
            l.cmd(0xff10013f, address);
            l.cmd(0xf7000000, colour);
            l.cmd(0xf6000000 | (319 << 14) | (239 << 2), 0);
            l.pipe();
        }
        l.cmd(0xef082cf0, 0x0f0a4030);
        l
    }
    pub fn end(mut self) -> u32 {
        self.cmd(0xe9000000, 0);
        self.pos
    }

    // Each material is exactly one TMEM load. I8, 64x64 unless noted.
    fn tile(&mut self, id: u32, w: u32, h: u32) {
        let physical = (ASSETS.0.as_ptr() as u32 & 0x1fffffff) + 4096 * (1 + id);
        let extent = ((w - 1) << 14) | ((h - 1) << 2);
        let (format, line) = if rgba16(id) {
            (0x100000, w / 4)
        } else {
            (0x880000, w / 8)
        };
        self.cmd(0xfd000000 | format | (w - 1), physical);
        self.cmd(0xf5000000 | format | (line << 9), 0x80200);
        self.cmd(0xe6000000, 0);
        self.cmd(0xf4000000, extent);
        self.pipe();
        self.cmd(0xf2000000, extent);
    }

    fn material(&mut self, id: u32) {
        if self.material == id {
            return;
        }
        self.pipe();
        if id == FLAT {
            self.cmd(0xfcffffff, 0xfffe793c); // shade only
        } else {
            self.tile(id, 64, if rgba16(id) { 32 } else { 64 });
            self.cmd(0xfc127e24, 0xfffff9fc); // TEXEL0 * SHADE, alpha from SHADE
        }
        self.material = id;
    }

    // A soft mask over the image, also used for the negative title stencil.
    pub fn overlay(&mut self, id: u32, width: u32, x: u32, y: u32, w: u32, h: u32, rgba: u32) {
        self.pipe();
        self.cmd(0xef002cf0, 0x00504240);
        self.cmd(0xfcff97ff, 0xff2dfeff);
        self.tile(id, width, 4096 / width);
        self.cmd(0xfa000000, rgba);
        self.cmd(
            0xe4000000 | ((x + w) << 14) | ((y + h) << 2),
            (x << 14) | (y << 2),
        );
        self.cmd(0, ((width * 1024 / w) << 16) | (4096 / width * 1024 / h));
    }

    pub fn face(&mut self, id: u32, rgb: u32, quad: [V; 4]) {
        // Leave a generous guard band. Adjacent polygons have identical
        // edges even when the player is right up against a wall.
        let mut a = [V::default(); 10];
        let mut b = a;
        a[..4].copy_from_slice(&quad);
        let mut n = 4;
        for plane in 0..5 {
            let dist = |v: V| match plane {
                0 => v.z - 0.064,
                1 => v.z * 1.08 + v.x,
                2 => v.z * 1.08 - v.x,
                3 => v.z * 1.42 + v.y,
                _ => v.z * 1.42 - v.y,
            };
            if a[..n].iter().all(|v| dist(*v) >= 0.) {
                continue;
            }
            let mut prev = a[n - 1];
            let mut d = dist(prev);
            let mut out = 0;
            for &v in &a[..n] {
                let e = dist(v);
                if (d < 0.) != (e < 0.) {
                    b[out] = prev.lerp(v, d / (d - e));
                    out += 1;
                }
                if e >= 0. {
                    b[out] = v;
                    out += 1;
                }
                prev = v;
                d = e;
            }
            if out < 3 {
                return;
            }
            n = out;
            a[..n].copy_from_slice(&b[..n]);
        }
        for p in &mut a[..n] {
            p.z = 1. / p.z;
            p.x = 160. + p.x * (FOCAL * p.z);
            p.y = self.horizon - p.y * (FOCAL * p.z);
        }
        if a[..n].iter().all(|v| v.y < 0.) || a[..n].iter().all(|v| v.y > 240.) {
            return;
        }
        self.material(id);
        for i in 2..n {
            self.tri(rgb, &a[0], &a[i - 1], &a[i]);
        }
    }

    fn tri<'a>(&mut self, rgb: u32, mut a: &'a V, mut b: &'a V, mut c: &'a V) {
        use core::mem::swap;
        if a.y > b.y {
            swap(&mut a, &mut b)
        }
        if b.y > c.y {
            swap(&mut b, &mut c)
        }
        if a.y > b.y {
            swap(&mut a, &mut b)
        }
        let (x1, y1) = (b.x - a.x, b.y - a.y);
        let (x2, y2) = (c.x - a.x, c.y - a.y);
        let area = x1 * y2 - x2 * y1;
        // Quantise coverage only. STW and the other attribute planes use
        // unrounded screen coordinates, so they stay put when Y snaps.
        let quarter_line = |y: f32| (y * 4. + 2048.5) as i32 - 2048;
        let yh = quarter_line(a.y);
        let ym = quarter_line(b.y);
        let yl = quarter_line(c.y);
        let hm = (ym - yh) as f32 * 0.25;
        let hl = (yl - yh) as f32 * 0.25;
        let coverage = x1 * hl - x2 * hm;
        if area.abs() < 0.016 || coverage.abs() < 0.016 || self.pos >= 0x17f000 {
            return;
        }
        let major = x2 / hl;
        let top = if ym == yh { 0. } else { x1 / hm };
        let bottom = if yl == ym {
            0.
        } else {
            (c.x - b.x) / (hl - hm)
        };
        let y = |q: i32| q as u32 & 0x3fff;
        let frac = (yh & 3) as f32 * 0.25;
        let x = a.x - frac * major;
        let fixed = |x: f32| (x.clamp(-32767., 32767.) * 65536.) as i32 as u32;
        let textured = self.material != FLAT;
        self.cmd(
            if textured { 0xcf000000 } else { 0xcd000000 }
                | (((coverage > 0.) as u32) << 23)
                | y(yl),
            y(ym) << 16 | y(yh),
        );
        self.cmd(fixed(b.x), fixed(bottom));
        self.cmd(fixed(x), fixed(major));
        self.cmd(fixed(a.x - frac * top), fixed(top));

        // Attributes start on the exact major edge at floor(YH).
        let y_shift = yh as f32 * 0.25 - a.y;
        let inv = 1. / area;
        let grad = |h: f32, m: f32, l: f32| {
            let dx = ((m - h) * y2 - (l - h) * y1) * inv;
            let dy = ((l - h) * x1 - (m - h) * x2) * inv;
            let de = dy + major * dx;
            [h + dy * y_shift - de * frac, dx, de, dy]
        };
        let intensity = grad(a.light, b.light, c.light);
        let channel = |shift: u32| intensity.map(|v| fixed(v * ((rgb >> shift) & 255) as f32));
        self.coeffs(channel(16), channel(8), channel(0), [255 << 16, 0, 0, 0]);
        if textured {
            let w = 0.85 / a.z.max(b.z).max(c.z);
            let st = |p: &V| p.z * w * 32.;
            self.coeffs(
                grad(st(a) * a.u, st(b) * b.u, st(c) * c.u).map(fixed),
                grad(st(a) * a.v, st(b) * b.v, st(c) * c.v).map(fixed),
                grad(st(a) * 1024., st(b) * 1024., st(c) * 1024.).map(fixed),
                [0; 4],
            );
        }
        let depth = |z: f32| 32765. - z * 1900.;
        let z = grad(depth(a.z), depth(b.z), depth(c.z)).map(fixed);
        self.cmd(z[0], z[1]);
        self.cmd(z[2], z[3]);
    }

    // The RDP groups components by derivative, then splits whole and
    // fractional halves into separate 64-bit words.
    #[inline(always)]
    fn coeffs(&mut self, r: [u32; 4], g: [u32; 4], b: [u32; 4], a: [u32; 4]) {
        let hi = |x: u32, y: u32| (x & 0xffff0000) | (y >> 16);
        let lo = |x: u32, y: u32| (x << 16) | (y & 65535);
        for i in [0, 2] {
            self.cmd(hi(r[i], g[i]), hi(b[i], a[i]));
            self.cmd(hi(r[i + 1], g[i + 1]), hi(b[i + 1], a[i + 1]));
            self.cmd(lo(r[i], g[i]), lo(b[i], a[i]));
            self.cmd(lo(r[i + 1], g[i + 1]), lo(b[i + 1], a[i + 1]));
        }
    }
}

impl List {
    pub fn halo(&mut self, x: f32, y: f32, r: f32, rgba: u32) {
        let r = (r as i32).clamp(3, 190);
        let x = x as i32 - r;
        let y = y as i32 - r;
        let x1 = (x + 2 * r).min(320);
        let y1 = (y + 2 * r).min(240);
        if x >= 320 || y >= 240 || x1 <= 0 || y1 <= 0 {
            return;
        }
        let step = 32768 / r as u32;
        self.pipe();
        self.cmd(0xef002cf0, 0x00504240);
        self.cmd(0xfcff97ff, 0xff2dfeff);
        if self.material != 6 {
            self.tile(6, 64, 64);
            self.material = 6;
        }
        self.cmd(0xfa000000, rgba);
        self.cmd(
            0xe4000000 | ((x1 as u32) << 14) | ((y1 as u32) << 2),
            ((x.max(0) as u32) << 14) | y.max(0) as u32 * 4,
        );
        self.cmd(
            ((-x).max(0) as u32 * step >> 5) << 16 | ((-y).max(0) as u32 * step >> 5),
            step << 16 | step,
        );
    }
}
