# Starwake

A 64-second looping N64 demo about a celestial manta returning to its shoal.
The four movements take it over a moonlit sea, between basalt spires,
through a rotating star gate and back into the clouds.

Created with OpenAI Codex using `gpt-6.3-astra` at extra-high reasoning
effort (`xhigh`).

![Starwake in n64js, with one view from each of the four movements](Starwake.png)

**Play** by loading `build/Starwake.z64` from this directory in
[n64js](https://hulkholden.github.io/n64js/).
Audio starts with the ROM. There are no controls. On an NTSC N64, use the
same big-endian image on a homebrew flash cartridge with CIC 6102. The
demo targets the base 4 MiB console and a 320 × 240 progressive display.
It has been tested in n64js. Physical console testing is still outstanding.

## Build

Use Make, rustup, Python 3 with NumPy and Pillow, and the nust64 packager.
The pinned Rust nightly builds the core library for the MIPS III target.
From this directory, one way to build is

```sh
python3 -m venv .venv
.venv/bin/python -m pip install numpy Pillow
cargo +stable install nust64 --version 0.4.1 --locked
make PYTHON=.venv/bin/python
```

The build synthesizes all the artwork and audio from source. It writes the
8 MiB cartridge to `build/Starwake.z64`. Intermediate images, signed
16-bit big-endian stereo PCM, and the ELF are under `target/`.

The optional playback check uses a separate [n64js](https://github.com/hulkholden/n64js)
checkout. Run `bun install` in that checkout, then run
`make check PYTHON=.venv/bin/python N64JS=/path/to/n64js` here. You can
omit `N64JS` if `n64js` and `n64demos` are sibling directories.

The test verifies the boot signature, executes the graphics packets in
headless n64js, checks that
the displayed address changes every retrace and compares the active audio
buffers with the score through the loop boundary. Use the browser to check
the actual pixels and sound. The headless renderer discards pixels.

## How it fits a frame

- The R4300 bends a pair of seven-rib wings, projects them and the tail
  through a perspective camera, and emits triangle edge coefficients straight
  to the RDP. Facets are drawn in layers without a depth buffer. The tradeoff
  is approximate occlusion at grazing angles.
- The RDP loads five 384-pixel RGBA16 rows at once (3,840 bytes). It draws
  four rows and uses the fifth for bilinear filtering. Offsetting the texture
  coordinates animates the reflections. Small intensity masks supply the
  highlights and title.
- One command list ends in FullSync. The CPU polls the MI interrupt bits for
  DP completion and then a fresh VI retrace before swapping buffers. This
  also lets n64js skip the idle loop. The target is one new frame per
  NTSC retrace.
- A 120 BPM score plays from cartridge offset 2 MiB. PI fills two alternating
  RDRAM buffers, and AI plays them at approximately 24 kHz. Each 6,000-byte
  buffer holds a sixteenth of a second. Remaining DMA length gives the
  animation its clock. Playback wraps after 1,024 blocks.

| Physical RDRAM address | Contents |
| --- | --- |
| `0x000400` | Code and immutable artwork, ending before 1 MiB |
| `0x100000` | Uncached RDP command list |
| `0x180000`, `0x182000` | Stereo buffers |
| `0x200000`, `0x300000` | Two RGBA16 framebuffers |

## Further reading

nust64 supplies the [libdragon IPL3 bootloader](https://github.com/DragonMinded/libdragon/blob/trunk/boot/README.md).
n64js may log an unknown CIC code for this loader and fall back to 6102.
The cartridge test checks the IPL3 signature independently of that lookup.
The [libdragon triangle setup](https://github.com/DragonMinded/libdragon/blob/trunk/src/rdpq/rdpq_tri.c)
documents the RDP edge convention, and its
[audio driver](https://github.com/DragonMinded/libdragon/blob/trunk/src/audio.c)
describes the DMA carry quirk that determines buffer alignment.
