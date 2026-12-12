//! SOLARIS 64 — A Real-Time 60 FPS 3D Graphics & Synthwave Audio Demo for Nintendo 64.
//!
//! Runs natively on real Nintendo 64 hardware (stock 4 MB RDRAM, CIC-6102 via libdragon IPL3)
//! and at locked 60 FPS in n64js without modifying any emulator source code.
//!
//! Hardware used:
//! - VR4300 CPU + COP1 FPU: 3D transforms, lighting, near-plane/guard-band clipping, real-time 6-voice stereo synth
//! - RDP (via DPC RDRAM command buffers): Hardware Gouraud/perspective-textured/Z-buffered triangles, TMEM, alpha blending, FillRect, TexRect
//! - VI: 320x240 16-bit RGBA5551 progressive NTSC double-buffered scanout
//! - AI: 24 kHz 16-bit stereo DMA audio streaming with dotted-eighth stereo ping-pong delay

#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]

mod gfx3d;
mod hw;
mod math;
mod rdp;
mod scenes;
mod synth;
mod textures;

use core::arch::global_asm;
use core::panic::PanicInfo;

global_asm!(
    ".section .boot, \"ax\"",
    ".global _start",
    ".set noreorder",
    "_start:",
    // Enable CP0 CU0 + CU1 (FPU), FR=0 (standard o32 ABI), IE=0 (polled MI_INTR)
    "lui $t0, 0x3000",
    "mtc0 $t0, $12",
    "nop",
    "nop",
    // FCSR: Flush Subnormals (FS=1), disable FPU exception traps
    "lui $t0, 0x0100",
    "ctc1 $t0, $31",
    // Stack pointer at top of lower 2 MB RDRAM (below FB0 at 0x8020_0000)
    "lui $sp, 0x8020",
    "addiu $sp, $sp, -16",
    // Zero-initialize .bss
    "la $t0, __bss_start",
    "la $t1, __bss_end",
    "1:",
    "beq $t0, $t1, 2f",
    "nop",
    "sw $zero, 0($t0)",
    "b 1b",
    "addiu $t0, $t0, 4",
    "2:",
    "jal rust_main",
    "nop",
    "3:",
    "b 3b",
    "nop",
    ".set reorder",
);

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_main() -> ! {
    // 1. Initialize hardware interfaces & generate procedural TMEM textures + bitmap font
    hw::init_dpc();
    textures::init_textures();
    hw::init_ai_24khz();

    let mut synth = synth::Synth::new();
    // Pre-fill AI DMA FIFO so audio begins smoothly on frame 0
    synth.service_ai();

    let mut rdp_lists = [
        rdp::RdpList::new(hw::RDP_BUF0_PHYS, hw::RDP_BUF_WORDS),
        rdp::RdpList::new(hw::RDP_BUF1_PHYS, hw::RDP_BUF_WORDS),
    ];
    let framebuffers = [hw::FB0_PHYS, hw::FB1_PHYS];

    // Initialize VI pointing to FB1 while we render frame 0 into FB0
    hw::init_vi_320x240(framebuffers[1]);

    let mut frame: u32 = 0;
    let mut buf_idx: usize = 0;

    loop {
        // Keep stereo audio FIFO continuously fed (400 samples/frame at 24 kHz)
        synth.service_ai();
        let telemetry = synth.telemetry();

        // Build hardware RDP command list for the back framebuffer
        let fb_phys = framebuffers[buf_idx];
        let rdp = &mut rdp_lists[buf_idx];
        rdp.reset();
        scenes::render_frame(rdp, fb_phys, frame, &telemetry);

        // Submit hardware RDP list and wait for VBlank + DP SyncFull before swapping
        hw::dpc_submit(rdp.start_phys(), rdp.end_phys());

        // Wait for VBlank (polls MI_INTR_REG -> triggers n64js idle-loop speedhack!)
        hw::wait_vblank();

        // Ensure RDP finished drawing before exposing this framebuffer to VI
        hw::dpc_wait_sync_full();

        // Present newly rendered framebuffer to VI
        hw::vi_set_origin(fb_phys);

        buf_idx ^= 1;
        frame = frame.wrapping_add(1);
    }
}
