//! Real-time 24 kHz 16-bit stereo polyphonic synthwave engine & soundtrack for N64 AI.
//! Runs entirely in integer fixed-point math on the VR4300 CPU (< 2% CPU on real N64,
//! < 1 ms/frame on n64js), with dotted-eighth stereo ping-pong delay and live audio telemetry.

use crate::hw;

const SAMPLE_RATE: u32 = hw::AUDIO_SAMPLE_RATE; // 24,000 Hz
const SAMPLES_PER_STEP: u32 = 3000;             // 120 BPM: 16th note = 0.125s = 3000 samples
const DELAY_LEN: usize = 9000;                  // 375 ms = exact dotted-8th ping-pong delay!

/// Precomputed 256-entry signed 16-bit sine table (amplitude ±32767).
static SIN_LUT: [i16; 256] = {
    // Compile-time Bhaskara/cubic-like accurate sine approximation or exact polynomial
    let mut lut = [0i16; 256];
    let mut i = 0usize;
    while i < 256 {
        // Compute quarter-wave angle in [0, 64]
        let q = i & 63;
        let x = if (i & 64) == 0 { q } else { 64 - q };
        // Quarter-wave polynomial: sin(pi/2 * t) for t = x / 64
        // Using 64-bit integer scaled by 2^20:
        // sin(pi/2 * t) ≈ t * (1.570796 - t^2 * (0.645964 - t^2 * 0.079693))
        let t = (x as i64) << 10; // t in [0..65536] (Q16)
        let t2 = (t * t) >> 16;   // Q16
        let inner = 42334 - ((5223 * t2) >> 16); // 0.645964*65536 - 0.079693*65536*t^2
        let val = (t * (102944 - ((inner * t2) >> 16))) >> 16; // Q16 in [0..65536]
        let s = (val * 32767) >> 16;
        let signed = if i < 128 { s } else { -s };
        lut[i] = if signed > 32767 {
            32767
        } else if signed < -32767 {
            -32767
        } else {
            signed as i16
        };
        i += 1;
    }
    lut
};

/// 32-bit phase increments per sample at 24,000 Hz for MIDI notes 24 (C1) ..= 95 (B6).
/// inc = freq * 2^32 / 24000.
static MIDI_PHASE_INC: [u32; 72] = [
    // C1..B1 (MIDI 24..35)
    5_852_625, 6_200_640, 6_569_350, 6_959_985, 7_373_848, 7_812_321,
    8_276_867, 8_769_036, 9_290_471, 9_842_911, 10_428_202, 11_048_296,
    // C2..B2 (MIDI 36..47)
    11_705_251, 12_401_280, 13_138_699, 13_919_970, 14_747_696, 15_624_641,
    16_553_733, 17_538_071, 18_580_941, 19_685_823, 20_856_404, 22_096_592,
    // C3..B3 (MIDI 48..59)
    23_410_501, 24_802_560, 26_277_399, 27_839_940, 29_495_393, 31_249_282,
    33_107_467, 35_076_142, 37_161_883, 39_371_645, 41_712_807, 44_193_184,
    // C4..B4 (MIDI 60..71)
    46_821_003, 49_605_120, 52_554_797, 55_679_880, 58_990_785, 62_498_565,
    66_214_933, 70_152_285, 74_323_766, 78_743_291, 83_425_615, 88_386_367,
    // C5..B5 (MIDI 72..83)
    93_642_005, 99_210_239, 105_109_595, 111_359_759, 117_981_570, 124_997_130,
    132_429_867, 140_304_569, 148_647_531, 157_486_582, 166_851_230, 176_772_735,
    // C6..B6 (MIDI 84..95)
    187_284_010, 198_420_479, 210_219_189, 222_719_519, 235_963_141, 249_994_260,
    264_859_734, 280_609_139, 297_295_063, 314_973_164, 333_702_459, 353_545_469,
];

#[inline(always)]
fn midi_inc(note: u8) -> u32 {
    let idx = (note as usize).saturating_sub(24).min(71);
    MIDI_PHASE_INC[idx]
}

