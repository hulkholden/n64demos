//! Only the VI, PI and AI are needed. All addresses passed to DMA are physical.
use core::arch::asm;

const MI: u32 = 0xa4300000;
const VI: u32 = 0xa4400000;
const AI: u32 = 0xa4500000;
const PI: u32 = 0xa4600000;
pub const FRAMES: [u32; 2] = [0x66000, 0xb1000];
const SCORE: u32 = 0x10a00000;

fn read(reg: u32) -> u32 {
    unsafe { (reg as i32 as *const u32).read_volatile() }
}

fn write(reg: u32, val: u32) {
    unsafe { (reg as i32 as *mut u32).write_volatile(val) }
}

pub fn start() {
    write(VI, 0);
    write(VI + 4, FRAMES[0]);
    write(VI + 8, 320);
    write(VI + 12, 2);
    write(VI + 16, 0);
    write(VI + 20, 0x03e52239);
    write(VI + 24, 525);
    write(VI + 28, 0xc15);
    write(VI + 32, 0x0c150c15);
    write(VI + 36, (108 << 16) | 748);
    write(VI + 40, (34 << 16) | 514);
    write(VI + 44, 0x000e0204);
    write(VI + 48, 512);
    write(VI + 52, 1024);
    write(VI, 0x3203); // NTSC 320 x 240 RGBA32 progressive, resample only
    write(AI + 16, 2027); // approximately 24 kHz
    write(AI + 20, 15);
    write(AI + 8, 1);
}

pub fn present(addr: u32) {
    unsafe { asm!("sync") };
    write(VI + 16, 0);
    while read(MI + 8) & 8 == 0 {}
    write(VI + 4, addr);
}

fn start_dma(dest: u32, source: u32, len: u32) {
    while read(PI + 16) & 3 != 0 {}
    write(PI, dest);
    write(PI + 4, source);
    write(PI + 12, len - 1);
}

pub fn wait_dma() {
    while read(PI + 16) & 3 != 0 {}
    write(PI + 16, 2);
}

pub fn load_rows(first: u32, rows: u32) {
    let dest = 0x100000 + (first & 2047) * 1024;
    let bytes = rows * 1024;
    start_dma(dest, 0x10100000 + first * 1024, bytes);
    // The rolling source is read-only from the CPU's perspective. Discard
    // any old D-cache lines from the previous pass over these addresses.
    for offset in (0..bytes).step_by(16) {
        unsafe { asm!("cache 0x11, 0({})", in(reg) (0x80000000 + dest + offset) as i32) }
    }
}

// Start a transfer only when an AI slot is free. Rendering the back
// buffer hides the PI latency, and the queued block lasts almost 4 fields.
pub fn request_audio(block: u32) -> Option<u32> {
    if read(AI + 12) & 0x80000000 != 0 {
        return None;
    }
    let dest = 0x60000 + (block & 1) * 8192;
    start_dma(dest, SCORE + block * 6000, 6000);
    Some(dest)
}

pub fn queue_audio(dest: u32) {
    // 1/16 s of stereo per block. Avoid ending an AI DMA on an 8 KiB boundary.
    wait_dma();
    write(AI, dest);
    write(AI + 4, 6000);
    write(AI + 12, 0);
}
