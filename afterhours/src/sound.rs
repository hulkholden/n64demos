//! AI streams the ambience, a pair of staggered room reflections and
//! one-shots. Buffer time, rather than renderer time, advances every voice.
use crate::{hw, world::Game, ASSETS};

const HUM: usize = 72000;
const SHOE: usize = 8400;
const SWITCH: usize = 960;
const WAVE: usize = HUM + 4 * SHOE + SWITCH;
include!("../target/starters.rs");

// 12 fractional bits allow gentle detuning without changing the AI rate.
#[derive(Default, Clone, Copy)]
struct Starter {
    pos: usize,
    end: usize,
    step: usize,
    gain: i32,
    pan: i32,
}

impl Starter {
    fn sample(&mut self, pcm: &[i16]) -> i32 {
        let i = self.pos >> 12;
        if i + 1 >= self.end {
            return 0;
        }
        let a = pcm[i] as i32;
        let b = pcm[i + 1] as i32;
        let f = (self.pos & 4095) as i32;
        self.pos += self.step;
        (a + (((b - a) * f) >> 12)) * self.gain >> 7
    }
}

pub struct Mixer {
    slot: u32,
    cursor: usize,
    vol: i32,
    heel: usize,
    take: usize,
    pan: i32,
    click: usize,
    starters: [Starter; 2],
    next_starter: usize,
    bell: i32,
    tone: i32,
    delay: [i16; 4096],
    tap: usize,
    static_level: i32,
    noise: u32,
}

impl Mixer {
    pub fn new() -> Self {
        Self {
            slot: 0,
            cursor: 0,
            vol: 0,
            heel: SHOE,
            take: 0,
            pan: 0,
            click: SWITCH,
            starters: [Starter::default(); 2],
            next_starter: 0,
            bell: 0,
            tone: 0,
            delay: [0; 4096],
            tap: 0,
            static_level: 0,
            noise: 8209,
        }
    }
    pub fn step(&mut self, left: bool) {
        self.heel = 0;
        self.take = (self.take + 1 + (self.cursor >> 10 & 1)) & 3;
        self.pan = if left { -32 } else { 32 };
    }
    pub fn click(&mut self) {
        self.click = 0;
    }

    pub fn starter(&mut self, right: f32, distance_sq: f32) {
        // Allow a neighbouring lamp to join in without cutting off a tail.
        let Some(voice) = self
            .starters
            .iter_mut()
            .find(|v| (v.pos >> 12) + 1 >= v.end)
        else {
            return;
        };
        let clip = &STARTERS[self.next_starter];
        self.next_starter ^= 1;
        let variation = (self.noise >> 16) as usize;
        *voice = Starter {
            pos: clip.start << 12,
            end: clip.end,
            step: 4016 + variation % 161,
            gain: ((120 + variation % 17) as f32 / (1. + 0.31 * distance_sq)) as i32,
            pan: (right * 58.).clamp(-90., 90.) as i32,
        };
    }

    pub fn ding(&mut self) {
        self.bell = 13000
    }

    pub fn stream(&mut self, g: &Game) {
        let here = g.at(g.x as i32, g.z as i32);
        let target = (here.light(g.tick) * 92.) as i32 + 59;
        let depth = ((g.z - crate::world::GALLERY as f32 + 4.) * 2.).clamp(0., 56.) as i32;
        let drone = depth + if (1..6).contains(&here.item) { 29 } else { 0 };
        let mut snow = 0;
        for z in g.z as i32 - 1..=g.z as i32 + 1 {
            for x in g.x as i32 - 1..=g.x as i32 + 1 {
                if g.at(x, z).item == 2 {
                    let dx = g.x - x as f32 - 0.5;
                    let dz = g.z - z as f32 - 0.5;
                    snow = snow.max(
                        ((1.7 - dx * dx - dz * dz) * if g.tick % 155 < 18 { 4. } else { 10. })
                            as i32,
                    );
                }
            }
        }
        // ASSETS is 16-byte aligned and the sample bank starts on a 4 KiB boundary.
        let pcm = unsafe {
            core::slice::from_raw_parts(
                ASSETS.0.as_ptr().add(BASE).cast::<i16>(),
                (ASSETS.0.len() - BASE) / 2,
            )
        };
        while hw::audio_available() {
            let block = hw::audio_block(self.slot);
            for (i, word) in block.iter_mut().enumerate() {
                if i % 8 == 0 {
                    self.vol += (target - self.vol).signum();
                    self.tone += (drone - self.tone).signum();
                    self.static_level += (snow - self.static_level).signum();
                    self.bell -= (self.bell + 1199) / 1200;
                }
                let n = self.cursor;
                let osc = |hz: usize| pcm[WAVE + ((n * hz * 1024 / 24000) & 1023)] as i32;
                let sub = (osc(41) + osc(43) + osc(83) / 2) * self.tone >> 11;
                let chime = (osc(784) + osc(1567) / 3) * self.bell >> 16;
                let room = pcm[n] as i32 * self.vol >> 7;
                let foot = if self.heel < SHOE {
                    let f = pcm[HUM + self.take * SHOE + self.heel] as i32;
                    self.heel += 1;
                    f
                } else {
                    0
                };
                let mut dry = foot + chime;
                let mut pan = foot * self.pan;
                if self.click < SWITCH {
                    dry += pcm[HUM + 4 * SHOE + self.click] as i32;
                    self.click += 1;
                }
                for voice in &mut self.starters {
                    let starter = voice.sample(pcm);
                    dry += starter;
                    pan += starter * voice.pan;
                }
                let pan = pan >> 7;
                let l = self.delay[(self.tap + 1731) & 4095] as i32;
                let r = self.delay[self.tap] as i32;
                self.delay[self.tap] = (dry + (l + r) / 5) as i16;
                self.tap = (self.tap + 1) & 4095;
                self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
                let hiss = ((self.noise as i32 >> 24) * self.static_level) >> 1;
                let sum = room + sub + dry + hiss;
                let sample = |x: i32| x.clamp(-32767, 32767) as u16 as u32;
                *word = (sample(sum - pan + l / 3) << 16) | sample(sum + pan + r / 3 + room / 16);
                self.cursor = if n + 1 == HUM { 0 } else { n + 1 };
            }
            hw::queue(self.slot);
            self.slot ^= 1;
        }
    }
}
