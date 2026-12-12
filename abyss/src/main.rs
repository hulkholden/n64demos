#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]

mod hardware;
mod julia;

use core::arch::global_asm;
use hardware::{load_rows, present, queue_audio, request_audio, wait_dma, FRAMES};

global_asm!(
    ".set noreorder",
    ".global entrypoint",
    "entrypoint:",
    "lui $sp, 0x8006",
    "lui $8, 0x0100",
    "j run",
    "ctc1 $8, $31",
    ".set reorder",
);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

const PIXELS: usize = 320 * 240;
const FRAMES_PER_ACT: u32 = 960;
const ROWS: u32 = 2 * FRAMES_PER_ACT + 1024;
const SAMPLES: [usize; 3] = [448, 352, 296];
const _: () =
    assert!((SAMPLES[0] + SAMPLES[1] + SAMPLES[2]) * FRAMES_PER_ACT as usize >= 512 * 2048);
#[repr(align(16))]
struct Map([u8; PIXELS * 4]);
static MAP: Map = Map(*include_bytes!("../target/map.bin"));

const COLORS: [[u32; 16]; 4] = [
    [
        0x030514, 0x071034, 0x101d59, 0x143c8e, 0x117eb5, 0x25dcdb, 0xabfff6, 0xfff5bd, 0xffb04b,
        0xd25325, 0x83223a, 0x451962, 0x3028a4, 0x08a9ea, 0x75faff, 0xfffef3,
    ],
    [
        0x0b0424, 0x200742, 0x390668, 0x680987, 0xb52a8a, 0xec4867, 0xff8450, 0xffbf54, 0xffeb89,
        0xfffbe1, 0xa1ffef, 0x46c6e4, 0x0068af, 0x240262, 0x7726c3, 0xf9bbff,
    ],
    [
        0x090417, 0x22072f, 0x561440, 0x95183e, 0xe83a25, 0xff802b, 0xffce54, 0xfffcb9, 0xf7ffff,
        0x9eecff, 0x3897da, 0x224f9e, 0x241e55, 0x6449a2, 0xb993fd, 0xfff3ff,
    ],
    [
        0x03061b, 0x090c32, 0x182161, 0x0744a2, 0x008baf, 0x00dfb4, 0x98ffc0, 0xfeffcc, 0xffd862,
        0xf47636, 0xc03563, 0x7e228d, 0x35116c, 0x190b49, 0x070826, 0x03061b,
    ],
];

fn palette(act: usize, t: u32) -> [u32; 256] {
    let mut out = [0u32; 256];
    let fade = (t + 1).min(FRAMES_PER_ACT - t).min(30);
    // Two bars per sweep with a small accent on the quarter notes.
    let beat = (30 - t % 30) as i32;
    let shift = (t % 240).abs_diff(120) as i32 - 60 + beat * beat / 110;
    let colors = &COLORS[act];
    for (i, p) in out.iter_mut().enumerate() {
        let pos = if act == 3 {
            (i as u32 * 15 + t * 11) % 3840
        } else {
            (i as i32 * 15 + shift * i.min(255 - i) as i32 / 12).clamp(0, 3839) as u32
        };
        let k = (pos >> 8) as usize;
        let f = pos & 255;
        let channel = |n: u32| {
            let a = (colors[k] >> n) & 255;
            let b = (colors[k + 1] >> n) & 255;
            ((a * (256 - f) + b * f) * fade) / (256 * 30)
        };
        *p = (channel(16) << 24) | (channel(8) << 16) | (channel(0) << 8) | 255;
    }
    out
}

