# N64 demos

A collection of AI-generated demos for the Nintendo 64. Each demo lives in
its own directory with the source code and instructions for building and
running it.

## Demos

- [Starwake](starwake/) ([Play in n64js](https://hulkholden.github.io/n64js/?demo=starwake))
  follows a celestial manta through four landscapes set to an original stereo score.
- [Solaris 64](solaris64/) ([Play in n64js](https://hulkholden.github.io/n64js/?demo=solaris64))
  is a 60 FPS four-act 3D synthwave demoscene production using direct hardware
  RDP rendering and a real-time 6-voice stereo synthesizer.
- [Abyss](abyss/) ([Play in n64js](https://hulkholden.github.io/n64js/?demo=abyss))
  dives into Mandelbrot, two Julia sets and the Newton fractal at 60 fps in
  n64js. The N64 CPU draws every pixel and the 64-second loop includes an
  original stereo score.
- [After Hours](afterhours/) ([Play in n64js](https://hulkholden.github.io/n64js/?demo=afterhours))
  takes you through a shifting first-person labyrinth of fluorescent corridors
  and surreal galleries. Contains flickering lights and brief flashes of static.

## Building all demos

```sh
python3 -m venv .venv
.venv/bin/python -m pip install -r requirements.txt
cargo +stable install nust64 --version 0.4.1 --locked
make PYTHON=.venv/bin/python
```

Each demo builds its ROM to `<demo>/build/*.z64`. Pushes to `main` and new
`v*` tags automatically build all demos listed in `manifest.json`, compress
them to `.z64.gz`, and publish them to GitHub Pages.
