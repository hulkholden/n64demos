# SOLARIS 64

![Solaris 64](Solaris64.png)

A real-time 60 FPS 3D graphics and procedural synthwave audio demoscene production for the Nintendo 64, written in `#![no_std]` Rust and built to run unmodified on both **n64js** and **real Nintendo 64 hardware** (stock 4 MB RDRAM, CIC-6102 via libdragon's open-source IPL3).

## Scenes (64-Second Seamless 4-Act Loop)

1. **Act I — Starforge Monolith**: Cosmic Gouraud sky, retro synthwave horizon sun with scanline cutouts, parallax twinkling starfield, perspective-corrected scrolling neon grid floor, and a beat-reactive 3D crystal artifact orbited by three counter-rotating metallic gyroscopic rings and six shards.
2. **Act II — Hyperborean Temple**: Twilight moonlit colonnade of perspective-textured marble & gold pillars, undulating 3D wave-displaced caustic water, a levitating golden relic illuminated by an orbiting dynamic point-light orb, and translucent hardware-blended aurora ribbons.
3. **Act III — Plasma Torus Knot**: Real-time morphing parametric 3D torus/star-knot with iridescent normal-shifted shading and metallic striping inside a flying translucent hexagonal warp tunnel.
4. **Act IV — Cybernetic Horizon**: Low-altitude banking 3D flythrough over a procedural cyberpunk megacity canyon with lit pixel-window skyscrapers, sweeping translucent searchlights, and a banking 3D twin-wing starfighter with beat-reactive plasma thruster plumes.

## Hardware Architecture & 60 FPS Design

- **VR4300 CPU + COP1 FPU**: Performs 3D matrix transforms, multi-light Gouraud + specular + distance fog shading, Sutherland-Hodgman near-plane/guard-band clipping, and real-time fixed-point audio synthesis. All DMA buffers are explicitly flushed from the VR4300 D-cache (`cache 0x19`) for real hardware coherency.
- **Hardware RDP (via DPC RDRAM command lists)**: Directly submits hardware RDP triangle packets (`ShadeTriangle`, `ShadeZBufferTriangle`, `ShadeTextureZBufferTriangle`), TMEM texture uploads (`LoadTile`), alpha blending, `FillRectangle`, and `TextureRectangle` HUD rendering. Works natively on real N64 RDP hardware and accelerates directly through n64js's WebGL2 `RDPGraphics` backend without requiring proprietary RSP microcode.
- **Idle-Loop Speedhack Friendly VBlank Sync**: Waits for vertical blank by polling `MI_INTR_REG` (`0xA430_0008`), allowing n64js's dynarec idle-loop speedhack to skip remaining frame cycles while behaving identically on real hardware.
- **Hardware VI**: Double-buffered 320×240 16-bit RGBA5551 progressive NTSC scanout.
- **Hardware AI**: Streams 24 kHz 16-bit stereo PCM synthesized in real time by a 6-voice polyphonic engine (resonant dual-saw+sub bass, 4-voice chorus pad, FM bell ping-pong arpeggiator, vibrato lead, 808/909 drum synth, and dotted-eighth stereo ping-pong delay).

## Prerequisites

- Rust toolchain `nightly-2026-07-16` with `rust-src` (pinned via `rust-toolchain.toml`)
- [`nust64`](https://crates.io/crates/nust64) (`cargo install nust64`)

## Building & Running

```bash
make
```

This builds `build/solaris64.z64` (`./build.sh` also runs `make`). Load `build/solaris64.z64` in [n64js](https://hulkholden.github.io/n64js/) or copy it onto an EverDrive 64 / SummerCart64 for real Nintendo 64 hardware.
