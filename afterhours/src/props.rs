//! The five galleries. All geometry is in the same depth buffer as the rooms.
use super::{cos, sin, tint, Scene, FLAT, P};

include!("../target/chair.rs");

fn roll(p: P, s: f32, c: f32) -> P {
    (p.0 * c - p.1 * s, p.0 * s + p.1 * c, p.2)
}
fn spin(p: P, s: f32, c: f32) -> P {
    (p.0 * c + p.2 * s, p.1, p.2 * c - p.0 * s)
}
fn add(a: P, b: P) -> P {
    (a.0 + b.0, a.1 + b.1, a.2 + b.2)
}

impl Scene<'_> {
    fn chair(&mut self, x: f32, z: f32, t: f32) {
        let tilt = t * 0.016 - 0.045;
        let turn = t * 0.042 - 0.192;
        let (s, c) = (sin(tilt), cos(tilt));
        let (u, v) = (sin(turn), cos(turn));
        let center = (x, 0.465 + 0.052 * sin(t * 0.31), z);
        let mut points = [(0., 0., 0.); POINTS.len()];
        for (i, &(a, b, d)) in POINTS.iter().enumerate() {
            let p = spin(
                roll((a, b * 0.96 + d * 0.28, d * 0.96 - b * 0.28), s, c),
                u,
                v,
            );
            points[i] = add(center, (p.0 * 0.006, p.1 * 0.006, p.2 * 0.006));
        }
        for &(idx, red) in FACES {
            let q = idx.map(|i| points[i]);
            // Converting Sculta Z-up to Y-up reverses the winding.
            let a = q[0];
            let b = q[1];
            let d = q[2];
            let e = (b.0 - a.0, b.1 - a.1, b.2 - a.2);
            let f = (d.0 - a.0, d.1 - a.1, d.2 - a.2);
            let n = (
                f.1 * e.2 - f.2 * e.1,
                f.2 * e.0 - f.0 * e.2,
                f.0 * e.1 - f.1 * e.0,
            );
            if n.0 * (a.0 - self.game.x) + n.1 * (a.1 - self.eye) + n.2 * (a.2 - self.game.z) >= 0.
            {
                continue;
            }
            let diffuse = (n.1 - 0.35 * n.0 - 0.31 * n.2) / (n.0.abs() + n.1.abs() + n.2.abs());
            let l = 0.62 + 0.46 * diffuse;
            self.surface(FLAT, if red { 0xff2b16 } else { 0x71695c }, q, [l; 4]);
        }
    }

    // A bevel-less box only needs the three faces towards the viewer.
    fn block(&mut self, p: P, w: f32, h: f32, d: f32, col: u32) {
        let (x, y, z) = p;
        let sx = if self.game.x > x { 1. } else { -1. };
        let sz = if self.game.z > z { 1. } else { -1. };
        let sy = if self.eye > y { 1. } else { -1. };
        self.panel(FLAT, col, (x, y - h, z + d * sz), (w, 0., 0.), 2. * h, 0.71);
        self.panel(FLAT, col, (x + w * sx, y - h, z), (0., 0., d), 2. * h, 0.47);
        let b = y + sy * h;
        self.surface(
            FLAT,
            col,
            [
                (x - w, b, z - d),
                (x + w, b, z - d),
                (x + w, b, z + d),
                (x - w, b, z + d),
            ],
            [if sy > 0. { 1. } else { 0.26 }; 4],
        );
    }

    fn television(&mut self, x: f32, z: f32, t: f32) {
        let y = 0.49 + 0.075 * sin(t * 0.2);
        self.block((x, y, z), 0.263, 0.19, 0.177, 0x675044);
        self.block((x, y, z + 0.17), 0.19, 0.14, 0.09, 0x3c312d);
        self.panel(
            FLAT,
            0x161219,
            (x - 0.033, y - 0.157, z - 0.184),
            (0.206, 0., 0.),
            0.314,
            1.,
        );
        let glitch = self.game.tick % 155 < 18;
        let blink = (self.game.tick * 17 & 15) as f32 * 0.015;
        self.panel(
            if glitch { 9 } else { 10 },
            if glitch { 0xff7a66 } else { 0xbefeff },
            (x - 0.033, y - 0.139, z - 0.193),
            (
                if self.game.tick % 2 == 0 {
                    0.187
                } else {
                    -0.187
                },
                0.,
                0.,
            ),
            0.278,
            1. - blink,
        );
        for k in 0..2 {
            self.block(
                (x + 0.212, y + 0.116 - 0.064 * k as f32, z - 0.19),
                0.023,
                0.022,
                0.014,
                0xe1c497,
            );
        }
        self.panel(
            17,
            0x574235,
            (x + 0.212, y - 0.145, z - 0.187),
            (0.035, 0., 0.),
            0.151,
            1.,
        );
        for s in [-1., 1.] {
            let a = (x, y + 0.19, z);
            let b = (x + s * 0.22, y + 0.37, z);
            let e = (0.005, 0., 0.);
            self.surface(FLAT, 0x221f1c, [a, b, add(b, e), add(a, e)], [1.; 4]);
        }
        if self.game.z < z {
            self.glow((x, y, z - 0.2), 0.42, 0x9cd6ff74)
        }
    }

    fn stairs(&mut self, x: f32, z: f32, t: f32) {
        // A disconnected, slowly rotating flight climbs up through itself.
        for n in 0..17 {
            let a = n as f32 * 0.084 + t * 0.019;
            let h = 0.04 + n as f32 * 0.102;
            let (s, c) = (sin(a), cos(a));
            let pos = |r: f32, y: f32, u: f32| add((x, h, z), spin((r, y, u), s, c));
            let colour = if n % 4 == 0 { 0xff7f50 } else { 0xeae9d1 };
            self.surface(
                FLAT,
                colour,
                [
                    pos(0.14, 0., -0.128),
                    pos(0.55, 0., -0.128),
                    pos(0.55, 0., 0.128),
                    pos(0.14, 0., 0.128),
                ],
                [0.62, 1., 1., 0.62],
            );
            let edge = if (self.game.z - z) * c + (self.game.x - x) * s > 0. {
                0.128
            } else {
                -0.128
            };
            for (a, b) in [((0.14, edge), (0.55, edge)), ((0.55, edge), (0.55, -edge))] {
                self.surface(
                    FLAT,
                    colour,
                    [
                        pos(a.0, 0., a.1),
                        pos(b.0, 0., b.1),
                        pos(b.0, -0.046, b.1),
                        pos(a.0, -0.046, a.1),
                    ],
                    [0.55, 0.55, 0.3, 0.3],
                );
            }
        }
    }

    fn passage(&mut self, x: f32, z: f32, t: f32) {
        for i in 0..8 {
            let phase = i as f32 * 0.031 + t * 0.038;
            let (s, c) = (sin(phase), cos(phase));
            let p =
                |u: f32, v: f32| add((x, 0.67, z + i as f32 * 0.24 - 0.8), roll((u, v, 0.), s, c));
            let r = 0.44;
            let w = 0.405;
            let outer = [p(-r, -r), p(r, -r), p(r, r), p(-r, r)];
            let inner = [p(-w, -w), p(w, -w), p(w, w), p(-w, w)];
            for j in 0..4 {
                let k = (j + 1) % 4;
                self.surface(
                    FLAT,
                    if i % 2 == 0 { 0xff3167 } else { 0xffecc1 },
                    [outer[j], outer[k], inner[k], inner[j]],
                    [0.56, 0.56, 1., 1.],
                );
            }
        }
    }

    fn watcher(&mut self, x: f32, z: f32, t: f32) {
        let y = 0.71 + 0.05 * sin(t * 0.18);
        let v = self.game.tick % 267;
        let height = if v < 14 {
            (v as f32 - 7.).abs() / 7.
        } else {
            1.
        };
        self.block((x, y, z), 0.495, 0.451, 0.108, 0x1b1015);
        let b = if self.game.z > z { 0.123 } else { -0.123 };
        self.panel(
            9,
            0xffe2a1,
            (x, y - height * 0.42, z + b),
            (0.465, 0., 0.),
            height * 0.84,
            1.,
        );
        for n in 0..10 {
            let phase = n as f32 * 0.1 + t * 0.043;
            self.block(
                (
                    x + cos(phase) * 0.67,
                    y + sin(phase) * 0.65,
                    z + sin(phase * 2.) * 0.39,
                ),
                0.052,
                0.061,
                0.052,
                tint(0xffb98c, 0.75 + 0.22 * sin(phase * 3.)),
            );
        }
    }

    pub(super) fn object(&mut self, kind: u8, x: f32, z: f32) {
        let t = (self.game.tick % 360000) as f32 / 60.;
        match kind {
            1 => self.chair(x, z, t),
            2 => self.television(x, z, t),
            3 => self.stairs(x, z, t),
            4 => self.passage(x, z, t),
            _ => self.watcher(x, z, t),
        }
    }
}
