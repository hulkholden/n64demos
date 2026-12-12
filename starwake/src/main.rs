#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]

mod hardware;
mod manta;
mod rdp;
mod world;

use rdp::{pt, Asset, List, I8, RGBA16};

static SIN: Asset<8192> = Asset(*include_bytes!("../target/sin.bin"));
static SKIES: Asset<{ 384 * 250 * 2 * 4 }> = Asset(*include_bytes!("../target/skies.bin"));
static FLARE: Asset<1024> = Asset(*include_bytes!("../target/flare.i8"));
static TITLE: Asset<7168> = Asset(*include_bytes!("../target/logo.i8"));

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[no_mangle]
pub extern "C" fn entrypoint() -> ! {
    hardware::run()
}

// Angles in turns. Linear interpolation keeps close-ups smooth.
fn sin(t: f32) -> f32 {
    let phase = (t * 2097152.) as i32 as usize;
    let i = phase >> 10;
    let table = unsafe { &*(SIN.0.as_ptr() as *const [f32; 2048]) };
    let a = table[i & 2047];
    a + (table[(i + 1) & 2047] - a) * ((phase & 1023) as f32 / 1024.)
}

fn cos(t: f32) -> f32 {
    sin(t + 0.25)
}

fn sky(list: &mut List, act: u32, t: f32) {
    let pan = 32. + sin(t / 16.) * if act == 2 { 4. } else { 23. };
    let shift = 5. + 4.9 * sin(t / 8.);
    let rise = shift as u32;
    let v = ((shift - rise as f32) * 32.) as u32;
    let base = SKIES.addr() + (act * 250 + rise) * 768;
    // Four output rows plus one for bilinear filtering during vertical pans.
    for band in 0..60 {
        let y = band * 4;
        let ripple = match act {
            0 | 1 if y + rise >= 152 => {
                sin(t * 0.53 + band as f32 * 0.43) * (y as f32 - 140.) * 0.057
            }
            3 if y + rise >= 140 => sin(t * 0.059) * (y as f32 - 128.) * 0.068,
            _ => 0.,
        };
        list.load(RGBA16, 384, 5, base + y * 768);
        list.rect(0, y, 320, 4, ((pan + ripple) * 32.) as u32, v, 1024);
    }
}

fn title(list: &mut List, t: f32) {
    let alpha = ((5.5 - t) * 1.25).min(t * 1.8).clamp(0., 1.);
    if alpha <= 0. {
        return;
    }
    list.masks();
    for strip in 0..2 {
        list.load(I8, 224, 16, TITLE.addr() + strip * 3584);
        list.colour(0x07072400 | (alpha * 214.) as u32);
        list.rect(49, 191 + strip * 16, 224, 16, 0, 0, 1024);
        list.colour(0xfff6d900 | (alpha * 255.) as u32);
        list.rect(48, 190 + strip * 16, 224, 16, 0, 0, 1024);
    }
}

fn draw(frame: u32, bytes: u32) -> u32 {
    let act = bytes / 1536000;
    let t = (bytes % 1536000) as f32 / 96000.;
    let mut list = List::new(frame);
    sky(&mut list, act, t);
    list.facets();
    let decay = 1. - (bytes % 48000) as f32 / 48000.;
    let beat = decay * decay * decay * decay;
    world::scenery(&mut list, act, t, beat);
    let marks = manta::draw(&mut list, act, t);
    list.masks();
    list.load(I8, 32, 32, FLARE.addr());
    world::motes(&mut list, act, t, beat, marks);
    if act == 0 {
        title(&mut list, t);
    }
    // A brief luminous wash hides the cut between camera paths.
    let fade = (1. - t.min(16. - t) * 2.4).max(0.);
    if fade > 0. {
        list.translucent();
        list.colour(0xfff4e000 | (fade * 255.) as u32);
        list.quad(pt(0., 0.), pt(320., 0.), pt(320., 240.), pt(0., 240.));
    }
    list.finish()
}
