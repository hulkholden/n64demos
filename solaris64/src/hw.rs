//! Bare-metal Nintendo 64 hardware register & memory map layer.
//! All DMA paths perform VR4300 D-cache writeback so the ROM works identically
//! on real N64 hardware (with 8 KB write-back D-cache) and in n64js.

use core::arch::asm;

// Screen dimensions (NTSC 320x240 progressive 16-bit RGBA5551)
pub const SCREEN_W: usize = 320;
pub const SCREEN_H: usize = 240;

// Fixed physical RDRAM layout inside standard 4 MB N64 RDRAM (no Expansion Pak required).
pub const FB0_PHYS: u32 = 0x0020_0000;       // 320*240*2 = 0x25800 bytes
pub const FB1_PHYS: u32 = 0x0024_0000;       // 320*240*2 = 0x25800 bytes
pub const ZBUF_PHYS: u32 = 0x0028_0000;      // 320*240*2 = 0x25800 bytes
pub const RDP_BUF0_PHYS: u32 = 0x002C_0000;  // 128 KB RDP command buffer 0
pub const RDP_BUF1_PHYS: u32 = 0x002E_0000;  // 128 KB RDP command buffer 1
pub const RDP_BUF_WORDS: usize = 0x20000 / 4; // 32,768 u32 words (128 KB)
pub const TEX_ARENA_PHYS: u32 = 0x0030_0000; // Procedural TMEM textures (64 KB)
pub const AI_BUF_PHYS: u32 = 0x0032_0000;    // 4 x 1600-byte stereo PCM DMA buffers

// Audio configuration: 24,000 Hz stereo 16-bit -> 400 stereo samples/frame = 1600 bytes (8-byte aligned)
pub const AUDIO_SAMPLE_RATE: u32 = 24_000;
pub const AUDIO_CHUNK_SAMPLES: usize = 400;
pub const AUDIO_CHUNK_BYTES: u32 = (AUDIO_CHUNK_SAMPLES * 4) as u32;
pub const AUDIO_NUM_BUFFERS: usize = 4;
pub const AUDIO_BUF_STRIDE: u32 = 2048; // 16-byte & cache-line aligned stride per slot

// MMIO register base addresses (KSEG1 uncached)
const DPC_BASE: u32 = 0xA410_0000;
const DPC_START: u32 = DPC_BASE + 0x00;
const DPC_END: u32 = DPC_BASE + 0x04;
const DPC_STATUS: u32 = DPC_BASE + 0x0C;

const DPC_CLR_XBUS: u32 = 0x0001;
const DPC_CLR_FREEZE: u32 = 0x0004;
const DPC_CLR_FLUSH: u32 = 0x0010;
const DPC_STATUS_START_VALID: u32 = 0x0400;

const MI_BASE: u32 = 0xA430_0000;
const MI_MODE: u32 = MI_BASE + 0x00;
const MI_INTR: u32 = MI_BASE + 0x08;
const MI_CLR_DP_INTR: u32 = 0x0800;
const MI_INTR_VI: u32 = 0x0008;
const MI_INTR_DP: u32 = 0x0020;

const VI_BASE: u32 = 0xA440_0000;
const VI_CONTROL: u32 = VI_BASE + 0x00;
const VI_ORIGIN: u32 = VI_BASE + 0x04;
const VI_WIDTH: u32 = VI_BASE + 0x08;
const VI_V_INTR: u32 = VI_BASE + 0x0C;
const VI_V_CURRENT: u32 = VI_BASE + 0x10;
const VI_TIMING: u32 = VI_BASE + 0x14;
const VI_V_SYNC: u32 = VI_BASE + 0x18;
const VI_H_SYNC: u32 = VI_BASE + 0x1C;
const VI_LEAP: u32 = VI_BASE + 0x20;
const VI_H_START: u32 = VI_BASE + 0x24;
const VI_V_START: u32 = VI_BASE + 0x28;
const VI_V_BURST: u32 = VI_BASE + 0x2C;
const VI_X_SCALE: u32 = VI_BASE + 0x30;
const VI_Y_SCALE: u32 = VI_BASE + 0x34;

const AI_BASE: u32 = 0xA450_0000;
const AI_DRAM_ADDR: u32 = AI_BASE + 0x00;
const AI_LEN: u32 = AI_BASE + 0x04;
const AI_CONTROL: u32 = AI_BASE + 0x08;
const AI_STATUS: u32 = AI_BASE + 0x0C;
const AI_DACRATE: u32 = AI_BASE + 0x10;
const AI_BITRATE: u32 = AI_BASE + 0x14;
const AI_STATUS_FIFO_FULL: u32 = 0x8000_0000;

#[inline(always)]
pub fn phys_to_kseg0(phys: u32) -> u32 {
    0x8000_0000 | (phys & 0x1FFF_FFFF)
}

#[inline(always)]
pub unsafe fn write32(addr: u32, val: u32) {
    unsafe { core::ptr::write_volatile(addr as *mut u32, val) };
}

#[inline(always)]
pub unsafe fn read32(addr: u32) -> u32 {
    unsafe { core::ptr::read_volatile(addr as *const u32) }
}

