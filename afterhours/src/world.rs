//! One map unit is a 3.2 m ceiling bay. Positive Z goes into the building.
use crate::{cos, sin, sound::Mixer};
pub const W: usize = 27;
pub const H: usize = 39;
pub const START: i32 = 13;
pub const END: i32 = 36;

#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Cell {
    pub lamp: u8, // 0 solid, 1 unlit, 2 working, 3 failing, 4 dark fixture
    pub item: u8,
    pub high: bool,
    pub sign: u8,
    pub salt: u8,
}

impl Cell {
    pub fn roof(self) -> f32 {
        if self.high {
            1.83
        } else {
            0.91
        }
    }
    fn phase(self, tick: u32) -> u32 {
        (tick + self.salt as u32 * 9) % (164 + self.salt as u32 / 2)
    }

    pub fn light(self, tick: u32) -> f32 {
        match self.lamp {
            2 => 0.94 + (self.salt % 4) as f32 * 0.02,
            3 => {
                // A different starter cycle and failure pattern in every bay.
                match self.phase(tick) {
                    0..=3 | 8..=10 | 13 | 17..=31 => 0.065,
                    4..=5 | 32..=34 => 0.46,
                    _ => 0.91,
                }
            }
            1 | 4 => 0.085,
            _ => 0.,
        }
    }
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 >> 8
    }
    fn roll(&mut self, n: u32) -> i32 {
        (self.next() % n) as i32
    }
}

#[repr(C)]
pub struct Game {
    pub cells: [Cell; W * H],
    pub seed: u32,
    pub tick: u32,
    pub level: u32,
    pub x: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub bob: f32,
    pub torch: bool,
    pub title: u32,
    pub fade: u32,
    speed: f32,
    side: f32,
    turn: f32,
    walk: f32,
    old_buttons: u32,
    pub guide: [u8; W * H],
    pub guiding: bool,
}

impl Game {
    pub fn new(seed: u32) -> Self {
        let mut g = Self {
            cells: [Cell::default(); W * H],
            seed,
            tick: 0,
            level: 0,
            x: 0.,
            z: 0.,
            yaw: 0.,
            pitch: 0.,
            bob: 0.,
            torch: false,
            title: 0,
            fade: 0,
            speed: 0.,
            side: 0.,
            turn: 0.,
            walk: 0.,
            old_buttons: 0,
            guide: [0; W * H],
            guiding: false,
        };
        g.build(seed, 0);
        g
    }

    pub fn at(&self, x: i32, z: i32) -> Cell {
        if x < 0 || z < 0 || x >= W as i32 || z >= H as i32 {
            return Cell::default();
        }
        self.cells[z as usize * W + x as usize]
    }
    fn edit(&mut self, x: i32, z: i32) -> &mut Cell {
        &mut self.cells[z as usize * W + x as usize]
    }
    fn room(&mut self, x: i32, z: i32, rx: i32, rz: i32, high: bool) {
        for k in z - rz..=z + rz {
            for i in x - rx..=x + rx {
                if (1..W as i32 - 1).contains(&i) && (1..=END).contains(&k) {
                    let c = self.edit(i, k);
                    c.lamp = 1;
                    c.high |= high;
                }
            }
        }
    }
    fn mark(&mut self, x: i32, z: i32, dir: u8) {
        self.guide[z as usize * W + x as usize] = dir;
    }

    // Flood out from the marked walk. Each branch points back to the
    // nearest point on that walk, even when several passages reconnect.
    fn wayfinding(&mut self) {
        let mut queue = [0u16; W * H];
        let mut tail = 0;
        for (i, &v) in self.guide.iter().enumerate() {
            if v != 0 {
                queue[tail] = i as u16;
                tail += 1;
            }
        }
        let mut head = 0;
        while head < tail {
            let i = queue[head] as usize;
            head += 1;
            for (j, dir) in [(i - W, 1), (i + 1, 2), (i - 1, 3), (i + W, 4)] {
                if self.cells[j].lamp != 0 && self.guide[j] == 0 {
                    self.guide[j] = dir;
                    queue[tail] = j as u16;
                    tail += 1;
                }
            }
        }
    }

