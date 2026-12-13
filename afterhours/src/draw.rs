//! Assemble the visible ceiling bays and their contents. +Y is up.
use crate::{
    cos,
    rdp::{List, FLAT, FOCAL, V},
    sin,
    world::{Cell, Game, GALLERY, OFFICE, W},
};
type P = (f32, f32, f32);
struct Scene<'a> {
    game: &'a Game,
    list: List,
    eye: f32,
    s: f32,
    c: f32,
    lights: [(f32, f32, f32, u32); 24],
    count: usize,
}

fn tint(rgb: u32, f: f32) -> u32 {
    let ch = |i: u32| (((rgb >> i) & 255) as f32 * f).min(255.) as u32;
    ch(16) << 16 | ch(8) << 8 | ch(0)
}

impl Scene<'_> {
    fn vertex(&self, p: P, light: f32) -> V {
        let x = p.0 - self.game.x;
        let z = p.2 - self.game.z;
        let d = x * self.s + z * self.c;
        let fog = (1.07 - 0.031 * (x * x + z * z)).clamp(0.044, 1.);
        let torch = if self.game.torch {
            0.58 / (1. + 1.8 * (x * x + z * z))
        } else {
            0.
        };
        V {
            x: x * self.c - z * self.s,
            y: p.1 - self.eye,
            z: d,
            u: 0.,
            v: 0.,
            light: ((light + torch) * fog).min(1.23),
        }
    }

    fn surface(&mut self, tex: u32, color: u32, pts: [P; 4], light: [f32; 4]) {
        let h = if crate::rdp::rgba16(tex) { 31. } else { 63. };
        let mut q = [V::default(); 4];
        for i in 0..4 {
            q[i] = self.vertex(pts[i], light[i]);
            q[i].u = if i == 1 || i == 2 { 63. } else { 0. };
            q[i].v = if i >= 2 { h } else { 0. };
        }
        self.list.face(tex, color, q);
    }

    fn panel(&mut self, id: u32, rgb: u32, p: P, span: P, height: f32, l: f32) {
        let (x, y, z) = p;
        let (u, _, w) = span;
        self.surface(
            id,
            rgb,
            [
                (x - u, y + height, z - w),
                (x + u, y + height, z + w),
                (x + u, y, z + w),
                (x - u, y, z - w),
            ],
            [l; 4],
        );
    }

    fn glow(&mut self, pos: P, size: f32, color: u32) {
        let p = self.vertex(pos, 1.);
        if p.z > 4.9 {
            return;
        }
        // Bloom must not shine through a wall, or through the low ceiling
        // on the near side of a double-height room.
        let steps = (p.z * 10.) as i32;
        for i in 1..steps {
            let t = i as f32 / steps as f32;
            let x = self.game.x + (pos.0 - self.game.x) * t;
            let z = self.game.z + (pos.2 - self.game.z) * t;
            let c = self.game.at(x as i32, z as i32);
            if c.lamp == 0 || c.roof() < self.eye + (pos.1 - self.eye) * t {
                return;
            }
        }
        let color = (color & !255) | (((color & 255) as f32 * (1.12 - p.z * 0.22).min(1.)) as u32);
        if p.z > 0.24 && self.count < self.lights.len() {
            let k = FOCAL / p.z;
            self.lights[self.count] =
                (160. + p.x * k, self.list.horizon - p.y * k, size * k, color);
            self.count += 1;
        }
    }

    fn wall(
        &mut self,
        cell: Cell,
        x: f32,
        z: f32,
        dx: f32,
        dz: f32,
        low: f32,
        wall: u32,
        energy: f32,
    ) {
        let base = (x + dx * 0.5, z + dz * 0.5);
        let loc = |u: f32, y: f32| (base.0 + u * dz, y, base.1 - u * dx);
        let side = |s: f32| {
            let adjacent = self.game.at((x + s * dz) as i32, (z - s * dx) as i32);
            if adjacent.lamp == 0 {
                energy * 0.48
            } else {
                energy * 0.57 + adjacent.light(self.game.tick) * 0.38
            }
        };
        let mut top = cell.roof();
        let mut brightness = [side(-1.), energy, side(1.)];
        for b in &mut brightness {
            *b = (*b + 0.112) * if dx == 0. { 1. } else { 0.89 };
        }
        while top > low + 0.05 {
            let bottom = (top - 0.92).max(low);
            for i in 0..2 {
                let u = i as f32 * 0.5;
                let mut quad = [
                    self.vertex(loc(u - 0.5, top), brightness[i]),
                    self.vertex(loc(u, top), brightness[i + 1]),
                    self.vertex(loc(u, bottom), brightness[i + 1] * 0.83),
                    self.vertex(loc(u - 0.5, bottom), brightness[i] * 0.83),
                ];
                quad[0].u = u * 63.;
                quad[1].u = (u + 0.5) * 63.;
                quad[2].u = quad[1].u;
                quad[3].u = quad[0].u;
                quad[2].v = 63.;
                quad[3].v = 63.;
                self.list.face(0, wall, quad);
            }
            top = bottom;
        }
        if low > 0. {
            return;
        }
        let detail = |u: f32, y: f32| {
            let (x, y, z) = loc(u, y);
            (x - dx * 0.012, y, z - dz * 0.012)
        };
        let variant = cell.salt as i32 + dx as i32 * 7 + dz as i32 * 3;
        if cell.item == 6 && dz > 0. {
            self.panel(8, 0xf2ddce, detail(0., 0.), (0.32, 0., 0.), 0.72, 1.);
            self.panel(12, 0xffffff, detail(0., 0.74), (0.133, 0., 0.), 0.111, 1.);
            self.glow(detail(0., 0.8), 0.37, 0xff331f94);
        } else if variant & 3 == 1 {
            self.panel(
                16,
                0xffedc0,
                detail(0.24, 0.115),
                (0.026 * dz, 0., -0.026 * dx),
                0.047,
                energy,
            );
        } else if variant & 7 == 2 {
            self.panel(
                17,
                0xcfc4aa,
                detail(-0.125, 0.68),
                (0.15 * dz, 0., -0.15 * dx),
                0.12,
                energy,
            );
        }
    }

    fn waymark(&mut self, dir: u8, x: f32, z: f32) {
        let (dx, dz) = match dir {
            1 => (0., 1.),
            2 => (-1., 0.),
            3 => (1., 0.),
            _ => (0., -1.),
        };
        let p = |r: f32, f: f32| (x + dx * f + dz * r, 0.009, z + dz * f - dx * r);
        let offset = 0.25 + 0.035 * sin((self.game.tick % 66) as f32 / 66.);
        for s in [-0.1, 0.1] {
            self.surface(
                FLAT,
                0x87ffce,
                [
                    p(0., offset),
                    p(s, offset - 0.1),
                    p(s, offset - 0.06),
                    p(0., offset + 0.04),
                ],
                [1., 0.52, 0.67, 1.],
            );
        }
    }
    fn bay(&mut self, i: i32, k: i32) {
        let g = self.game;
        let cell = g.at(i, k);
        let x = i as f32;
        let z = k as f32;
        let key = cell.light(g.tick);
        // Re-enter the same institutional palette on every floor. The first
        // impossible object is still lit like ordinary office furniture.
        let depth = k - GALLERY;
        let office = depth < 5;
        let (paper, carpet, ceil) = match depth {
            ..=4 => (0xe7deaa, 0xaaa48c, 0xf4fff9),
            5..=10 => (0xf2bd86, 0x9f5943, 0xffecd1),
            11..=16 => (0x9fe4ce, 0x458b82, 0xd5fff7),
            17..=22 => (0xf4a3ae, 0x923255, 0xffdae8),
            _ => (0xeb6143, 0x823022, 0xffaf8d),
        };
        let mut light = [[0.; 3]; 3];
        for (r, row) in light.iter_mut().enumerate() {
            for (col, v) in row.iter_mut().enumerate() {
                let n = g.at(i + col as i32 - 1, k + r as i32 - 1);
                *v = n.light(g.tick);
            }
        }
        // Interpolate a common irradiance field over adjoining floors.
        // Solid neighbours contribute zero, producing soft contact shadows.
        let range = (x + 0.5 - g.x) * (x + 0.5 - g.x) + (z + 0.5 - g.z) * (z + 0.5 - g.z);
        let y = cell.roof();
        let mut ceiling = [V::default(); 9];
        let mut floor = [V::default(); 9];
        for r in 0..3 {
            for col in 0..3 {
                let mut value = 0.;
                for b in [1, r] {
                    for a in [1, col] {
                        value += light[b][a]
                    }
                }
                let center = r == 1 && col == 1;
                let l = if center && matches!(cell.item, 1 | 2 | 5) {
                    0.15
                } else {
                    0.043 + value * if center { 0.293 } else { 0.202 }
                };
                let v = &mut floor[3 * r + col];
                *v = self.vertex((x + col as f32 * 0.5, 0., z + r as f32 * 0.5), l);
                v.u = 31.5 * col as f32;
                v.v = 31.5 * r as f32;
                let bounce = if center { key * 1.02 } else { value * 0.144 };
                ceiling[3 * r + col] = V {
                    y: y - self.eye,
                    light: (0.13 + bounce) * (1.08 - 0.028 * range).clamp(0.045, 1.),
                    ..*v
                };
            }
        }
        if cell.item >= OFFICE && range < 10. {
            // Wrap a soft contact shadow around the actual footprint. Retain
            // the carpet UVs and light samples along shared tile edges.
            let (w, d) = cell.footprint();
            let mut inner = floor;
            for (i, v) in inner.iter_mut().enumerate() {
                let u = (i % 3) as f32 - 1.;
                let t = (i / 3) as f32 - 1.;
                let a = 0.5 + u * w;
                let b = 0.5 + t * d;
                *v = self.vertex((x + a, 0., z + b), 0.045 + 0.11 * (u * u + t * t));
                v.u = a * 63.;
                v.v = b * 63.;
            }
            for (a, b) in [
                (0, 1),
                (1, 2),
                (2, 5),
                (5, 8),
                (8, 7),
                (7, 6),
                (6, 3),
                (3, 0),
            ] {
                self.list
                    .face(1, carpet, [floor[a], floor[b], inner[b], inner[a]]);
            }
            self.list
                .face(1, carpet, [inner[0], inner[2], inner[8], inner[6]]);
        } else if range > 10. {
            let mut q = [floor[0], floor[2], floor[8], floor[6]];
            for v in &mut q {
                v.light += key * 0.10 * (1.07 - 0.031 * range).clamp(0., 1.)
            }
            self.list.face(1, carpet, q);
        } else {
            for n in [0, 1, 3, 4] {
                self.list.face(
                    1,
                    carpet,
                    [floor[n], floor[n + 1], floor[n + 4], floor[n + 3]],
                );
            }
        }
        if g.guiding && range < 9. {
            self.waymark(g.guide[k as usize * W + i as usize], x + 0.5, z + 0.5)
        }
        let lit = key > 0.4;
        let tile = if lit {
            3
        } else if cell.lamp == 1 {
            2
        } else {
            4
        };
        let roof = |u: f32, v: f32| (x + u, y, z + v);
        if range > 8. {
            self.surface(
                tile,
                ceil,
                [roof(0., 0.), roof(1., 0.), roof(1., 1.), roof(0., 1.)],
                [0.21 + key * 0.79; 4],
            );
        } else {
            for n in [0, 1, 3, 4] {
                self.list.face(
                    tile,
                    ceil,
                    [ceiling[n], ceiling[n + 1], ceiling[n + 4], ceiling[n + 3]],
                );
            }
        }
        if lit {
            // Two hot tubes above a cooler reflector. The grid is shaded
            // separately so the spill can cross from one bay to the next.
            if range < 8. {
                for side in [-0.045, 0.045] {
                    let p = |u: f32, v: f32| (x + u, y - 0.006, z + 0.5 + side + v);
                    self.surface(
                        FLAT,
                        if office { 0xf7ffff } else { 0xfffdef },
                        [
                            p(0.29, -0.026),
                            p(0.71, -0.026),
                            p(0.71, 0.026),
                            p(0.29, 0.026),
                        ],
                        [key * 1.1; 4],
                    );
                }
            }
            self.glow(
                roof(0.5, 0.5),
                0.63,
                if office { 0xe2fff452 } else { 0xfff8bb70 },
            );
        }
        for (dx, dz) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
            let adjacent = g.at(i + dx, k + dz);
            let low = if adjacent.lamp == 0 {
                0.
            } else {
                adjacent.roof()
            };
            let towards = (g.x - x - 0.5) * dx as f32 + (g.z - z - 0.5) * dz as f32;
            if low < y && towards < 0.5 {
                self.wall(
                    cell,
                    x + 0.5,
                    z + 0.5,
                    dx as f32,
                    dz as f32,
                    low,
                    paper,
                    key,
                );
            }
        }
        if cell.sign != 0 {
            // Face the incoming leg of each bend, including lateral turns.
            let span = |w: f32| match cell.facing {
                -1 => (0., 0., -w),
                1 => (0., 0., w),
                _ => (w, 0., 0.),
            };
            self.panel(
                12 + cell.sign as u32,
                0xffffff,
                (x + 0.5, 0.69, z + 0.5),
                span(0.217),
                0.137,
                1.,
            );
            self.panel(
                FLAT,
                0x272019,
                (x + 0.5, 0.827, z + 0.5),
                span(0.009),
                y - 0.827,
                1.,
            );
        }
        if range < 25. && cell.item >= OFFICE {
            self.furniture(cell, x + 0.5, z + 0.5, key);
        } else if range < 25. && (1..6).contains(&cell.item) {
            self.object(cell.item, x + 0.5, z + 0.5)
        }
    }

    fn rooms(&mut self) {
        // Grid traversal is used only to cull rooms. The RDP draws the
        // actual geometry, so furniture and ceiling heights are independent.
        let g = self.game;
        // Rays stop within nine bays. A rolling window keeps the clear
        // cost independent of the size of the floor.
        let mut seen = [0u32; 32];
        for j in 0..=96 {
            let ray = (j as f32 - 48.) / 49.;
            let dx = self.s + self.c * ray;
            let dz = self.c - self.s * ray;
            let mut i = g.x as i32;
            let mut k = g.z as i32;
            let step_x = if dx < 0. { -1 } else { 1 };
            let step_z = if dz < 0. { -1 } else { 1 };
            let sx = 1. / dx.abs().max(0.00001);
            let sz = 1. / dz.abs().max(0.00001);
            let mut tx = if dx < 0. {
                g.x - i as f32
            } else {
                i as f32 + 1. - g.x
            } * sx;
            let mut tz = if dz < 0. {
                g.z - k as f32
            } else {
                k as f32 + 1. - g.z
            } * sz;
            loop {
                if g.at(i, k).lamp == 0 {
                    break;
                }
                let row = &mut seen[k as usize & 31];
                let bit = 1 << (i & 31);
                if *row & bit == 0 {
                    *row |= bit;
                    self.bay(i, k);
                }
                if tx.min(tz) > 5.85 {
                    break;
                }
                if tx < tz {
                    tx += sx;
                    i += step_x
                } else {
                    tz += sz;
                    k += step_z
                }
            }
        }
    }
}

pub fn render(g: &Game, frame: u32) -> u32 {
    let mut scene = Scene {
        game: g,
        list: List::begin(frame, 119. + g.pitch),
        eye: 0.492 + g.bob + sin((g.tick % 281) as f32 / 281.) * 0.0024,
        s: sin(g.yaw),
        c: cos(g.yaw),
        lights: [(0., 0., 0., 0); 24],
        count: 0,
    };
    scene.rooms();
    let mut l = scene.list;
    for &(x, y, r, col) in &scene.lights[..scene.count] {
        l.halo(x, y, r, col);
    }
    l.overlay(5, 64, 0, 0, 320, 240, 0x080603eb);
    if g.title != 0 {
        let alpha = g.title.min(30) * 8;
        l.overlay(7, 128, 59, 176, 206, 40, 0x0f090300 | alpha);
        l.overlay(7, 128, 58, 175, 206, 40, 0xfff8db00 | alpha);
    }
    if g.fade > 0 {
        l.overlay(5, 64, 0, 0, 320, 240, g.fade * 5)
    }
    l.end()
}
#[path = "furniture.rs"]
mod furniture;
#[path = "props.rs"]
mod props;
