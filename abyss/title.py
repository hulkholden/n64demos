"""Rasterise the opening wordmark to a sparse list of covered pixels."""
from pathlib import Path
import numpy as np

# 32-pixel advance. Draw S twice.
glyphs = [
    [[(0, 22), (10, 0), (20, 22)], [(9, 16), (11, 16)]],
    [[(0, 0), (13, 0), (17, 4), (17, 7), (14, 10), (6, 10)],
     [(0, 6), (0, 22), (14, 22), (18, 18), (18, 14), (14, 10)]],
    [[(0, 0), (10, 12), (20, 0)], [(10, 12), (10, 22)]],
    [[(17, 0), (4, 0), (0, 4), (0, 7), (4, 11), (14, 11),
      (18, 15), (18, 18), (14, 22), (0, 22)]],
]
y, x = np.mgrid[-4:27, -8:156]
ink = np.zeros_like(y, dtype=float)
for i, strokes in enumerate(glyphs + glyphs[-1:]):
    for path in strokes:
        for (a, b), (c, d) in zip(path, path[1:]):
            u, v = x - a - i*32, y - b
            dx, dy = c - a, d - b
            t = np.clip((u*dx + v*dy) / (dx*dx + dy*dy), 0, 1)
            r = np.hypot(u - t*dx, v - t*dy)
            ink = np.maximum(ink, np.clip(1.65 - r, 0, 1))
mask = ink > 0
words = ((y[mask]+4)*320 + x[mask]+8)*256 + (ink[mask]*255).astype(int)
Path('target/title.bin').write_bytes(words.astype('>u4').tobytes())