/// Write back dirty VR4300 D-cache lines (16 bytes/line) covering `[kseg0_addr, kseg0_addr + len)`.
/// Mandatory on real N64 hardware before RDP/AI DMA reads CPU-written buffers.
#[inline]
pub fn dcache_writeback(kseg0_addr: u32, len: u32) {
    let mut addr = kseg0_addr & !15;
    let end = kseg0_addr.wrapping_add(len);
    while addr < end {
        unsafe {
            asm!(
                "cache 0x19, 0({0})",
                in(reg) addr,
                options(nostack, preserves_flags)
            );
        }
        addr = addr.wrapping_add(16);
    }
}

/// Configure Video Interface for NTSC 320x240 16-bit RGBA5551 progressive output.
pub fn init_vi_320x240(initial_fb_phys: u32) {
    unsafe {
        // Exact 320x240 NTSC scanout:
        // H_START = 108..748 (640 px), X_SCALE = 0x200 (0.5 -> 320 source px)
        // V_START = 34..514 (480 half-lines), Y_SCALE = 0x400 (1.0 -> 240 source lines)
        write32(VI_CONTROL, 0x0000_3202); // 16bpp, AA+resample, pixel_advance=3
        write32(VI_ORIGIN, initial_fb_phys);
        write32(VI_WIDTH, SCREEN_W as u32);
        write32(VI_V_INTR, 0x0000_0200);  // Interrupt at scanline 512 (VBlank)
        write32(VI_V_CURRENT, 0);         // Clear pending VI interrupt
        write32(VI_TIMING, 0x03E5_2239);  // Standard NTSC timing
        write32(VI_V_SYNC, 0x0000_020D);  // 525 half-lines (NTSC progressive)
        write32(VI_H_SYNC, 0x0000_0C15);  // Standard NTSC H-sync
        write32(VI_LEAP, 0x0C15_0C15);
        write32(VI_H_START, 0x006C_02EC); // 108..748
        write32(VI_V_START, 0x0022_0202); // 34..514 -> exact 240 lines
        write32(VI_V_BURST, 0x000E_0204);
        write32(VI_X_SCALE, 0x0000_0200);
        write32(VI_Y_SCALE, 0x0000_0400);
    }
}

#[inline(always)]
pub fn vi_set_origin(fb_phys: u32) {
    unsafe { write32(VI_ORIGIN, fb_phys) };
}

/// Wait for the next vertical blank by polling `MI_INTR_REG`.
/// `MI_INTR_REG` is an idempotent poll target recognized by n64js's idle-loop
/// speedhack, allowing the emulator to skip idle wait cycles immediately.
#[inline(never)]
pub fn wait_vblank() {
    unsafe {
        while (read32(MI_INTR) & MI_INTR_VI) == 0 {}
        write32(VI_V_CURRENT, 0);
    }
}

/// Reset DPC to RDRAM command buffer mode and clear any stale DP interrupt.
pub fn init_dpc() {
    unsafe {
        write32(DPC_STATUS, DPC_CLR_XBUS | DPC_CLR_FREEZE | DPC_CLR_FLUSH);
        write32(MI_MODE, MI_CLR_DP_INTR);
    }
}

/// Wait for a previously submitted RDP display list's `SyncFull` to complete.
#[inline(never)]
pub fn dpc_wait_sync_full() {
    unsafe {
        while (read32(MI_INTR) & MI_INTR_DP) == 0 {}
        write32(MI_MODE, MI_CLR_DP_INTR);
    }
}

/// Submit a physical RDRAM range `[start_phys, end_phys)` of RDP commands to DPC.
pub fn dpc_submit(start_phys: u32, end_phys: u32) {
    if end_phys <= start_phys {
        return;
    }
    dcache_writeback(phys_to_kseg0(start_phys), end_phys - start_phys);
    unsafe {
        while (read32(DPC_STATUS) & DPC_STATUS_START_VALID) != 0 {}
        write32(DPC_STATUS, DPC_CLR_XBUS | DPC_CLR_FREEZE);
        write32(DPC_START, start_phys & 0x00FF_FFF8);
        write32(DPC_END, end_phys & 0x00FF_FFF8);
    }
}

/// Configure Audio Interface for 24,000 Hz 16-bit stereo PCM (NTSC VI clock = 48,681,812 Hz).
pub fn init_ai_24khz() {
    unsafe {
        // 48_681_812 / (2027 + 1) = 24_004.8 Hz (~400 stereo samples per 60 Hz frame)
        write32(AI_DACRATE, 2027);
        write32(AI_BITRATE, 15);
        write32(AI_CONTROL, 1); // Enable AI DMA
    }
}

#[inline(always)]
pub fn ai_fifo_full() -> bool {
    unsafe { (read32(AI_STATUS) & AI_STATUS_FIFO_FULL) != 0 }
}

/// Push a stereo 16-bit PCM buffer from physical RDRAM to the AI DMA FIFO.
#[inline(always)]
pub fn ai_submit(buf_phys: u32, byte_len: u32) {
    dcache_writeback(phys_to_kseg0(buf_phys), byte_len);
    unsafe {
        write32(AI_DRAM_ADDR, buf_phys & 0x00FF_FFF8);
        write32(AI_LEN, byte_len & 0x0003_FFF8);
    }
}
