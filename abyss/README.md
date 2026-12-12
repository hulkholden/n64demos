# Abyss

A 64-second fractal dive for the Nintendo 64. The R4300 draws every pixel
of a 320 × 240 RGBA32 image, including the title. The RSP stays halted and
the demo sends no commands to the RDP.

![Abyss in n64js, clockwise from top left, Mandelbrot, spiral Julia, dendrite Julia and Newton](Abyss.png)

Open `build/Abyss.z64` in [n64js](https://hulkholden.github.io/n64js/).
The demo starts automatically and loops with an original 120 BPM stereo score.
It targets the base 4 MiB memory layout and NTSC timing. The 60 fps result is
for n64js. Real console performance is untested, particularly the cost of
cache misses and framebuffer writes.

| Time | Destination | Zoom per second |
| --- | --- | --- |
| 0–16 s | Mandelbrot, Seahorse Valley | 1.92× |
| 16–32 s | Spiral Julia, c = −0.70176 − 0.3842i | 1.92× |
| 32–48 s | Newton basins for z³ = 1 | 1.92× |
| 48–64 s | Dendrite Julia, c ≈ −0.101096 + 0.956287i | 1.38× |

## Build

Use Make, rustup, Python 3 with NumPy and the nust64 ROM packager. The
toolchain file pins the Rust nightly and includes rust-src for the MIPS III
build. Run these commands in this directory.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install numpy
cargo +stable install nust64 --version 0.4.1 --locked
make PYTHON=.venv/bin/python
```

This generates the fractal fields, title, music and 16 MiB big-endian ROM
from source. The bootloader is the libdragon IPL3 bundled with nust64.
n64js may log an unknown CIC and fall back to 6102.

## Check playback

Install Bun and run `bun install` in a separate [n64js](https://github.com/hulkholden/n64js)
checkout. Back here, run

```sh
make check PYTHON=.venv/bin/python N64JS=/path/to/n64js
```

The test checks the IPL3 signature, boots with compatibility hacks disabled,
and samples RDRAM at each of 3,900 VI retraces. It checks for 3,840 distinct
images followed by the first second again, alternating buffers, an unbroken
PCM stream matching the score, zero RSP instructions or tasks, and no DP
command lists. It checks emulated frame delivery. Browser speed also depends
on the host.

## How the zoom works

Each screen pixel has a fixed angle and log₂ distance from the centre.
In these coordinates, adding 128 rows doubles magnification. Rotation
just advances the column around the ring. The two offsets share one
32-bit addition, with a spare bit to catch the carry from the angle.
The inner loop samples eight pixels at a time and maps their scalar values
through a fresh 256-colour palette every frame.

- **First three dives.** The host tool in `fields.rs` evaluates four samples
  per texel in log-polar space. It combines orbit stripes, derivative
  lighting and a distance estimate for the quadratic sets, and smooth
  convergence to the three roots for Newton. The cartridge stores one
  byte per texel. The CPU streams two or four new rows per frame via PI
  into a 2 MiB circular buffer, keeping the next dive ready at each cut.
- **Final dive.** During the first 48 seconds the R4300 computes a separate
  512 × 2,048 Julia field in double precision. The first squaring maps z
  and −z to the same point, so one half-turn covers the whole image. The
  CPU budgets fewer samples as the orbits grow longer and reuses the result
  on subsequent loops.
- **Sound and display.** While the CPU draws, PI fills the next stereo
  buffer from the cartridge. AI plays 1,500 sample pairs per block at
  approximately 24 kHz. The CPU switches the VI origin on each retrace.

| Physical RDRAM start | Contents |
| --- | --- |
| `0x000400` | Code, coordinate tables, title and stack below `0x060000` |
| `0x060000`, `0x062000` | Stereo DMA buffers |
| `0x066000`, `0x0b1000` | Uncached RGBA32 framebuffers |
| `0x100000` | 2,048 rows of 1,024 samples, streamed from ROM |
| `0x300000` | Julia field generated on the R4300 |