// Packed coordinates: depth in the upper half, 1/32768 turns below it.
// Bit 15 absorbs carry so rotation never affects depth.
#[inline(never)]
fn draw<const LOG_WIDTH: u32>(frame: u32, camera: u32, colors: &[u32; 256], field: *const u8) {
    // MAP is aligned, exactly PIXELS words long, and stored big-endian.
    let map = unsafe { &*(MAP.0.as_ptr() as *const [u32; PIXELS]) };
    let dest = (0xa0000000 | frame) as i32 as *mut u32;
    for i in (0..PIXELS).step_by(8) {
        for j in 0..8 {
            let q = map[i + j].wrapping_add(camera);
            let offset = ((q >> (16 - LOG_WIDTH)) & (2047 << LOG_WIDTH))
                | ((q >> 5) & ((1 << LOG_WIDTH) - 1));
            // The masks confine reads to the 2048-row field. Both
            // uncached buffers hold PIXELS RGBA words, with no padding.
            unsafe {
                let sample = *field.add(offset as usize);
                dest.add(i + j).write(colors[sample as usize]);
            }
        }
    }
}

// A sweep of light traces the five letters in the shadow of the cardioid.
fn title(frame: u32, t: u32) {
    if !(132..296).contains(&t) {
        return;
    }
    let dest = (0xa0000000 | frame) as i32 as *mut u32;
    let edge = ((t - 132).min(296 - t) * 5).min(190);
    for word in include_bytes!("../target/title.bin").chunks_exact(4) {
        let point = u32::from_be_bytes(word.try_into().unwrap());
        let index = (point >> 8) as usize;
        let x = index as u32 % 320;
        let y = index as u32 / 320;
        let alpha = edge.saturating_sub(x).min(32) * (point & 255) / 32;
        if alpha == 0 {
            continue;
        }
        let light = (x + 750).abs_diff(4 * t).min(96);
        let r = (255 - light) * alpha >> 8;
        let g = (255 - y) * alpha >> 8;
        let rgb = (r << 24) | (g << 16) | (alpha << 8);
        unsafe {
            let pixel = dest.add(169 * 320 + 103 + index);
            let bg = pixel.read();
            let mul = 256 - alpha;
            let rb = ((bg >> 8 & 0xff00ff) * mul) & 0xff00ff00;
            let green = (((bg >> 16 & 0xff) * mul) & 0xff00) << 8;
            pixel.write(rgb + rb + green + 255);
        }
    }
}

fn render(frame: u32, act: usize, t: u32) {
    let pal = palette(act, t);
    let angle = (t as i32 * [27, -37, 18, -30][act]) as u32 & 32767;
    if act == 3 {
        draw::<9>(
            frame,
            (t << 16) | angle,
            &pal,
            0x80300000u32 as i32 as *const u8,
        );
    } else {
        let row = act as u32 * ROWS + 2 * t;
        draw::<10>(
            frame,
            (row << 16) | angle,
            &pal,
            0x80100000u32 as i32 as *const u8,
        );
        if act == 0 {
            title(frame, t);
        }
    }
}

#[no_mangle]
pub extern "C" fn run() -> ! {
    load_rows(0, 1024);
    wait_dma();
    render(FRAMES[0], 0, 0);
    hardware::start();
    let mut block = 0;
    if let Some(dest) = request_audio(block) {
        queue_audio(dest);
        block += 1;
    }
    let mut julia = julia::Generator::new();
    loop {
        for act in 0..4 {
            for t in 0..FRAMES_PER_ACT {
                // Load after consuming the current rows. Build a 1024-row
                // lead in the first 512 frames, then follow the camera.
                if act < 3 {
                    let next = act as u32 * ROWS + 1024 + 2 * t + 2 * t.min(512);
                    if next < 3 * ROWS {
                        load_rows(next, if t < 512 { 4 } else { 2 });
                    }
                    // The inner rings take longer to escape. Spend fewer
                    // samples per frame as we work towards the centre.
                    julia.advance(SAMPLES[act]);
                } else if t < 512 {
                    load_rows(t * 2, 2);
                }
                wait_dma();
                let pcm = request_audio(block);
                let back = FRAMES[1 - (t & 1) as usize];
                if t + 1 == FRAMES_PER_ACT {
                    render(back, (act + 1) % 4, 0);
                } else {
                    render(back, act, t + 1);
                }
                if let Some(dest) = pcm {
                    queue_audio(dest);
                    block = (block + 1) & 1023;
                }
                present(back);
            }
        }
    }
}
