"""Starwake / original score. 32 bars in B minor at 120 BPM.

Render cyclically so every echo, reverb tail and pickup crosses the loop.
The only sample data is generated here, including the percussion.
"""
from pathlib import Path

import numpy as np

rate = 24000
length = rate * 64
rng = np.random.default_rng(143)
tau = 2 * np.pi
pads, bass, melody, drums, air = np.zeros((5, 2, length))


def time(seconds):
    return np.arange(round(seconds*rate)) / rate


def hz(note):
    return 440 * 2**((note - 69)/12)


def add(bus, beat, signal, gain, pan=0):
    i = round(beat*rate/2) % length
    n = min(len(signal), length-i)
    for ch, level in zip(bus, [1-pan, 1+pan]):
        volume = gain * np.sqrt(level)
        ch[i:i+n] += signal[:n] * volume
        ch[:len(signal)-n] += signal[n:] * volume


def window(t, rise, fall):
    return np.minimum(1, t/rise) * np.minimum(1, (t[-1]-t)/fall)


def pad(beat, chord):
    t = time(2.8)
    for i, note in enumerate(chord):
        for side in (-1, 1):
            f = hz(note + .08*side + .014*i)
            phase = tau*f*t + rng.uniform(0, tau) + .24*np.sin(tau*t*.88)
            rich = sum(np.sin(phase*k)/k**1.52 for k in range(1, 8))
            env = window(t, .45, .96) * np.exp(-.19*t)
            add(pads, beat-.24+i*.042, rich * env, .053, side*.71)


def glass(beat, note, gain, pan=0, duration=.82):
    t = time(duration)
    phase = tau*hz(note)*t
    bell = np.sin(phase + 1.8*np.sin(phase*2.001)*np.exp(-25*t))
    bell += .35*np.sin(phase*3.004)*np.exp(-10*t) + .12*np.sin(phase*5.01)
    env = window(t, .003, .22) * np.exp(-4.8*t/duration)
    add(melody, beat, bell * env, gain, pan)


def lead(beat, note, beats):
    t = time(beats*.50+.23)
    env = window(t, .045, .27)
    vib = .28*np.sin(tau*5.4*t)*np.minimum(1, t/.35)
    for side in (-1, 1):
        p = tau*hz(note+side*.06)*t + vib + .64*np.exp(-45*t)
        wave = np.sin(p+.35*np.sin(2*p)) + .28*np.sin(2*p) + .14*np.sin(3*p)
        add(melody, beat, wave*env*np.exp(-.85*t), .11, .35*side)
    glass(beat, note+12, .062)


def low(beat, note, beats, level=1.):
    t = time(beats*.50)
    p = tau*hz(note)*t - .22*np.exp(-90*t)
    body = np.sin(p) + .39*np.sin(2*p) + .21*np.sin(3*p) + .15*np.sin(4*p)
    edge = sum(np.sin(k*p)/k for k in range(5, 16))
    wave = np.tanh(body + .94*edge*np.exp(-16*t))
    add(bass, beat, wave * window(t, .009, .055), .36*level)


def kick(beat, gain):
    t = time(.4)
    p = tau*(49*t-2.25*np.exp(-42*t)-.22*np.exp(-350*t))
    drum = np.tanh(1.55*np.sin(p)) + .18*rng.normal(size=len(t))*np.exp(-330*t)
    add(drums, beat, drum * np.exp(-10*t)*window(t, .001, .1), gain)


def hat(beat, decay, gain, pan):
    t = time(.28)
    noise = rng.normal(size=len(t))
    noise = noise-np.roll(noise, 1)
    add(drums, beat, noise*np.exp(-decay*t)*window(t, .001, .04), gain, pan)


def snare(beat, gain):
    t = time(.39)
    rattle = rng.normal(size=len(t))
    rattle -= .76*np.roll(rattle, 2)
    ring = np.sin(tau*(185*t-.53*np.exp(-74*t)))
    sound = ring*np.exp(-23*t) + .48*rattle*np.exp(-15*t)
    add(drums, beat, sound*window(t, .001, .09), gain)
    for i in [0, 1, 2]:
        hat(beat+.018*i, 53, gain*.17, .48*(i-1))


def swell(beat):
    t = time(3.6)
    wind = rng.normal(size=len(t))
    wind = np.convolve(wind, np.hanning(14)/3, mode='same')
    env = np.exp(-np.abs(t-2.)*2.3) * window(t, .5, .4)
    wave = np.sin(tau*164*t + 197*t*t)
    add(air, beat-4., (wind+.24*wave)*env, .109, -.44)
    add(air, beat-3.971, (wind-.24*wave)*env, .084, .55)


