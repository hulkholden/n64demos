"""An original 32-bar stereo loop at 120 BPM. No samples or soundfonts."""
from pathlib import Path
import numpy as np

RATE = 24000
LENGTH = RATE * 64
dry = np.zeros((LENGTH, 2))
space = np.zeros_like(dry)
rng = np.random.default_rng(64)


def clock(duration):
    return np.arange(round(RATE * duration)) / RATE


def play(start, wave, pan=0., send=0.):
    # Let every decay cross the loop point, including the delay sends.
    i = (round(start * RATE) + np.arange(len(wave))) % LENGTH
    stereo = wave[:, None] * np.sqrt([1 - pan, 1 + pan])
    dry[i] += stereo
    space[i] += send * stereo


def omega(note):
    return 2 * np.pi * 440 * 2 ** ((note - 69) / 12)


def pad(start, chord):
    t = clock(3.5)
    env = np.sin(np.pi * t / 3.5) ** 2
    for i, note in enumerate(chord):
        for side in (-1, 1):
            phase = omega(note) * t * (1 + .002 * side)
            tone = np.sin(phase + .45 * np.sin(2 * phase + i + side * t))
            play(start - .56, .035 * tone * env, side * .73, .4)


def glass(start, note, velocity, pan):
    t = clock(1.8)
    phase = omega(note) * t
    attack = np.minimum(t * 220, 1)
    bell = np.sin(phase + 1.5 * np.exp(-11*t) * np.sin(2.01*phase))
    bell += .22 * np.sin(3.002*phase) * np.exp(-6*t)
    play(start, velocity * bell * attack * np.exp(-3.9*t), pan, .85)


def bass(start, note, duration):
    t = clock(duration)
    phase = omega(note) * t
    env = np.minimum(1, 90*t) * np.exp(-2*t) * np.minimum(1, 30*(duration-t))
    tone = np.sin(phase) + .38 * np.sin(2*phase) + .15 * np.sin(3*phase)
    play(start, .17 * tone * env)


def drums(start, act):
    for step in ([0] if act == 0 else [0, 3, 5] if act == 1 else [0, 2, 4, 6]):
        t = clock(.43)
        kick = np.sin(2*np.pi*(49*t - 2.4*np.exp(-42*t)))
        play(start + step/4, .38 * kick * np.exp(-12*t) * np.minimum(1, t*500))
    if act:
        t = clock(.34)
        for step in [2, 6]:
            noise = rng.normal(size=len(t))
            snare = .065 * (np.diff(noise, prepend=0) + np.sin(1120*t))
            play(start + step/4, snare * np.exp(-19*t), .12, .27)
        for step in range(1, 16, 2 if act == 2 else 4):
            hat = np.diff(rng.normal(size=len(t)+1))
            play(start + step/8, .031 * hat * np.exp(-48*t), .45*(-1)**(step//2), .15)


# D minor, B-flat major, F major, C suspended. Each chapter has a different
# bass movement and a different ordering of the notes in the glass part.
harmony = [
    (38, [53, 57, 60, 64]), (34, [53, 57, 60, 62]),
    (29, [53, 57, 64, 67]), (36, [55, 58, 62, 65]),
]
progression = [[0, 1, 2, 3], [1, 3, 0, 2], [0, 2, 1, 3], [1, 0, 3, 3]]
for bar in range(32):
    start = 2 * bar
    act = bar // 8
    root, chord = harmony[progression[act][bar % 4]]
    pad(start, chord)
    drums(start, act)
    bass(start, root, .95)
    bass(start + 1., root + (12 if act == 2 else 0), .7)
    if act:
        bass(start + 1.75, root + 7, .24)
    pattern = [[2, 1, 3, 0], [0, 2, 3, 1], [3, 2, 0, 1], [0, 1, 2, 3]][act]
    for j in range(4 if act == 0 else 8):
        note = chord[pattern[j % 4]] + (12 if j < 4 else 0)
        glass(start + j * (.5 if act == 0 else .25), note, .09 if j % 2 == 0 else .068,
              .54 * np.sin(j*2 + bar))
    if bar % 2 == 0:
        glass(start + .75, chord[3] + 19, .07, -.22)
    if bar % 8 == 7:
        t = clock(2.)
        swell = np.cumsum(rng.normal(size=len(t)))
        swell -= np.roll(swell, 12)
        play(start, .012 * swell * np.sin(np.pi * (t/2)**3)**2, -.22, .58)

# Dotted eighth ping-pong delay, with a wider, quieter halo behind it.
for tap in range(1, 7):
    echo = np.roll(space, 9000 * tap, axis=0)
    dry += .49**tap * (echo[:, ::-1] if tap % 2 else echo)
for tap in range(16):
    dry += .033 * np.roll(space, 1069 + tap*463, axis=0)
mix = .91 * np.tanh(1.83 * dry)
Path('target/music.pcm').write_bytes((mix * 32767).astype('>i2').tobytes())
