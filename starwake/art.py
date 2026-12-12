"""Draw four skies, the title lettering and light textures in cartridge formats."""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

out = Path("target")
out.mkdir(exist_ok=True)
rng = np.random.default_rng(764)
W, H = 384, 250
Y, X = np.mgrid[:H, :W]
TAU = 2 * np.pi


def noise(w, h):
    im = Image.fromarray(rng.standard_normal((h, w)).astype('f'))
    return np.asarray(im.resize((W, H), Image.Resampling.BICUBIC))


def field(w, h, decay=.58):
    return sum(noise(w << i, h << i) * decay**i for i in range(5))


def rgb(mask, colour):
    return mask[..., None] * np.array(colour)


def mix(src, dst, k):
    return src + (dst - src) * np.clip(k, 0., 1.)[..., None]


def ramp(stops):
    y, colours = zip(*stops)
    return np.stack([np.interp(Y, y, c) for c in zip(*colours)], -1)


def glow(x, y, w, h, colour):
    return rgb(np.exp(-((X-x)/w)**2 - ((Y-y)/h)**2), colour)


def stars(image, n):
    for i in range(n):
        x, y = rng.integers(W), rng.integers(H)
        c = rng.uniform(.2, 1.) * np.array([165, 198, 243])
        if i < 18:
            image += glow(x, y, 4, 4, c*.35)
            image += glow(x, y, 5, .42, c*.72) + glow(x, y, .45, 5, c*.65)
        image[y, x] += c
    return image


def planet(image, x, y, radius, dark, sun, tilt, rings):
    u, v = (X-x)/radius, (Y-y)/radius
    r = np.hypot(u, v)
    z = np.sqrt(np.maximum(0, 1-r*r))
    light = np.maximum(0, -.86*u + .47*v - .32*z)
    belt = field(5, 62) + .8 * np.sin(36*(v-tilt*u + .13*z))
    atmosphere = np.exp(-abs(1-r)*9)
    image += rgb(atmosphere, np.array(sun)*.35)
    p = dark + rgb(light**.72, sun) * (1 + .12*belt[..., None])
    p += rgb((.14+light)*atmosphere**2, sun)
    p += rgb(np.clip(v+.3, 0, 1), (21, 14, 25))
    image = mix(image, p, (1-r)*radius+.5)
    if rings:
        t = (v - tilt*u) * 5.6
        d = np.hypot(u, t)
        density = np.interp(d, [1.17, 1.21, 1.23, 1.28, 1.44, 1.47, 1.50, 1.68,
                               1.70, 1.72, 1.84, 1.86, 2.1, 2.12, 2.14],
                            [0, .85, .1, .4, .78, 0, 1, .44, .85, 0, 0, .45, 0, .7, 0])
        density *= (.88 + .12*np.sin(d*63)) * ((r > 1) | (t > 0))
        image += rgb(density, (255, 197, 139))
    return image


def horizon(image, line, sun_x, palette, reflection, cliffs):
    # Layered ridgelines with steep spires and scattered lights on the coast.
    for i, col in enumerate(palette):
        h = np.abs(field(10+i*3, 3)[0]) * (6-i)
        h += (np.cos(np.arange(W)*.033 + i)+1) * 3
        for x in cliffs:
            h += (15+9*i) * np.exp(-abs((X[0]-x+i*6)/(22-6*i)))
        h *= 1-.94*np.exp(-((X[0]-sun_x)/42)**2)
        image = mix(image, np.array(col), Y-line+h)
        if i == 2:
            for j in rng.integers(0, W, 105):
                y = int(line-h[j])
                if h[j] > 7 and rng.random() < .3:
                    image[y-rng.integers(3, 15):y+1, j:j+2] = col
                if h[j] > 3:
                    image[y+rng.integers(0, 3), j] = (237, 150, 91)
    # Project the sky onto a rippled surface. Animated S offsets are added by
    # the RDP independently for each band of water.
    d = np.maximum(0, Y-line)
    ripple = field(7, 190)
    y = line - 4 - d*.82 + (3+.18*d)*ripple
    water = image[np.clip(y.astype(int), 0, line), X]
    water = water * np.array([.67, .66, .83]) + [1, 6, 16]
    shine = np.exp(-((X-sun_x+ripple*14)/(9+.19*d))**2)
    water += rgb(shine*np.clip(ripple+.4, .08, 1), reflection)
    water += rgb(np.maximum(0, ripple-1.5), [22, 28, 38])
    water *= (1-.008*d[..., None])
    image = mix(image, water, Y-line+1)
    image += glow(sun_x, line-2, 61, 5, reflection)
    return image


def shoals():
    im = ramp([(0, (4, 6, 33)), (55, (16, 46, 91)), (109, (38, 136, 158)),
               (132, (240, 136, 124)), (148, (254, 190, 105))])
    dust = field(6, 9)
    band = Y-113 + X*.3 + 10*dust
    im += rgb(np.exp(-(band/30)**2)*(.64+.24*dust), (3, 92, 108))
    im = stars(im, 530)
    im = planet(im, 263, 69, 43, (13, 27, 69), (239, 155, 91), -.33, True)
    im = planet(im, 85, 53, 9, (20, 52, 86), (133, 173, 171), 0, False)
    im += glow(116, 136, 64, 39, (152, 59, 32))
    im += glow(116, 146, 23, 14, (218, 206, 139))
    streak = np.maximum(0, field(5, 80) - .66) * np.exp(-((Y-120)/23)**2)
    im += rgb(streak, (56, 35, 27))
    return horizon(im, 151, 116, [(126, 74, 107), (49, 42, 88), (12, 19, 52)],
                   (253, 159, 83), [21, 68, 226, 327, 374])