# Bass root and close voicing above it. Inversions keep the upper voices moving
# by step, while a separate melody trades phrases with the repeating plucks.
chords = {
    "b": (35, [54, 57, 61, 62, 66]),
    "g": (31, [55, 59, 62, 66, 69]),
    "d": (38, [54, 57, 61, 64, 69]),
    "a": (33, [52, 57, 59, 61, 64]),
    "e": (40, [55, 59, 62, 66, 71]),
    "f": (30, [54, 58, 61, 64, 70]),
}
changes = "bgdaegaf" "gbdagbaf" "bgebgdaf" "gdabegaa"
patterns = [[0, 2, 4, 1, 3, 2, 4, 1], [1, 3, 2, 4, 0, 2, 4, 2]]
for bar, name in enumerate(changes):
    beat = bar*4
    root, chord = chords[name]
    act = bar//8
    pad(beat, chord)
    for j, index in enumerate(patterns[bar%2]):
        if (bar<4 and j%2) or (bar>=30 and j>3):
            continue
        offset = j*.5 + .028*(j%2)
        glass(beat+offset, chord[index]+12, [.104, .065, .096, .06][act],
              .65*np.sin(j*2.4))
        if act==2:
            glass(beat+offset+.25, chord[4-index]+12, .05, .54*np.cos(j*2.4))
    if act in (1, 2):
        for offset, note, duration in [(0, root, .85), (1, root, .46), (1.5, root+12, .4),
                                      (2, root, .72), (2.75, root+7, .22), (3.5, root, .44)]:
            low(beat+offset, note, duration)
    else:
        low(beat, root, 2.7, .78)
        low(beat+3, root+7, .84, .62)
    if bar in [7, 15, 23, 31]:
        swell(beat+4)
    if bar<4 or bar>=30:
        kick(beat, .42)
        continue
    for b in range(4):
        if bar%8==7 and b==3:
            for j in range(3):
                snare(beat+3+j*.25, .085+.04*j)
            break
        if act in [1, 2] or b==0:
            kick(beat+b, .61)
        if b%2==1 and act in [1, 2] or b==2 and act in [0, 3]:
            snare(beat+b, .275)
        hat(beat+b+.5, 19, .058, .26)
        if act in [1, 2]:
            hat(beat+b, 53, .035, -.35)
            hat(beat+b+.78, 87, .022, -.5)
    if act in (1, 2) and bar%2:
        kick(beat+2.75, .39)

# Long singing line above the quicker glass mallets.
hook = [(0, 71, 1.36), (1.5, 74, .47), (2, 78, 1.5), (4, 76, .72),
        (4.75, 74, .6), (5.5, 71, 1.5), (7.5, 69, .48),
        (8, 73, 1.42), (9.5, 74, .4), (10, 69, 1.8),
        (12, 71, .7), (12.75, 73, .65), (13.5, 76, 1.42)]
for start in [32, 96]:
    for b, n, d in hook:
        lead(start+b, n, d)
answer = [(0, 79, 1.4), (1.5, 78, .5), (2, 74, 1.3), (3.5, 71, .42),
          (4, 78, 1.45), (5.5, 74, 1.55), (7, 76, .85),
          (8, 73, 1.44), (9.5, 71, .46), (10, 69, 1.45),
          (12, 70, 1.38), (13.5, 73, .49), (14, 76, .82)]
for b, n, d in answer:
    lead(48+b, n, d)
for start, notes in [(0, [78, 74, 76, 73]), (16, [71, 74, 73, 70]),
                     (64, [71, 74, 76, 78]), (80, [79, 81, 83, 82]),
                     (112, [79, 78, 76, 73])]:
    for j, n in enumerate(notes):
        glass(start+4*j, n, .21, 0, 2.9)
        glass(start+4*j+1.5, n-12, .15, -.35, 1.9)
        if start>=64:
            lead(start+4*j, n, 2.6)

# A dotted-eighth ping-pong delay and a diffuse stereo reverb. Circular
# convolution keeps the start from sounding drier than the end.
for i in (1, 2, 4):
    melody += .38**i * np.roll(melody[::-1] if i==1 else melody, round(.375*i*rate), axis=1)
send = pads*.6 + melody*.79 + drums*.22 + air*.5
t = time(3.)
for side in range(2):
    ir = rng.normal(size=len(t))*np.exp(-2.6*t)*window(t, .06, .7)
    ir = np.convolve(ir, np.hanning(9)/4, mode='same')
    ir /= np.linalg.norm(ir)
    air[side] += .55*np.fft.irfft(np.fft.rfft(send[side])*np.fft.rfft(ir, length))
duck = 1-.53*np.exp(-13*(time(64)%.5))
mix = (pads + bass)*duck + melody + drums + air
mix = .94*np.tanh(mix*1.23)
dest = Path("target")
dest.mkdir(exist_ok=True)
(dest / "music.pcm").write_bytes(np.round(32767*mix.T).astype(">i2").tobytes())
