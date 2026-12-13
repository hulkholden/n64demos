#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]

mod draw;
mod hw;
mod rdp;
mod sound;
mod world;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[repr(align(16))]
struct Data<const N: usize>([u8; N]);
static ASSETS: Data<{ include_bytes!("../target/assets.bin").len() }> =
    Data(*include_bytes!("../target/assets.bin"));

fn sin(t: f32) -> f32 {
    let phase = (t * 1048576.) as i32 as usize;
    let table = unsafe { &*(ASSETS.0.as_ptr() as *const [f32; 1024]) };
    let i = (phase >> 10) & 1023;
    table[i] + (table[(i + 1) & 1023] - table[i]) * ((phase & 1023) as f32 / 1024.)
}
fn cos(t: f32) -> f32 {
    sin(t + 0.25)
}

#[no_mangle]
pub extern "C" fn entrypoint() -> ! {
    hw::init();
    let mut game = world::Game::new(hw::seed());
    let mut sound = sound::Mixer::new();
    let mut back = 1;
    loop {
        game.update(hw::pad(), &mut sound);
        sound.stream(&game);
        let frame = hw::FRAMES[back];
        let end = draw::render(&game, frame);
        hw::present(frame, end);
        back ^= 1;
    }
}
