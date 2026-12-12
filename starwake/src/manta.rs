//! Articulated ray. X spans the fins, Y is up, positive Z trails the nose.
use crate::{
    cos,
    rdp::{pt, List, Point},
    sin,
};

struct Pose {
    centre: Point,
    size: f32,
    yaw: f32,
    pitch: f32,
    bank: f32,
}

fn flight(act: u32, t: f32) -> Pose {
    let u = t / 16.;
    let sweep = sin(u);
    let bob = sin(t * 0.5 - 0.12);
    let (x, y, size, yaw, pitch, bank) = match act {
        0 => (
            149. - 18. * sweep,
            96. - 4. * bob + 4. * sin(u * 2.),
            0.83 - 0.15 * sin(u),
            0.115 + 0.043 * sin(u - 0.107),
            0.105 + 0.018 * sin(u + 0.15),
            0.005 + 0.028 * sin(u - 0.04),
        ),
        1 => (
            160. + 45. * sin(u * 2.),
            132. - 22. * sweep - 7. * bob,
            0.81 + 0.34 * cos(u * 2.),
            -0.044 + 0.074 * sin(u * 2. + 0.31),
            0.099 + 0.022 * cos(u * 2.),
            0.115 * sin(u * 2. - 0.08),
        ),
        2 => (
            160. + 25. * sin(u * 3.),
            123. + 18. * cos(u * 3.),
            0.74 + 0.16 * cos(u * 2.),
            0.09 * sin(u * 2.),
            0.119 + 0.022 * sin(u * 3.),
            u + 0.046 * sin(u * 2.),
        ),
        _ => (
            160. - 42. * sweep,
            124. - 18. * cos(2. * u) - 7. * bob,
            0.87 + 0.2 * cos(u - 0.12),
            -0.112 - 0.174 * cos(u),
            0.114 + 0.025 * sin(u + 0.18),
            0.09 * sin(u * 2. + 0.28),
        ),
    };
    Pose {
        centre: pt(x, y),
        size,
        yaw,
        pitch,
        bank,
    }
}

struct Camera {
    centre: Point,
    size: f32,
    cy: f32,
    sy: f32,
    cp: f32,
    sp: f32,
    cb: f32,
    sb: f32,
}

impl Camera {
    fn new(p: Pose) -> Self {
        Self {
            centre: p.centre,
            size: p.size,
            cy: cos(p.yaw),
            sy: sin(p.yaw),
            cp: cos(p.pitch),
            sp: sin(p.pitch),
            cb: cos(p.bank),
            sb: sin(p.bank),
        }
    }

    fn project(&self, x: f32, y: f32, z: f32) -> Point {
        let side = x * self.cy + z * self.sy;
        let along = z * self.cy - x * self.sy;
        let high = y * self.cp - along * self.sp;
        let depth = along * self.cp + y * self.sp;
        let scale = self.size * 320. / (320. - depth);
        self.centre.offset(
            (side * self.cb - high * self.sb) * scale,
            -(side * self.sb + high * self.cb) * scale,
        )
    }
}

fn tail(list: &mut List, c: &Camera, phase: f32) {
    let mut prev = [Point::default(); 2];
    let mut last = c.project(0., 3., 21.);
    for i in 0..14 {
        let d = i as f32;
        let x = (d * 1.6) * sin(phase * 0.5 - d * 0.049);
        let y = (2. + d * 0.9) * sin(phase - d * 0.075);
        let z = d * 8.3 + 24.;
        let p = c.project(x, y, z);
        // Keep a thin screen-facing ribbon even when seen along the X axis.
        let dx = p.x - last.x;
        let dy = p.y - last.y;
        let width = if i == 13 {
            0.
        } else if i == 11 {
            2.45
        } else {
            0.62 + 4.8 / (1. + d * d)
        };
        let w = c.size * width / (dx.abs() + dy.abs() + 0.01);
        let edge = [p.offset(-dy * w, dx * w), p.offset(dy * w, -dx * w)];
        last = p;
        if i != 0 {
            list.colour(if i <= 3 {
                0x17245bff
            } else if i <= 10 {
                0x6afffbff
            } else {
                0xffd574ff
            });
            list.quad(prev[0], prev[1], edge[1], edge[0]);
        }
        prev = edge;
    }
}

