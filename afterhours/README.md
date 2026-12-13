# After Hours

The lift is at the far end of a floor that changes every time you arrive.
Walk toward the fluorescent hum. Follow the green signs. When the carpet
changes colour, look up.

![After Hours running in n64js](AfterHours.png)

[Play in n64js](https://hulkholden.github.io/n64js/?demo=afterhours) or
open a local build of `build/AfterHours.z64` in the emulator.

There is no start screen. Walk up to the centre of the lift doors under the
red EXIT sign to descend to a new floor. The demo loops indefinitely.

**The fluorescent lights flicker.** There are also brief flashes of static.

| Action | N64 controller | n64js keyboard |
| --- | --- | --- |
| Walk forward / back | Stick up / down | ↑ / ↓ |
| Turn | Stick left / right | ← / → |
| Strafe | C-left / C-right or L / R | J / L or C / V |
| Look up / down, release to centre | C-up / C-down | I / K |
| Run | Hold A | Hold S |
| Toggle pocket light | B | X |
| Reveal the route on the carpet | Hold Z | Hold Z |
| Start over with a new layout | Start | A |

The D-pad also moves and strafes. On a keyboard, use lowercase keys.

## Build

Use Make, Python 3, rustup and nust64. The pinned nightly builds Rust core
for the MIPS III target. From this directory run

```sh
cargo +stable install nust64 --version 0.4.1 --locked
make
```

The result is a 2 MiB big-endian cartridge. The build generates the texture
and audio bank using the Python standard library. The chair was modelled in
Sculta 0.4.6. Its small OBJ is included, so Sculta is only needed to change
the model. To regenerate it after editing the design, run

```sh
sculta eval --strict --scene --out chair.obj chair.sculta
make
```

## Test

Run `bun install` in a sibling n64js checkout, then `make check` here.
For another checkout use `make check N64JS=/path/to/n64js`. The test uses
Bun and Python on a Unix host. It waits for the shared `/tmp/perf.lock`
before starting the emulator.

The test boots the ROM, walks a complete route using controller input,
checks that every open tile leads to the lift, visits all five galleries,
takes the lift and tries Start. It checks framebuffer swaps and the AI queue
and compares the ambient and walking audio. It reads the two C-layout
structures in `src/world.rs` directly from emulated memory. Update the offsets
in `check.js` if those fields change.

The headless renderer discards pixels, so use the browser for visual checks.
The target is one frame per NTSC retrace at 320 × 240. Tested in n64js.
Physical console performance and compatibility are unverified.

## Engine notes

- **Layout.** The cartridge RTC supplies the boot seed at one-second
  resolution. Without an RTC the initial seed is fixed. Start and the lift
  mix the current seed with elapsed play time. A winding route connects the
  five galleries. Branching passages grow from it and sometimes reconnect.
  A flood fill gives each side room a way back to the main route.
- **Graphics.** The CPU traces a fan of rays to cull hidden rooms, clips
  the visible polygons, then writes perspective-correct shaded triangle
  packets directly to the RDP. The edge walker uses quarter-scanline Y
  positions for coverage, but the texture and lighting gradients come from
  the original projected vertices. A depth buffer handles the floating props.
  The RSP is idle. Adjacent bays share light samples. The tube starters
  control the ceiling, wallpaper, carpet and electrical sounds together.
- **Audio.** The 24 kHz stereo mixer combines a looping mains hum, four
  footfalls driven by distance walked, fluorescent starters, TV noise and
  low beating tones. Each nearby failing light plays one recording per cycle,
  with slight pitch variation, distance attenuation and stereo panning.
  A pair of feedback taps models reflections. AI streams
  two alternating 1,000-sample blocks independently of frame boundaries.
- **Memory.** Code and assets fit below 1 MiB. The command list starts at
  0x100000, audio at 0x180000 and Joybus at 0x1a0000. Two RGBA16 buffers
  and a Z buffer start at 0x200000, 0x240000 and 0x280000. The game uses
  the stack set up by libdragon IPL3.

The Rust target, linker layout and build conventions follow Starwake in
this repository.

## Sound credits

The two fluorescent starter recordings in `samples/` are
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).

- [TRP, Light switch fluorescent flickering electric bulb BANFF 190107.flac](https://freesound.org/people/TRP/sounds/574100/) (1.77–2.65 s)
- [mmaruska, Lights Flicker On.wav](https://freesound.org/people/mmaruska/sounds/232447/) (1.48–2.85 s)

These excerpts from the Freesound previews are filtered, level matched,
faded at the edges and converted to 24 kHz mono PCM. The other sounds are
synthesised by `assets.py` and the cartridge mixer.
