//! Direct RDP packets. One display list, one FullSync, no RSP microcode.
//! All command writes go through KSEG1. Textures are immutable, loaded by IPL3.
use crate::hardware::{LIST, LIST_END};

#[repr(align(16))]
pub struct Asset<const N: usize>(pub [u8; N]);

impl<const N: usize> Asset<N> {
    pub fn addr(&'static self) -> u32 {
        self.0.as_ptr() as u32 & 0x1fffffff
    }
}

#[derive(Clone, Copy, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

pub fn pt(x: f32, y: f32) -> Point {
    Point { x, y }
}

impl Point {
    pub fn offset(self, x: f32, y: f32) -> Self {
        pt(self.x + x, self.y + y)
    }
}

// The RDP computes (A-B)*C+D. Select identical inputs in both cycles:
// texel 0 for the panorama, primitive for facets, and primitive RGB with
// texel alpha times primitive alpha for lights and lettering.
const fn combine(rgb: u32, alpha: u32, a: u32, c: u32) -> (u32, u32) {
    (
        0xfcff81ff | a << 12 | c << 9,
        0xff007038 | a << 21 | c << 18 | rgb << 15 | alpha << 9 | rgb << 6 | alpha,
    )
}

const SKY: (u32, u32) = combine(1, 1, 7, 7);
const FLAT: (u32, u32) = combine(3, 3, 7, 7);
const MASK: (u32, u32) = combine(3, 7, 1, 3);
const OPAQUE: u32 = 0x00000200;
const ALPHA: u32 = 0x00504240;
pub const RGBA16: u32 = 0x100000;
pub const I8: u32 = 0x880000;

pub struct List {
    pos: u32,
}

impl List {
    pub fn new(frame: u32) -> Self {
        let mut list = Self { pos: LIST };
        list.cmd(0xff10013f, frame);
        list.cmd(0xed000000, (320 << 14) | (240 << 2));
        list.mode(SKY, OPAQUE);
        list
    }

    #[inline(always)]
    fn cmd(&mut self, hi: u32, lo: u32) {
        assert!(self.pos < LIST_END);
        let p = (0xa0000000 | self.pos) as i32 as *mut u32;
        unsafe {
            p.write_volatile(hi);
            p.add(1).write_volatile(lo);
        }
        self.pos += 8;
    }

    fn mode(&mut self, combine: (u32, u32), blender: u32) {
        self.cmd(0xe7000000, 0);
        // One cycle, no perspective divide, bilerp with RGB texels.
        self.cmd(0xef002cf0, blender);
        self.cmd(combine.0, combine.1);
    }

    pub fn masks(&mut self) {
        self.mode(MASK, ALPHA);
    }
    pub fn facets(&mut self) {
        self.mode(FLAT, OPAQUE);
    }
    pub fn translucent(&mut self) {
        self.mode(FLAT, ALPHA);
    }

    pub fn finish(mut self) -> u32 {
        self.cmd(0xe9000000, 0);
        self.pos
    }

    pub fn colour(&mut self, rgba: u32) {
        self.cmd(0xfa000000, rgba);
    }

    // One complete tile at TMEM offset 0. Width must be a multiple of eight.
    pub fn load(&mut self, format: u32, w: u32, h: u32, addr: u32) {
        let line = if format == I8 { w / 8 } else { w / 4 };
        let extent = ((w - 1) << 14) | ((h - 1) << 2);
        self.cmd(0xe7000000, 0);
        self.cmd(0xfd000000 | format | (w - 1), addr);
        self.cmd(0xf5000000 | format | (line << 9), 0x00080200); // clamp S/T
        self.cmd(0xe6000000, 0);
        self.cmd(0xf4000000, extent);
        self.cmd(0xe7000000, 0);
        self.cmd(0xf2000000, extent);
    }

    // Screen pixels, s10.5 texture origin, s5.10 texel step.
    pub fn rect(&mut self, x: u32, y: u32, w: u32, h: u32, s: u32, t: u32, step: u32) {
        self.cmd(
            0xe4000000 | ((x + w) << 14) | ((y + h) << 2),
            (x << 14) | (y << 2),
        );
        self.cmd((s << 16) | t, (step << 16) | step);
    }

    pub fn light(&mut self, p: Point, radius: i32, colour: u32) {
        let x = p.x as i32 - radius;
        let y = p.y as i32 - radius;
        let w = (x + 2 * radius).min(320) - x.max(0);
        let h = (y + 2 * radius).min(240) - y.max(0);
        if w > 0 && h > 0 {
            let step = 16384 / radius as u32;
            self.colour(colour);
            self.rect(
                x.max(0) as u32,
                y.max(0) as u32,
                w as u32,
                h as u32,
                (-x).max(0) as u32 * step >> 5,
                (-y).max(0) as u32 * step >> 5,
                step,
            );
        }
    }

    // Points sorted top to bottom. Y has quarter-pixel precision. Both upper
    // edges begin on the *integer* scanline preceding the top vertex.
    pub fn tri(&mut self, mut a: Point, mut b: Point, mut c: Point) {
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
        let ay = (a.y * 4.) as i32;
        let by = (b.y * 4.) as i32;
        let cy = (c.y * 4.) as i32;
        if ay == cy || cy <= 0 || ay >= 960 {
            return;
        }
        let slope = |dx: f32, dy: i32| if dy == 0 { 0. } else { 4. * dx / dy as f32 };
        let major = slope(c.x - a.x, cy - ay);
        let top = slope(b.x - a.x, by - ay);
        let bottom = slope(c.x - b.x, cy - by);
        let left = (b.x - a.x) * (cy - ay) as f32 > (c.x - a.x) * (by - ay) as f32;
        let f = (ay & 3) as f32 * 0.25;
        let fixed = |v: f32| (v * 65536.) as i32 as u32;
        self.cmd(
            0xc8000000 | ((left as u32) << 23) | (cy as u32 & 0x3fff),
            ((by as u32 & 0x3fff) << 16) | (ay as u32 & 0x3fff),
        );
        self.cmd(fixed(b.x), fixed(bottom));
        self.cmd(fixed(a.x - f * major), fixed(major));
        self.cmd(fixed(a.x - f * top), fixed(top));
    }

    pub fn quad(&mut self, a: Point, b: Point, c: Point, d: Point) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }
}