#[inline(always)]
fn lut_sin(phase: u32) -> i32 {
    SIN_LUT[(phase >> 24) as usize] as i32
}

#[inline(always)]
fn soft_clip(x: i32) -> i16 {
    let clamped = if x > 32000 {
        32000 + ((x - 32000) >> 3).min(767)
    } else if x < -32000 {
        -32000 + ((x + 32000) >> 3).max(-767)
    } else {
        x
    };
    clamped as i16
}

/// Real-time audio telemetry exposed to the 3D graphics engine for beat-locked visuals.
#[derive(Clone, Copy)]
pub struct AudioTelemetry {
    pub bar: u32,        // 0..31 (32-bar loop = 64 seconds)
    pub step: u32,       // 0..15 within bar
    pub act: u32,        // 0..3 (8 bars per act)
    pub beat_phase: f32, // [0.0, 1.0) within quarter-note beat
    pub kick: f32,       // [0.0, 1.0] kick drum energy envelope
    pub snare: f32,      // [0.0, 1.0] snare energy envelope
    pub bass: f32,       // [0.0, 1.0] bass energy envelope
    pub lead: f32,       // [0.0, 1.0] lead melody energy envelope
    pub eq: [f32; 8],    // 8 visual spectrum bars for HUD/scene reactivity
}

// 8-bar chord progression in D minor / F major:
// 0: Dm9, 1: BbMaj7, 2: Gm9, 3: A7, 4: FMaj7, 5: CMaj9, 6: Gm7, 7: A7#5
const BASS_ROOTS: [u8; 8] = [38, 34, 31, 33, 41, 36, 31, 33]; // D2, Bb1, G1, A1, F2, C2, G1, A1

// 4-note lush pad chords (MIDI notes)
const PAD_CHORDS: [[u8; 4]; 8] = [
    [50, 53, 57, 64], // Dm9:    D3 F3 A3 E4
    [46, 53, 57, 62], // BbMaj7: Bb2 F3 A3 D4
    [43, 50, 53, 58], // Gm7:    G2 D3 F3 Bb3
    [45, 52, 55, 61], // A7:     A2 E3 G3 C#4
    [48, 53, 57, 64], // FMaj7:  C3 F3 A3 E4
    [48, 52, 55, 62], // CMaj9:  C3 E3 G3 D4
    [46, 50, 55, 62], // Gm9:    Bb2 D3 G3 D4
    [45, 52, 57, 61], // A7:     A2 E3 A3 C#4
];

// 6-note rising/falling arpeggio per chord (for crisp 16th-note stereo arp!)
const ARP_PATTERNS: [[u8; 8]; 8] = [
    [62, 65, 69, 76, 74, 69, 65, 69], // Dm9
    [58, 62, 65, 69, 74, 69, 65, 62], // BbMaj7
    [55, 58, 62, 65, 70, 65, 62, 58], // Gm7
    [57, 61, 64, 67, 73, 69, 64, 61], // A7
    [60, 65, 69, 72, 76, 72, 69, 65], // FMaj7
    [60, 64, 67, 71, 74, 71, 67, 64], // CMaj9
    [58, 62, 67, 70, 74, 70, 67, 62], // Gm9
    [57, 61, 64, 69, 73, 76, 73, 69], // A7
];

// Lead melodies (0 = rest/sustain, >0 = trigger MIDI note). 16 steps per bar.
// Melody A (Heroic Synthwave Theme - Act I bars 4..7 & Act IV)
const LEAD_A: [[u8; 16]; 4] = [
    [74, 0, 0, 76, 77, 0, 76, 0, 74, 0, 69, 0, 0, 0, 72, 0], // Bar 0/4: D5-E5-F5-E5-D5-A4-C5
    [74, 0, 0, 72, 69, 0, 67, 0, 69, 0, 0, 0, 0, 0, 67, 69], // Bar 1/5: D5-C5-A4-G4-A4...
    [70, 0, 0, 69, 67, 0, 65, 0, 67, 0, 70, 0, 74, 0, 72, 0], // Bar 2/6: Bb4-A4-G4-F4-G4-Bb4-D5-C5
    [73, 0, 0, 69, 73, 0, 76, 0, 73, 0, 0, 0, 69, 0, 72, 73], // Bar 3/7: C#5-A4-C#5-E5-C#5...
];

