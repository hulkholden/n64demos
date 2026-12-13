//! One map unit is a 3.2 m ceiling bay. Positive Z goes into the building.
use crate::{cos, sin, sound::Mixer};
pub const W: usize = 35;
pub const START: i32 = W as i32 / 2;
pub const GALLERY: i32 = 75;
pub const END: i32 = GALLERY + 29;
pub const H: usize = END as usize + 3;
pub const OFFICE: u8 = 7;

const CHANGE: u8 = 1;
const VANISH: u8 = 2;
pub const ALTERED: u8 = 3;

#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Cell {
    pub lamp: u8, // 0 solid, 1 unlit, 2 working, 3 failing, 4 dark fixture
    pub item: u8,
    pub high: bool,
    pub sign: u8,
    pub salt: u8,
    pub facing: i8, // 0 looks towards -Z, +/-1 faces down a lateral corridor
    pub memory: u8,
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
    focus: usize,
    attention: u8,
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
            focus: 0,
            attention: 0,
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

    // A labelled route runs the length of the floor. Furniture occupies
    // the blind extensions of the corners, leaving the turning space clear.
    fn bend(&mut self, x: i32, z: i32, next: i32, turn: i32, end: i32) {
        let dir = if next < x { 2 } else { 3 };
        for k in z..turn {
            self.room(x, k, 0, 0, false);
            self.mark(x, k, 1);
        }
        for i in x.min(next)..=x.max(next) {
            self.room(i, turn, 0, 0, false);
            self.mark(i, turn, dir);
        }
        for k in turn..=end {
            self.room(next, k, 0, 0, false);
            self.mark(next, k, 1);
        }
        if x != next {
            self.edit(x, turn).sign = dir;
            let corner = self.edit(next, turn);
            corner.sign = if next > x { 2 } else { 3 };
            corner.facing = if next > x { -1 } else { 1 };
        }
    }

    fn place(&mut self, x: i32, z: i32, facing: i8, item: u8, memory: u8) {
        let c = self.edit(x, z);
        c.lamp = 2;
        c.item = OFFICE + item;
        c.facing = facing;
        c.memory = memory;
    }

    fn offices(&mut self, rng: &mut Rng) -> (i32, i32) {
        // Shuffle without replacement. Office supplies first, increasingly
        // incongruous (but still physical) objects towards the far end.
        let mut items = core::array::from_fn::<_, 20, _>(|i| i as u8);
        for i in 0..20 {
            let limit = if i < 7 { 10 } else { 20 };
            items.swap(i, i + rng.roll((limit - i) as u32) as usize);
        }
        let mut x = START;
        let mut z = 1;
        for stage in 0..10 {
            let step = 4 + rng.roll(6);
            let d = if x + step > 26 || (x - step >= 8 && rng.roll(2) == 0) {
                -1
            } else {
                1
            };
            let next = x + d * step;
            let turn = 6 + stage * 7 + rng.roll(2);
            self.bend(x, z, next, turn, turn + 1);

            // A spur leading away from the exit sign. It can double back
            // and meet the approach again, or become a deep cul-de-sac.
            let side = x - d * (3 + rng.roll(4));
            let back = turn - 3 - rng.roll(2);
            for i in x.min(side)..=x.max(side) {
                self.room(i, turn, 0, 0, false);
            }
            for k in back..turn {
                self.room(side, k, 0, 0, false);
            }
            let join = if stage == 0 || rng.roll(3) != 0 {
                x
            } else {
                x - 2 * d
            };
            for i in side.min(join)..=side.max(join) {
                self.room(i, back, 0, 0, false);
            }
            // Some crossroads have a second, dark service passage.
            if step >= 6 {
                let shaft = x + d * (2 + rng.roll((step - 3) as u32));
                for k in turn - 3..turn {
                    self.room(shaft, k, 0, 0, false);
                }
                for j in 1..=rng.roll(3) {
                    self.room(shaft + d * j, turn - 3, 0, 0, false);
                }
            }
            // A few wider landings break up the single-bay corridors.
            if stage % 3 == 1 {
                self.room(next + d, turn + 1, 0, 1, false);
            }
            let memory = match stage {
                0 => 0,
                1 | 3 | 6 | 9 => CHANGE,
                5 | 8 => VANISH,
                _ => 0,
            };
            let a = items[stage as usize * 2];
            let b = items[stage as usize * 2 + 1];
            let extra = rng.roll(3);
            for j in 1..=extra + 1 {
                self.room(next + d * j, turn, 0, 0, false);
            }
            if stage == 0 || rng.roll(3) != 0 {
                self.place(x, turn + 1, 0, a, memory);
            } else {
                // Face the player from the far end of the wrong turn.
                self.place(side - d, turn, d as i8, a, memory);
            }
            let effect = if stage == 0 {
                0
            } else if stage % 4 == 0 {
                VANISH
            } else {
                CHANGE
            };
            self.place(next + d * (extra + 1), turn, -(d as i8), b, effect);
            x = next;
            z = turn + 1;
        }
        (x, z)
    }

    fn galleries(&mut self, rng: &mut Rng, mut x: i32, approach: i32) {
        for k in approach..GALLERY {
            self.room(x, k, 0, 0, false);
            self.mark(x, k, 1);
        }
        for stage in 0..5 {
            let z = GALLERY + stage * 6;
            let next = if stage == 4 {
                START
            } else {
                let dx = 3 + rng.roll(4);
                if x > 21 || (x > 12 && rng.roll(2) == 0) {
                    x - dx
                } else {
                    x + dx
                }
            };
            self.bend(x, z, next, z + 3, (z + 6).min(END));
            self.room(x, z, 1 + rng.roll(2), 1, stage >= 2);
            self.edit(x, z).item = 1 + stage as u8;
            let s = if next > x { -1 } else { 1 };
            let side = (x + s * (4 + rng.roll(4))).clamp(1, W as i32 - 2);
            for i in side.min(x)..=side.max(x) {
                self.room(i, z, 0, 0, false);
            }
            for k in z - 2..=z + 2 {
                self.room(side, k, 0, 0, false);
            }
            x = next;
        }
        self.room(START, END - 1, 1, 1, false);
        self.edit(START, END).item = 6;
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
        self.guiding = false;
        self.cells.fill(Cell::default());
        self.guide.fill(0);
        self.focus = 0;
        self.attention = 0;
        let mut rng = Rng(seed);
        let (x, approach) = self.offices(&mut rng);
        self.galleries(&mut rng, x, approach);
        for (i, c) in self.cells.iter_mut().enumerate() {
            if c.lamp == 0 {
                continue;
            }
            let z = (i / W) as i32;
            c.salt = rng.next() as u8;
            let roll = rng.roll(100);
            let (lit, faulty) = if z < GALLERY { (52, 61) } else { (36, 51) };
            c.lamp = if c.item != 0 || c.sign != 0 || roll < lit {
                2
            } else if roll < faulty {
                3
            } else if roll < 69 {
                4
            } else {
                1
            };
        }
        // The opening run always has working tubes and one faulty starter.
        for (k, lamp) in [(1, 2), (2, 1), (3, 2), (4, 2), (5, 3)] {
            self.edit(START, k).lamp = lamp;
        }
        self.edit(START, 5).salt = 14;
        self.wayfinding();
    }

    // Only arm a prop after looking at it for a quarter second. Wait until
    // the entire footprint is outside the view, including when turning in place.
    fn observe(&mut self, s: f32, c: f32) {
        if self.attention >= 15 {
            let i = self.focus;
            let x = (i % W) as f32 + 0.5 - self.x;
            let z = (i / W) as f32 + 0.5 - self.z;
            let item = &mut self.cells[i];
            let (w, d) = item.footprint();
            let along = x * s + z * c;
            let far = along + w * s.abs() + d * c.abs();
            let near_side = (x * c - z * s).abs() - w * c.abs() - d * s.abs();
            if far < 0. || (along < 0.04 && near_side > far) {
                if item.memory == VANISH {
                    item.item = 0;
                }
                item.memory = ALTERED;
                self.attention = 0;
            } else if x * x + z * z > 25. {
                self.attention = 0;
            }
            return;
        }
        for k in self.z as i32 - 3..=self.z as i32 + 3 {
            for i in self.x as i32 - 3..=self.x as i32 + 3 {
                if !matches!(self.at(i, k).memory, CHANGE | VANISH) {
                    continue;
                }
                let x = i as f32 + 0.5 - self.x;
                let z = k as f32 + 0.5 - self.z;
                let d = x * s + z * c;
                if d < 0.28 || d > 2.7 || (x * c - z * s).abs() > d * 0.46 {
                    continue;
                }
                if (1..24).any(|n| {
                    let f = n as f32 / 24.;
                    self.at((self.x + x * f) as i32, (self.z + z * f) as i32)
                        .lamp
                        == 0
                }) {
                    continue;
                }
                let idx = k as usize * W + i as usize;
                self.attention = if self.focus == idx {
                    self.attention + 1
                } else {
                    1
                };
                self.focus = idx;
                return;
            }
        }
        self.attention = 0;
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
        if c.item >= OFFICE {
            let (w, d) = c.footprint();
            return dx.abs() > w + 0.083 || dz.abs() > d + 0.083;
        }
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
        self.observe(a, b);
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