def sundown():
    im = ramp([(0, (19, 5, 47)), (60, (104, 20, 105)), (112, (237, 49, 97)),
               (141, (255, 131, 56)), (160, (255, 216, 99))])
    im += rgb(field(7, 9), [13, 2, 8])
    im = stars(im, 370)
    im += glow(125, 102, 97, 87, (128, 52, 11))
    r = np.hypot(X-125, Y-102)
    im = mix(im, np.array([255, 242, 164]), 59.5-r)
    im += rgb(np.exp(-((r-68)/.7)**2), (112, 60, 61))
    im += rgb(np.exp(-((r-73)/.54)**2), (80, 37, 44))
    im = mix(im, np.array([188, 35, 85]), (field(5, 65)-.26).clip(0, .86)
             * np.exp(-((Y-114)/32)**2))
    im = mix(im, np.array([49, 14, 73]), 16.5-np.hypot(X-92, Y-77))
    return horizon(im, 158, 134, [(185, 45, 82), (94, 20, 79), (24, 6, 46)],
                   (252, 94, 39), [5, 47, 239, 279, 361])


def vortex():
    x, y = X-192, Y-125
    r, a = np.hypot(x, y), np.arctan2(y, x)
    fog = field(7, 6)
    whirl = np.sin(4*a + r*.079 + .68*fog)
    im = np.zeros((H, W, 3)) + [5, 3, 31]
    im += rgb(np.exp(-((r-77)/55)**2) * (1.2+.35*fog+.61*whirl), (3, 47, 94))
    im += rgb(np.exp(-((r-49-5*whirl-3*fog)/7)**2), (17, 115, 133))
    im += rgb(np.exp(-((r-28)/3)**2), (151, 255, 220))
    im += rgb(np.maximum(0, fog+whirl-.7), (23, 11, 34))
    return stars(im, 1150)


def morning():
    im = ramp([(0, (36, 22, 92)), (69, (126, 110, 209)), (117, (255, 155, 151)),
               (148, (255, 236, 173)), (216, (137, 66, 151)), (250, (56, 36, 104))])
    im = stars(im, 300)
    im = planet(im, 242, 63, 57, (96, 80, 176), (210, 141, 110), .36, False)
    im = planet(im, 157, 52, 15, (102, 86, 166), (243, 179, 148), .2, False)
    im += glow(139, 148, 85, 59, (98, 83, 44))
    for i in range(5):
        f = field(9, 20)
        ridge = Y-141-24*i + 7*f + 37*np.cos(.02*X+i*.7)
        clouds = rgb(np.exp(-abs(ridge)/15), (84, 55, 52))
        clouds += rgb(f, (13, 8, 9)) + [208-41*i, 119-22*i, 176-17*i]
        im = mix(im, clouds, ridge*.32)
    return im + glow(164, 128, 81, 19, (131, 101, 47))


def title():
    # Bespoke monoline lettering. Draw at 4x for subpixel strokes in I8.
    letters = {
        "S": [[(15, 1), (4, 1), (1, 4), (1, 6), (4, 9), (12, 9), (15, 12),
               (15, 14), (12, 17), (1, 17)]],
        "T": [[(0, 1), (16, 1)], [(8, 1), (8, 18)]],
        "A": [[(0, 18), (8, 1), (16, 18)], [(5, 13), (11, 13)]],
        "R": [[(1, 18), (1, 1), (12, 1), (15, 4), (15, 7), (12, 10), (1, 10)],
              [(8, 10), (16, 18)]],
        "W": [[(-2, 0), (3, 17), (8, 6), (13, 17), (18, 0)]],
        "K": [[(1, 0), (1, 18)], [(15, 0), (1, 11)], [(7, 7), (16, 18)]],
        "E": [[(16, 1), (1, 1), (1, 17), (16, 17)], [(1, 9), (13, 9)]],
    }
    im = Image.new("L", (224*4, 32*4))
    pen = ImageDraw.Draw(im)
    for i, c in enumerate("STARWAKE"):
        for path in letters[c]:
            pen.line([((13+i*26+x)*4, (2+y)*4) for x, y in path], 255, 9, joint="curve")
    pen.polygon([(448, 88), (462, 104), (448, 120), (434, 104)], 255)
    for s in [-1, 1]:
        pen.line([(448+s*30, 104), (448+s*237, 104)], 242, 3)
    return im.resize((224, 32), Image.Resampling.LANCZOS)


if __name__ == "__main__":
    with (out / "skies.bin").open("wb") as f:
        for paint in [shoals, sundown, vortex, morning]:
            im = np.clip(paint(), 0, 255)
            # Correlated dither prevents colour banding in RGBA5551.
            r, g, b = np.moveaxis((im*(31/255) + rng.random((H, W, 1))).astype(int), 2, 0)
            packed = (r << 11) | (g << 6) | (b << 1) | 1
            f.write(packed.astype(">u2").tobytes())
            Image.fromarray(im.astype("uint8")).save(out / (paint.__name__ + ".png"))
    (out / "logo.i8").write_bytes(title().tobytes())
    y, x = np.mgrid[-16:16, -16:16] + .5
    halo = np.exp(-np.hypot(x, y)*.24)
    flare = halo + (np.exp(-abs(x)*2.8) + np.exp(-abs(y)*2.8))*np.exp(-np.hypot(x, y)*.14)
    (out / "flare.i8").write_bytes((255*np.clip(flare*1.45, 0, 1)).astype("uint8").tobytes())
    (out / "sin.bin").write_bytes(np.sin(TAU*np.arange(2048)/2048).astype(">f4").tobytes())