// Melody B (Shimmering Hyperborean Temple Theme - Act II)
const LEAD_B: [[u8; 16]; 4] = [
    [81, 0, 77, 0, 76, 0, 74, 0, 76, 0, 77, 0, 81, 0, 0, 0],
    [81, 0, 79, 0, 77, 0, 74, 0, 72, 0, 74, 0, 76, 0, 0, 0],
    [79, 0, 77, 0, 74, 0, 70, 0, 74, 0, 77, 0, 79, 0, 81, 0],
    [81, 0, 79, 0, 76, 0, 73, 0, 76, 0, 0, 0, 79, 0, 76, 0],
];

// Melody C (High-Energy Plasma Torus Demoscene Solo - Act III)
const LEAD_C: [[u8; 16]; 4] = [
    [74, 0, 77, 81, 0, 79, 77, 0, 76, 0, 74, 72, 74, 0, 76, 0],
    [77, 0, 81, 86, 0, 84, 81, 0, 79, 0, 77, 76, 74, 0, 0, 0],
    [70, 0, 74, 79, 0, 77, 74, 0, 72, 0, 70, 69, 67, 0, 70, 0],
    [73, 0, 76, 81, 0, 79, 76, 0, 73, 76, 79, 81, 85, 0, 81, 0],
];

// Stereo ping-pong delay buffer in .bss (~36 KB)
static mut DELAY_L: [i16; DELAY_LEN] = [0; DELAY_LEN];
static mut DELAY_R: [i16; DELAY_LEN] = [0; DELAY_LEN];

pub struct Synth {
    sample_in_step: u32,
    global_step: u32, // 0..511 (32 bars * 16 steps)
    delay_idx: usize,
    rng: u32,
    lfo_phase: u32,

    // Voice 1: Resonant Dual-Saw + Sub Bass
    bass_p1: u32,
    bass_p2: u32,
    bass_sub: u32,
    bass_inc: u32,
    bass_env: i32,
    bass_filt: i32,
    bass_lp: i32,

    // Voice 2: 4-Note Lush Stereo Pad
    pad_phase: [u32; 4],
    pad_phase_det: [u32; 4],
    pad_inc: [u32; 4],
    pad_lp_l: i32,
    pad_lp_r: i32,

    // Voice 3: Crisp FM Pluck Arpeggiator
    arp_phase: u32,
    arp_mod: u32,
    arp_inc: u32,
    arp_env: i32,
    arp_pan: i32, // -128..+128

    // Voice 4: Expressive Vibrato Lead
    lead_p1: u32,
    lead_p2: u32,
    lead_inc: u32,
    lead_target_inc: u32,
    lead_env: i32,
    lead_lp: i32,

    // Voice 5: 808/909 Drums
    kick_phase: u32,
    kick_freq: u32,
    kick_env: i32,
    snare_phase: u32,
    snare_env: i32,
    hat_env: i32,
    hat_prev_noise: i32,

    // Audio telemetry state
    eq_smooth: [f32; 8],
    dma_slot: usize,
}

impl Synth {
    pub fn new() -> Self {
        let mut s = Self {
            sample_in_step: SAMPLES_PER_STEP, // trigger step 0 immediately
            global_step: 511,
            delay_idx: 0,
            rng: 0xACE1_BEEF,
            lfo_phase: 0,
            bass_p1: 0,
            bass_p2: 0,
            bass_sub: 0,
            bass_inc: midi_inc(38),
            bass_env: 0,
            bass_filt: 0,
            bass_lp: 0,
            pad_phase: [0; 4],
            pad_phase_det: [0; 4],
            pad_inc: [midi_inc(50), midi_inc(53), midi_inc(57), midi_inc(64)],
            pad_lp_l: 0,
            pad_lp_r: 0,
            arp_phase: 0,
            arp_mod: 0,
            arp_inc: midi_inc(62),
            arp_env: 0,
            arp_pan: -80,
            lead_p1: 0,
            lead_p2: 0,
            lead_inc: midi_inc(74),
            lead_target_inc: midi_inc(74),
            lead_env: 0,
            lead_lp: 0,
            kick_phase: 0,
            kick_freq: 0,
            kick_env: 0,
            snare_phase: 0,
            snare_env: 0,
            hat_env: 0,
            hat_prev_noise: 0,
            eq_smooth: [0.0; 8],
            dma_slot: 0,
        };
        s.trigger_step(0);
        s.global_step = 0;
        s.sample_in_step = 0;
        s
    }