    fn build(&mut self, seed: u32, level: u32) {
        self.seed = seed;
        self.tick = 0;
        self.level = level;
        self.title = if level == 0 { 200 } else { 0 };
        self.fade = if level == 0 { 0 } else { 50 };
        self.x = START as f32 + 0.34;
        self.z = 1.93;
        self.yaw = 0.016;
        self.pitch = 0.;
        self.speed = 0.;
        self.side = 0.;
        self.turn = 0.;
        self.bob = 0.;
        self.walk = 0.;
        self.torch = false;
        self.cells.fill(Cell::default());
        self.guide.fill(0);
        for k in 1..=7 {
            self.mark(START, k, 1)
        }
        let mut rng = Rng(seed);
        // Connect the galleries first. Side passages grow from the route
        // and can meet again, so no room depends on a lucky random walk.
        let mut x = START;
        self.room(x, 4, 0, 3, false);
        let wing = if seed.count_ones() % 2 == 0 { 1 } else { -1 };
        self.room(x - wing, 2, 1, 1, false);
        self.room(x + wing, 4, 1, 1, false);
        self.room(x - 2 * wing, 5, 0, 2, false);
        for stage in 0..5 {
            let z = 7 + stage * 6;
            let next = if stage == 4 {
                START
            } else {
                let dx = 2 + rng.roll(4);
                if x > 15 || (x > 10 && rng.roll(2) == 0) {
                    x - dx
                } else {
                    x + dx
                }
            };
            let change = z + 2 + rng.roll(2);
            let high = stage >= 2;
            self.room(x, z, 1 + rng.roll(2), 1, high);
            for k in z..=change {
                self.room(x, k, 0, 0, false)
            }
            for i in x.min(next)..=x.max(next) {
                self.room(i, change, 0, 0, false)
            }
            for k in change..=(z + 6).min(END) {
                self.room(next, k, 0, 0, false)
            }
            self.edit(x, z).item = 1 + stage as u8;
            let turn = if next < x {
                2
            } else if next > x {
                3
            } else {
                1
            };
            for k in z..change {
                self.mark(x, k, 1)
            }
            for i in x.min(next)..=x.max(next) {
                self.mark(i, change, turn)
            }
            for k in change..=(z + 6).min(END) {
                self.mark(next, k, 1)
            }
            self.edit(x, change).sign = turn;
            self.edit(next, change + 1).sign = 1;
            for direction in [-1, 1] {
                let mut i = x;
                let mut k = z;
                for j in 0..5 {
                    let len = 2 + rng.roll(5);
                    let dir = if j == 0 {
                        direction
                    } else {
                        rng.roll(2) * 2 - 1
                    };
                    for _ in 0..len {
                        if j % 2 == 0 {
                            i = (i + dir).clamp(1, W as i32 - 2)
                        } else {
                            k = (k + dir).clamp(6, END - 2)
                        }
                        self.room(i, k, 0, 0, false);
                    }
                    if j % 2 == 1 {
                        self.room(
                            i,
                            k,
                            1 + rng.roll(2),
                            1,
                            k >= 14 && high && rng.roll(2) == 1,
                        )
                    }
                }
            }
            x = next;
        }
        self.room(START, END - 1, 1, 1, false);
        self.edit(START, END).item = 6;
        for k in 1..=END {
            for i in 1..W as i32 - 1 {
                let c = self.edit(i, k);
                if c.lamp == 0 {
                    continue;
                }
                c.salt = rng.next() as u8;
                let roll = rng.roll(100);
                c.lamp = if c.item > 0 || c.sign != 0 {
                    2
                } else if roll < 36 {
                    2
                } else if roll < 51 {
                    3
                } else if roll < 63 {
                    4
                } else {
                    1
                };
                // Occasional extra apparitions off the marked route.
                if k >= 10 && c.sign == 0 && c.item == 0 && rng.roll(36) == 0 {
                    c.item = 1 + rng.roll(if k < 18 { 2 } else { 4 }) as u8;
                }
            }
        }
        for (dx, k, lamp) in [
            (0, 1, 1),
            (0, 2, 1),
            (-1, 2, 2),
            (0, 3, 2),
            (0, 4, 1),
            (1, 4, 4),
            (2, 4, 3),
            (-2, 4, 1),
            (0, 5, 3),
            (0, 6, 1),
        ] {
            self.edit(START + wing * dx, k).lamp = lamp;
        }
        self.edit(START - wing, 6).lamp = 2;
        // Let a starter trip within earshot on the initial approach.
        self.edit(START, 5).salt = 14;
        self.wayfinding();
    }

