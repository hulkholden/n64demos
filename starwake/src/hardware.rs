//! Bare-metal VI timing, display processor submission and stereo DMA.
use core::arch::asm;

const DP: u32 = 0xa4100000;
const MI: u32 = 0xa4300000;
const VI: u32 = 0xa4400000;
const AI: u32 = 0xa4500000;
const PI: u32 = 0xa4600000;
const FRAME: [u32; 2] = [0x200000, 0x300000];
pub const LIST: u32 = 0x100000;
const AUDIO: u32 = 0x180000;
pub const LIST_END: u32 = AUDIO;
const SCORE: u32 = 0x10200000; // ROM offset 2 MiB, see pack.py

#[inline]
fn read(addr: u32) -> u32 {
    unsafe { (addr as i32 as *const u32).read_volatile() }
}

#[inline]
fn write(addr: u32, value: u32) {
    unsafe { (addr as i32 as *mut u32).write_volatile(value) }
}

fn init() {
    // Flush subnormals, disable FP exceptions. IPL3 has enabled CU1 and FR.
    unsafe {
        asm!("ctc1 $8, $31", in("$8") 0x01000000u32);
    }
    write(DP + 12, 0x15); // clear XBUS, FREEZE and FLUSH
    write(MI, 0x800); // acknowledge DP
    write(VI, 0);
    write(VI + 4, FRAME[0]);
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
    write(VI, 0x3202); // 16-bit progressive, resample only, linear colour
    write(AI + 16, 2027); // NTSC clock / 2028, approximately 24 kHz
    write(AI + 20, 15);
    write(AI + 8, 1);
}

const BLOCK: u32 = 6000; // 1/16 second of 16-bit stereo
const BLOCKS: u32 = 1024;
const FULL: u32 = 1 << 31;
const BUSY: u32 = 1 << 30;

// Keep the next two chunks in the AI FIFO. Each ends short of an 8 KiB
// boundary to avoid the AI address carry quirk. CPU never touches the PCM.
fn soundtrack(next: &mut u32) -> u32 {
    while read(AI + 12) & FULL == 0 {
        let dest = AUDIO + (*next & 1) * 8192;
        // Use a free buffer even after startup or an underrun.
        while read(PI + 16) & 3 != 0 {}
        write(PI, dest);
        write(PI + 4, SCORE + *next * BLOCK);
        write(PI + 12, BLOCK - 1);
        while read(PI + 16) & 3 != 0 {}
        write(PI + 16, 2);
        write(AI, dest);
        write(AI + 4, BLOCK);
        write(AI + 12, 0);
        *next = (*next + 1) % BLOCKS;
    }
    // Read the length first, then check for a buffer transition mid-read.
    let remaining = read(AI + 4).min(BLOCK);
    if read(AI + 12) & (FULL | BUSY) != (FULL | BUSY) {
        return ((*next + BLOCKS - 1) % BLOCKS) * BLOCK;
    }
    ((*next + BLOCKS - 1) * BLOCK - remaining) % (BLOCKS * BLOCK)
}

pub fn run() -> ! {
    init();
    let mut next = 0;
    let mut back = 1;
    loop {
        let bytes = soundtrack(&mut next);
        let end = crate::draw(FRAME[back], bytes);
        unsafe {
            asm!("sync");
        }
        write(DP, LIST);
        write(DP + 4, end);
        while read(MI + 8) & 0x20 == 0 {}
        write(MI, 0x800);
        // Wait for a fresh blank even if the frame took longer than a field.
        write(VI + 16, 0);
        while read(MI + 8) & 8 == 0 {}
        write(VI + 4, FRAME[back]);
        back ^= 1;
    }
}