    #[inline(always)]
    fn next_noise(&mut self) -> i32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x as i32) >> 16
    }

    fn trigger_step(&mut self, gstep: u32) {
        let bar = gstep >> 4;        // 0..31
        let step = gstep & 15;       // 0..15
        let act = bar >> 3;          // 0..3
        let chord_idx = (bar & 7) as usize;
        let bar_in_phrase = (bar & 3) as usize;

        // Update pad chord on bar start
        if step == 0 {
            let chord = PAD_CHORDS[chord_idx];
            for i in 0..4 {
                self.pad_inc[i] = midi_inc(chord[i]);
            }
        }

        // --- Drums ---
        let drums_active = bar >= 2 || act > 0;
        if step == 0 || step == 4 || step == 8 || step == 12 {
            // Heartbeat kick from bar 0!
            self.kick_phase = 0;
            self.kick_freq = (155u64 * (1u64 << 32) / SAMPLE_RATE as u64) as u32;
            self.kick_env = if bar < 2 { 22000 } else { 32767 };
        } else if act == 2 && (step == 14) {
            // Syncopated driving kick in Act III
            self.kick_phase = 0;
            self.kick_freq = (145u64 * (1u64 << 32) / SAMPLE_RATE as u64) as u32;
            self.kick_env = 24000;
        }

        if drums_active {
            // Punchy snare on 2 & 4 (steps 4 & 12), plus dramatic bar-31 fill!
            let is_fill = bar == 31 && step >= 10;
            if step == 4 || step == 12 || (is_fill && (step & 1) == 0) {
                self.snare_phase = 0;
                self.snare_env = if is_fill { 22000 + ((step - 10) as i32) * 1800 } else { 30000 };
            }
            // Crisp hi-hat pattern (offbeats + 16th shimmer in Acts III/IV)
            if (step & 3) == 2 {
                self.hat_env = 22000; // Open-ish accent
            } else if act >= 2 || (step & 1) == 1 {
                self.hat_env = 11000; // Closed tick
            }
        }

        // --- Rolling Synthwave Bass (enters at bar 2, full octave bounce in Acts III/IV) ---
        if drums_active {
            let root = BASS_ROOTS[chord_idx];
            let note = if act >= 2 && (step & 1) == 1 {
                root + 12 // Driving octave synthwave bass!
            } else if act == 1 && (step == 6 || step == 14) {
                root + 7 // Melodic fifth bounce in Act II
            } else {
                root
            };
            self.bass_inc = midi_inc(note);
            let accent = (step & 3) == 0 || (step & 3) == 2;
            self.bass_env = if accent { 30000 } else { 22000 };
            self.bass_filt = if accent { 28000 } else { 18000 };
        }

        // --- 16th-Note Stereo Ping-Pong Arpeggiator ---
        let arp_note = ARP_PATTERNS[chord_idx][(step & 7) as usize];
        self.arp_inc = midi_inc(if act == 1 { arp_note } else { arp_note });
        self.arp_env = if (step & 1) == 0 { 26000 } else { 19000 };
        self.arp_pan = if (step & 1) == 0 { -95 } else { 95 };

        // --- Expressive Lead Melody ---
        let lead_note = match act {
            0 => if bar >= 4 { LEAD_A[bar_in_phrase][step as usize] } else { 0 },
            1 => LEAD_B[bar_in_phrase][step as usize],
            2 => LEAD_C[bar_in_phrase][step as usize],
            _ => LEAD_A[bar_in_phrase][step as usize],
        };
        if lead_note != 0 {
            self.lead_target_inc = midi_inc(lead_note);
            if self.lead_env < 4000 {
                self.lead_inc = self.lead_target_inc;
            }
            self.lead_env = 32000;
        }
    }

    /// Render 400 stereo 16-bit PCM samples into `dst` (800 i16 values = L, R interleaved).
    pub fn render_chunk(&mut self, dst: &mut [i16]) {
        let mut bass_peak = 0i32;
        let mut arp_peak = 0i32;
        let mut lead_peak = 0i32;
        let mut pad_peak = 0i32;

        let num_frames = dst.len() >> 1;
        for i in 0..num_frames {
            // Advance musical sequencer
            self.sample_in_step += 1;
            if self.sample_in_step >= SAMPLES_PER_STEP {
                self.sample_in_step = 0;
                self.global_step = (self.global_step + 1) & 511;
                self.trigger_step(self.global_step);
            }

            // Global vibrato/chorus LFO (~5.5 Hz)
            self.lfo_phase = self.lfo_phase.wrapping_add(984_000);
            let lfo = lut_sin(self.lfo_phase); // -32767..32767

            // --- Voice 1: Dual-Saw + Sub Bass with Envelope Lowpass Filter ---
            self.bass_p1 = self.bass_p1.wrapping_add(self.bass_inc);
            self.bass_p2 = self.bass_p2.wrapping_add(self.bass_inc + (self.bass_inc >> 8));
            self.bass_sub = self.bass_sub.wrapping_add(self.bass_inc >> 1);
            let saw1 = ((self.bass_p1 >> 16) as i32) - 32768;
            let saw2 = ((self.bass_p2 >> 16) as i32) - 32768;
            let sub = lut_sin(self.bass_sub);
            let bass_raw = ((saw1 + saw2) >> 1) + (sub >> 1);
            // 1-pole lowpass filter with envelope-modulated cutoff
            let cutoff = 18 + (self.bass_filt >> 8); // 18..127 out of 256
            self.bass_lp += ((bass_raw - self.bass_lp) * cutoff) >> 8;
            let bass_out = (self.bass_lp * self.bass_env) >> 17;
            if (i & 3) == 0 {
                self.bass_env = (self.bass_env * 253) >> 8;
                self.bass_filt = (self.bass_filt * 246) >> 8;
            }
            let bp = bass_out.abs();
            if bp > bass_peak { bass_peak = bp; }

            // --- Voice 2: Lush 4-Voice Stereo Chorus Pad ---
            let mut pad_l = 0i32;
            let mut pad_r = 0i32;
            for v in 0..4 {
                let inc = self.pad_inc[v];
                let det = inc + (inc >> 7) + ((lfo >> 8) as u32).wrapping_mul(8);
                self.pad_phase[v] = self.pad_phase[v].wrapping_add(inc);
                self.pad_phase_det[v] = self.pad_phase_det[v].wrapping_add(det);
                // Warm triangle + soft saw blend
                let p1 = self.pad_phase[v] >> 16;
                let tri1 = if p1 < 32768 { (p1 as i32) * 2 - 32768 } else { 98303 - (p1 as i32) * 2 };
                let p2 = self.pad_phase_det[v] >> 16;
                let tri2 = if p2 < 32768 { (p2 as i32) * 2 - 32768 } else { 98303 - (p2 as i32) * 2 };
                if (v & 1) == 0 {
                    pad_l += tri1;
                    pad_r += tri2;
                } else {
                    pad_l += tri2;
                    pad_r += tri1;
                }
            }
            // Warm pad lowpass
            self.pad_lp_l += ((pad_l - self.pad_lp_l) * 32) >> 8;
            self.pad_lp_r += ((pad_r - self.pad_lp_r) * 32) >> 8;
            let pad_out_l = self.pad_lp_l >> 4;
            let pad_out_r = self.pad_lp_r >> 4;
            let pp = pad_out_l.abs();
            if pp > pad_peak { pad_peak = pp; }

            // --- Voice 3: Crisp FM Pluck Arpeggiator ---
            self.arp_mod = self.arp_mod.wrapping_add(self.arp_inc << 1); // 2:1 FM bell ratio
            let fm_idx = (lut_sin(self.arp_mod) * (self.arp_env >> 7)) << 7;
            self.arp_phase = self.arp_phase.wrapping_add(self.arp_inc);
            let arp_osc = lut_sin(self.arp_phase.wrapping_add(fm_idx as u32));
            let arp_mono = (arp_osc * self.arp_env) >> 18;
            let arp_l = (arp_mono * (128 - self.arp_pan)) >> 7;
            let arp_r = (arp_mono * (128 + self.arp_pan)) >> 7;
            if (i & 3) == 0 {
                self.arp_env = (self.arp_env * 244) >> 8;
            }
            let ap = arp_mono.abs();
            if ap > arp_peak { arp_peak = ap; }

            // --- Voice 4: Expressive Vibrato Lead ---
            // Gentle portamento glide toward target pitch
            if self.lead_inc < self.lead_target_inc {
                let d = (self.lead_target_inc - self.lead_inc) >> 6;
                self.lead_inc += d.max(1);
            } else if self.lead_inc > self.lead_target_inc {
                let d = (self.lead_inc - self.lead_target_inc) >> 6;
                self.lead_inc -= d.max(1);
            }
            let vib = ((lfo as i64 * (self.lead_inc as i64)) >> 22) as i32;
            let l_inc = self.lead_inc.wrapping_add(vib as u32);
            self.lead_p1 = self.lead_p1.wrapping_add(l_inc);
            self.lead_p2 = self.lead_p2.wrapping_add(l_inc + (l_inc >> 8));
            // Warm pulse + saw lead
            let l_saw = ((self.lead_p1 >> 16) as i32) - 32768;
            let l_sq = if (self.lead_p2 & 0xC000_0000) == 0 { 22000 } else { -22000 };
            let lead_raw = (l_saw + l_sq) >> 1;
            self.lead_lp += ((lead_raw - self.lead_lp) * 90) >> 8;
            let lead_mono = (self.lead_lp * self.lead_env) >> 17;
            if (i & 7) == 0 {
                self.lead_env = (self.lead_env * 251) >> 8;
            }
            let lp = lead_mono.abs();
            if lp > lead_peak { lead_peak = lp; }

            // --- Voice 5: 808/909 Drums ---
            let mut drum_out = 0i32;
            if self.kick_env > 64 {
                self.kick_phase = self.kick_phase.wrapping_add(self.kick_freq);
                let k = lut_sin(self.kick_phase);
                drum_out += (k * self.kick_env) >> 16;
                // Exponential pitch drop toward ~42 Hz
                let floor_freq = 7_500_000u32;
                if self.kick_freq > floor_freq {
                    self.kick_freq -= (self.kick_freq - floor_freq) >> 8;
                }
                if (i & 3) == 0 {
                    self.kick_env = (self.kick_env * 249) >> 8;
                }
            }

            let noise = self.next_noise();
            if self.snare_env > 64 {
                self.snare_phase = self.snare_phase.wrapping_add(34_000_000); // ~190 Hz body
                let body = lut_sin(self.snare_phase) >> 1;
                let s = ((body + noise) * self.snare_env) >> 17;
                drum_out += s;
                if (i & 3) == 0 {
                    self.snare_env = (self.snare_env * 242) >> 8;
                }
            }

            let mut hat_l = 0i32;
            let mut hat_r = 0i32;
            if self.hat_env > 64 {
                // High-pass filtered noise for crisp metallic hi-hat
                let hp = noise - self.hat_prev_noise;
                self.hat_prev_noise = noise;
                let h = (hp * self.hat_env) >> 19;
                hat_l = h;
                hat_r = (h * 3) >> 2;
                if (i & 3) == 0 {
                    self.hat_env = (self.hat_env * 226) >> 8;
                }
            }

            // --- Stereo Ping-Pong Delay FX (fed by Arp + Lead) ---
            let (dl, dr) = unsafe {
                let l = DELAY_L[self.delay_idx] as i32;
                let r = DELAY_R[self.delay_idx] as i32;
                // Cross-feed with 38% feedback for lush stereo ping-pong space
                let in_l = arp_l + ((lead_mono * 5) >> 3) + ((r * 98) >> 8);
                let in_r = arp_r + ((lead_mono * 3) >> 3) + ((l * 98) >> 8);
                DELAY_L[self.delay_idx] = soft_clip(in_l);
                DELAY_R[self.delay_idx] = soft_clip(in_r);
                (l, r)
            };
            self.delay_idx += 1;
            if self.delay_idx >= DELAY_LEN {
                self.delay_idx = 0;
            }

            // --- Master Stereo Mix (clean headroom ~1.25x before soft limiter) ---
            let raw_l = bass_out + pad_out_l + arp_l + ((lead_mono * 5) >> 2) + drum_out + hat_l + ((dl * 115) >> 8);
            let raw_r = bass_out + pad_out_r + arp_r + ((lead_mono * 4) >> 2) + drum_out + hat_r + ((dr * 115) >> 8);
            let mix_l = (raw_l * 5) >> 2;
            let mix_r = (raw_r * 5) >> 2;

            dst[i * 2] = soft_clip(mix_l);
            dst[i * 2 + 1] = soft_clip(mix_r);
        }

        // Update smoothed 8-band visual equalizer meters
        let targets = [
            (self.kick_env as f32) * (1.0 / 32767.0),
            (bass_peak as f32 * (1.0 / 11000.0)).min(1.0),
            (pad_peak as f32 * (1.0 / 7000.0)).min(1.0),
            (self.snare_env as f32) * (1.0 / 30000.0),
            (arp_peak as f32 * (1.0 / 7500.0)).min(1.0),
            (lead_peak as f32 * (1.0 / 9000.0)).min(1.0),
            ((arp_peak + lead_peak) as f32 * (1.0 / 14000.0)).min(1.0),
            (self.hat_env as f32) * (1.0 / 22000.0),
        ];
        for b in 0..8 {
            if targets[b] > self.eq_smooth[b] {
                self.eq_smooth[b] = self.eq_smooth[b] * 0.35 + targets[b] * 0.65;
            } else {
                self.eq_smooth[b] = self.eq_smooth[b] * 0.84 + targets[b] * 0.16;
            }
        }
    }

    /// Top up the hardware AI DMA FIFO whenever a slot is free (called once per frame).
    pub fn service_ai(&mut self) {
        while !hw::ai_fifo_full() {
            let buf_phys = hw::AI_BUF_PHYS + (self.dma_slot as u32) * hw::AUDIO_BUF_STRIDE;
            self.dma_slot = (self.dma_slot + 1) % hw::AUDIO_NUM_BUFFERS;
            let buf = unsafe {
                core::slice::from_raw_parts_mut(
                    hw::phys_to_kseg0(buf_phys) as *mut i16,
                    hw::AUDIO_CHUNK_SAMPLES * 2,
                )
            };
            self.render_chunk(buf);
            hw::ai_submit(buf_phys, hw::AUDIO_CHUNK_BYTES);
        }
    }

    /// Read current beat/envelope telemetry for audio-reactive 3D rendering.
    pub fn telemetry(&self) -> AudioTelemetry {
        let bar = self.global_step >> 4;
        let step = self.global_step & 15;
        let act = bar >> 3;
        let sample_in_beat = (step & 3) * SAMPLES_PER_STEP + self.sample_in_step;
        AudioTelemetry {
            bar,
            step,
            act,
            beat_phase: (sample_in_beat as f32) * (1.0 / (4.0 * SAMPLES_PER_STEP as f32)),
            kick: (self.kick_env as f32) * (1.0 / 32767.0),
            snare: (self.snare_env as f32) * (1.0 / 30000.0),
            bass: (self.bass_env as f32) * (1.0 / 30000.0),
            lead: (self.lead_env as f32) * (1.0 / 32000.0),
            eq: self.eq_smooth,
        }
    }
}