    fn clear(&self, x: f32, z: f32) -> bool {
        for dx in [-0.097, 0.097] {
            for dz in [-0.097, 0.097] {
                if self.at((x + dx) as i32, (z + dz) as i32).lamp == 0 {
                    return false;
                }
            }
        }
        let c = self.at(x as i32, z as i32);
        let dx = x - x as i32 as f32 - 0.5;
        let dz = z - z as i32 as f32 - 0.5;
        // The staircase and frames are intentionally permeable.
        !matches!(c.item, 1 | 2 | 5) || dx * dx + dz * dz > 0.049
    }

    pub fn update(&mut self, pad: u32, mix: &mut Mixer) {
        let keys = pad >> 16;
        let pressed = keys & !self.old_buttons;
        self.old_buttons = keys;
        let arrived = self.z > END as f32 + 0.74 && (self.x - START as f32 - 0.5).abs() < 0.25;
        if pressed & 0x1000 != 0 || arrived {
            let mut r = Rng(self.seed ^ self.tick.rotate_left(13));
            self.build(r.next(), if arrived { self.level + 1 } else { 0 });
            mix.ding();
        }
        self.tick = self.tick.wrapping_add(1);
        self.fade = self.fade.saturating_sub(1);
        self.title = self.title.saturating_sub(1);
        if pressed & 0x2000 != 0 {
            mix.ding()
        }
        if pressed & 0x4000 != 0 {
            self.torch = !self.torch;
            mix.click()
        }
        let axis = |v: i8| {
            if v.unsigned_abs() < 10 {
                0.
            } else {
                (v as f32 / 80.).clamp(-1., 1.)
            }
        };
        let key = |mask| if keys & mask != 0 { 1. } else { 0. };
        let f = (axis(pad as i8) + key(0x800) - key(0x400)).clamp(-1., 1.);
        let s = (key(0x111) - key(0x222)).clamp(-1., 1.);
        let sideways = if f.abs() + s.abs() > 1. { 0.707 } else { 1. };
        self.guiding = keys & 0x2000 != 0;
        let pace = if keys & 0x8000 != 0 { 0.022 } else { 0.0122 } * sideways;
        let turn = axis((pad >> 8) as i8);
        self.turn += (turn * 0.0059 - self.turn) * 0.26;
        if self.turn.abs() < 0.000001 {
            self.turn = 0.
        }
        self.yaw += self.turn;
        if self.yaw > 1. {
            self.yaw -= 1.
        } else if self.yaw < 0. {
            self.yaw += 1.
        }
        self.pitch += (key(8) - key(4)) * 2.6;
        if keys & 12 == 0 {
            self.pitch *= 0.88
        }
        if self.pitch.abs() < 0.001 {
            self.pitch = 0.
        }
        self.pitch = self.pitch.clamp(-79., 79.);
        self.speed += (f * pace - self.speed) * 0.21;
        self.side += (s * pace - self.side) * 0.21;
        if self.speed.abs() < 0.000001 {
            self.speed = 0.
        }
        if self.side.abs() < 0.000001 {
            self.side = 0.
        }
        let a = sin(self.yaw);
        let b = cos(self.yaw);
        let x = self.x + a * self.speed + b * self.side;
        let z = self.z + b * self.speed - a * self.side;
        let old = (self.x, self.z);
        if self.clear(x, self.z) {
            self.x = x
        }
        if self.clear(self.x, z) {
            self.z = z
        }
        let dx = (old.0 - self.x).abs();
        let dz = (old.1 - self.z).abs();
        let distance = dx.max(dz) + 0.38 * dx.min(dz);
        let walk = self.walk + distance * 1.95;
        if (walk * 2.) as i32 != (self.walk * 2.) as i32 {
            mix.step(walk >= 1.)
        }
        self.walk = if walk >= 1. { walk - 1. } else { walk };
        self.bob += (cos(walk * 2.) * distance * 0.74 - self.bob) * 0.24;
        if self.bob.abs() < 0.000001 {
            self.bob = 0.
        }
        if distance > 0.001 || turn != 0. {
            self.title = self.title.min(18)
        }
        for z in self.z as i32 - 1..=self.z as i32 + 1 {
            for x in self.x as i32 - 1..=self.x as i32 + 1 {
                let c = self.at(x, z);
                // The recording already contains a sequence of starter ticks.
                // Trigger once for the entire failure, including all four dips.
                if c.lamp == 3 && c.phase(self.tick) == 0 {
                    let dx = x as f32 + 0.5 - self.x;
                    let dz = z as f32 + 0.5 - self.z;
                    mix.starter(dx * b - dz * a, dx * dx + dz * dz);
                }
            }
        }
    }
}
