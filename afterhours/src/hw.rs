//! NTSC video, RDP, SI and AI. All DMA storage is accessed uncached (KSEG1).
use core::arch::asm;
const VI: u32 = 0xa4400000;
const MI: u32 = 0xa4300000;
const DP: u32 = 0xa4100000;
const SI: u32 = 0xa4800000;
const AI: u32 = 0xa4500000;
const JOY: u32 = 0xa01a0000;

pub const LIST: u32 = 0x100000;
pub const Z: u32 = 0x280000;
pub const FRAMES: [u32; 2] = [0x200000, 0x240000];
pub const BLOCK: usize = 1000;

#[inline]
fn read(p: u32) -> u32 {
    unsafe { (p as i32 as *const u32).read_volatile() }
}
#[inline]
fn write(p: u32, v: u32) {
    unsafe { (p as i32 as *mut u32).write_volatile(v) }
}

pub fn init() {
    unsafe {
        asm!("ctc1 $8, $31", in("$8") 0x01000000u32);
    }
    write(DP + 12, 0x15);
    write(MI, 0x800);
    for (i, x) in [
        0,
        FRAMES[0],
        320,
        2,
        0,
        0x03e52239,
        525,
        0xc15,
        0x0c150c15,
        (108 << 16) | 748,
        (34 << 16) | 514,
        0xe0204,
        512,
        1024,
    ]
    .into_iter()
    .enumerate()
    {
        write(VI + i as u32 * 4, x)
    }
    write(VI, 0x3202);
    write(AI + 16, 2027);
    write(AI + 20, 15);
    write(AI + 8, 1);
}

pub fn present(frame: u32, end: u32) {
    unsafe { asm!("sync") };
    write(DP, LIST);
    write(DP + 4, end);
    while read(MI + 8) & 32 == 0 {}
    write(MI, 0x800);
    write(VI + 16, 0);
    while read(MI + 8) & 8 == 0 {}
    write(VI + 4, frame);
}

fn transfer(reg: u32) {
    write(SI, JOY & 0xffffff);
    write(SI + reg, 0x1fc007c0);
    while read(SI + 24) & 3 != 0 {}
    write(SI + 24, 0);
}

fn packet(words: [u32; 5]) {
    for i in 0..16 {
        write(
            JOY + 4 * i,
            if i == 15 {
                1
            } else {
                words.get(i as usize).copied().unwrap_or(0)
            },
        )
    }
    transfer(16);
    transfer(4);
}

pub fn seed() -> u32 {
    // Skip four pads, read cartridge clock block 2 (BCD date + time).
    packet([0, 0x02090702, 0, 0, 0x00fe0000]);
    let seed = read(JOY + 8) ^ read(JOY + 12).rotate_left(13);
    // Configure the pad read once. Subsequent RD64B requests poll it afresh.
    packet([0xff010401, 0, 0xfe000000, 0, 0]);
    seed ^ 0x313bb15d
}

pub fn pad() -> u32 {
    transfer(4);
    if read(JOY) & 0xc000 != 0 {
        0
    } else {
        read(JOY + 4)
    }
}

pub fn audio_available() -> bool {
    read(AI + 12) & 0x80000000 == 0
}
pub fn audio_block(slot: u32) -> &'static mut [u32; BLOCK] {
    unsafe { &mut *((0xa0180000u32 + slot * 8192) as i32 as *mut [u32; BLOCK]) }
}
pub fn queue(slot: u32) {
    unsafe { asm!("sync") };
    write(AI, 0x180000 + slot * 8192);
    write(AI + 4, BLOCK as u32 * 4);
    write(AI + 12, 0);
}