// Ribs run from the leading lip to the trailing edge. Each tuple gives
// half-span, front Z, rear Z and the resting height of that section.
const RIBS: [(f32, f32, f32, f32); 7] = [
    (0., -38., 40., 7.),
    (12., -37., 29., 4.),
    (23., -32., 19., 1.),
    (46., -20., 14., 0.),
    (72., -4., 20., 2.),
    (96., 12., 26., 6.),
    (113., 33., 33., 9.),
];
const CHORD: [f32; 7] = [0., 0.085, 0.26, 0.56, 0.71, 0.93, 1.];
const CAMBER: [f32; 7] = [0., 0.31, 0.89, 1., 0.81, 0.18, 0.];
const PALETTE: [[u32; 6]; 6] = [
    [0xfff8cb, 0xffebb1, 0xaffcfa, 0xaefbff, 0xd7ffff, 0xffedbd],
    [0xffad57, 0x087397, 0x16cded, 0x1ef7ef, 0x46dcea, 0xbdffff],
    [0x1f438b, 0x0f316d, 0x164391, 0x136eb5, 0x2788cb, 0x13dce6],
    [0x0b1d55, 0x0b1a48, 0x0e285c, 0x182779, 0x362bac, 0xffbd66],
    [0x173f83, 0x12255a, 0x120f46, 0x1c1457, 0x48249c, 0xf77ca9],
    [0x14c3da, 0x61ebf2, 0xffd272, 0xfd9a7c, 0xff858c, 0xffcee2],
];

fn wing(list: &mut List, c: &Camera, side: f32, phase: f32, reverse: bool) -> Point {
    let mut grid = [[Point::default(); 7]; 7];
    let mut lights = [0; 7];
    for (i, &(x, front, back, rest)) in RIBS.iter().enumerate() {
        let s = x / 113.;
        let wave = phase - s * 0.23 + side * 0.022;
        let flex = sin(wave);
        // Retract the tips as the wing bends, then let the trailing edge
        // follow with a delay. The centreline stays welded across both fins.
        let span = x * side * (1. - 0.135 * s * flex * flex);
        let amp = 46. * s * s;
        let height = rest + amp * flex;
        let twist = amp * (sin(wave - 0.105) - flex);
        let ridge = 11. * (1. - s);
        lights[i] = ((cos(wave + side * 0.14) * 0.5 + 0.5) * 24.) as u32;
        for (j, &v) in CHORD.iter().enumerate() {
            let z = front + (back - front) * v;
            let y = height + twist * v * (1. - s) + ridge * CAMBER[j] - v * rest * (1. - s);
            grid[i][j] = c.project(span, y, z);
        }
    }
    for k in 0..6 {
        let i = if reverse { 5 - k } else { k };
        let inner = grid[i];
        let outer = grid[i + 1];
        for f in 0..6 {
            let j = if c.cy > 0. { f } else { 5 - f };
            let shade = if j >= 2 && j <= 4 && i < 5 {
                lights[i] * 0x010201
            } else {
                0
            };
            let colour = PALETTE[j][i] + shade;
            list.colour(colour << 8 | 255);
            list.tri(inner[j], outer[j], inner[j + 1]);
            if i != 5 {
                list.colour(((colour - (colour >> 3 & 0x1f1f1f)) << 8) | 255);
                list.tri(inner[j + 1], outer[j], outer[j + 1]);
            }
        }
        // Two rows of luminescent ocelli follow the folds.
        if i > 0 && i < 5 {
            for j in [3, 4] {
                let a = inner[j];
                let b = outer[j];
                let p = pt(a.x * 0.64 + b.x * 0.36, a.y * 0.64 + b.y * 0.36);
                let size = if j == 3 { 2.4 } else { 1.25 };
                diamond(
                    list,
                    p,
                    c.size * size,
                    if j == 3 { 0xc2fffbff } else { 0x36f5ffff },
                );
            }
        }
    }
    // Forward lobes, with gold tips and a luminous eye behind each.
    let horn = c.project(9. * side, 3., -52.);
    list.colour(0x075589ff);
    list.tri(grid[1][2], c.project(21. * side, 1., -33.), horn);
    list.colour(0xffcf77ff);
    list.tri(grid[1][0], c.project(15. * side, 5., -40.), horn);
    diamond(list, grid[1][1], 2.6 * c.size, 0x051735ff);
    diamond(list, grid[1][1], 1.4 * c.size, 0xfff9beff);
    grid[6][0]
}

fn diamond(list: &mut List, p: Point, r: f32, colour: u32) {
    list.colour(colour);
    list.quad(
        p.offset(-r, 0.),
        p.offset(0., -r * 1.45),
        p.offset(r, 0.),
        p.offset(0., r * 1.45),
    );
}

pub fn draw(list: &mut List, act: u32, t: f32) -> [Point; 3] {
    let c = Camera::new(flight(act, t));
    let phase = t * 0.5 + 0.19;
    let far = if c.sy > 0. { 1. } else { -1. };
    if c.cy < 0. {
        tail(list, &c, phase);
    }
    let a = wing(list, &c, far, phase, true);
    let b = wing(list, &c, -far, phase, false);
    if c.cy >= 0. {
        tail(list, &c, phase);
    }
    let core = c.project(0., 18., -2.);
    for (r, col) in [(10., 0xffb35eff), (7., 0x16184fff), (4., 0x97ffffff)] {
        list.colour(col);
        list.quad(
            c.project(-r, 16., -2.),
            c.project(0., 17., -2. - r * 1.8),
            c.project(r, 16., -2.),
            c.project(0., 17., -2. + r * 1.8),
        );
    }
    [a, b, core]
}
