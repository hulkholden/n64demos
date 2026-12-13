"""After Hours • deterministic texture and foley bank. Python standard library only."""
import math
import wave
from math import exp, sin, pi, sqrt
from pathlib import Path
from random import Random
from struct import pack

from decals import EXTRA
from furniture import compile_models

rng = Random(4167)
blob = bytearray()
for i in range(1024):
    blob += pack(">f", sin(2*pi*i/1024))


def texture(func, width=64):
    for y in range(4096 // width):
        for x in range(width):
            blob.append(max(0, min(255, round(func(x, y)))))


def noise(scale):
    return scale * (rng.random() + rng.random() - 1)


def grain(period):
    grid = [[noise(1) for _ in range(64//period+2)] for _ in range(64//period+2)]

    def sample(x, y):
        i, u = divmod(x, period)
        j, v = divmod(y, period)
        a = grid[j][i]*(period-u) + grid[j][i+1]*u
        b = grid[j+1][i]*(period-u) + grid[j+1][i+1]*u
        return (a*(period-v)+b*v)/(period*period)
    return sample


fine, mid, cloud = map(grain, [2, 6, 14])


def paper(x, y):
    # Repeating broken chevrons woven into the paper. The bottom five
    # lines are skirting, its rolled lip and the contact shadow.
    if y >= 59:
        return [95, 140, 68, 59, 28][y-59] + noise(6)
    dx = abs(x%8 - 4)
    leaf = (y + dx + (x//8%2)*3) % 7
    v = [185, 240, 222, 208, 231, 231, 228][leaf]
    if dx == 0:
        v -= 31
    if x%16 == 0:
        v -= 22
    v += 14*mid(x,y) + 20*cloud(x,y) + noise(13)
    # Capillary staining, coving, diffuse falloff down the wall.
    v -= max(0, y-50+7*mid(x,y))*4
    return v*(0.76+0.24*sin(pi*(y+12)/73)) * (0.62 if y == 0 else 1)


def carpet(x,y):
    v = 182 + noise(61) + 26*fine(x,y) + 25*mid(x,y) + 28*cloud(x,y)
    if (x + y//2)%3 == 0:
        v -= 16
    return v


def ceiling(x,y,lit):
    dx, dy = abs(x-31.5), abs(y-31.5)
    v = 155 + noise(20) + 12*cloud(x,y)
    if x%16 == 0 or (y+8)%16 == 0:
        v = 60
    elif x%16 == 1 or (y+8)%16 == 1:
        v += 32
    if lit != 0:
        # Recessed troffer with paired diffusers and reflector baffles.
        if dx < 16 and dy < 8:
            if dx > 14 or dy > 6:
                return 47 if dx > 15 or dy > 7 else 135
            if lit < 0:
                return 98 if dy > 1 and dy < 5 else 70
            if dx > 13 or dy > 5 or dy < 1:
                return 187
            return 255 if x%5 else 242
        if lit > 0:
            v = v*0.94 + 89*exp(-0.11*max(0, dx-16) - 0.13*max(0,dy-8))
    elif x//16 == 1 and (y+8)//16 == 1:
        v = 44 if y%2 else 98
    # Brown-edged leak across two adjacent tiles.
    delta = math.hypot((x-17)*0.65, y-56) + fine(x,y) + 2*mid(x,y)
    if delta < 5.5:
        v -= 18 if delta < 4 else 40
    return v


texture(paper)  # 0
texture(carpet)
for lamp in (0, 1, -1):
    texture(lambda x,y: ceiling(x,y,lamp))
texture(lambda x,y: 146*((x/63-0.5)**2*2+(y/63-0.5)**2*2)**1.45 + noise(7))  # 5
texture(lambda x,y: 230*exp(-4*((x/31.5-1)**2+(y/31.5-1)**2)))  # 6 glow

# A tiny signwriter's alphabet. Columns, top bit first.
letters = {
    'A':[63,72,72,72,63], 'F':[127,72,72,72,64], 'T':[64,64,127,64,64],
    'E':[127,73,73,73,65], 'R':[127,72,76,74,49], 'H':[127,8,8,8,127],
    'O':[62,65,65,65,62], 'U':[126,1,1,1,126], 'S':[49,73,73,73,70],
    'X':[99,20,8,20,99], 'I':[65,65,127,65,65], ' ':[0]*5,
}


def glyph(word,x,y,pitch=6):
    i, col = divmod(x,pitch)
    return (0 <= y < 7 and 0 <= i < len(word) and col < 5
            and letters[word[i]][col] & (64>>y))


def title(x,y):
    return 255 if glyph('AFTER HOURS',x-6,(y-1)//2,11) else 0


texture(title,128)  # 7


def lift(x,y):
    # Brushed lift doors, reveal, call plate, black stone threshold.
    if y < 3 or x < 3 or x > 60:
        return 32 if x in [2,61] or y==2 else 120
    if y > 61:
        return 54
    if y < 10:
        if 27 <= x <= 36 and 4 <= y <= 8:
            return 245 if abs(x-31)==7-y and y < 8 else 23
        return 140
    if x < 7 or x > 56:
        return 208 if x in (5,58) else 98
    if x in (7,31,56) or y == 10:
        return 18
    return 111+noise(14)+39*sin(0.16*x+0.05*y)+17*sin(0.3*x)


texture(lift)  # 8


def eye(x, y):
    dx, dy = x-31.5, y-31.5
    r = math.hypot(dx,dy)
    t = math.atan2(dy,dx)
    if abs(dy) > 17*(1-(dx/31)**2):
        return 11+noise(10)
    if (dx-6)**2 + (dy+6)**2 < 6:
        return 255
    if r < 6:
        return 0
    if r < 14:
        return 103 + 37*sin(t*52)+noise(60) if r < 13 else 12
    return 228-0.15*r*r+noise(12)


texture(eye)  # 9
texture(lambda x,y: (198+noise(155))*(0.52 if y%3 else 1) if 2<x<61 and 4<y<60 else 32)  # 10
texture(lambda x,y: 255-215*exp(-4*((x/31.5-1)**2+(y/31.5-1)**2)))  # 11

# RGBA16 sign plates. Pictogram arrows are part of the world, never a HUD.
def plate(direction,x,y):
    arrow = False
    if direction:
        dx, dy = x-49, y-15
        if direction == 1:
            dx,dy = -dy,dx
        elif direction == 2:
            dx = -dx
        arrow = (-8 <= dx <= 7 and abs(dy) <= 1 or
                 0 <= dx <= 8 and abs(abs(dy)-(8-dx)) <= 2)
    if min(x,y,63-x,31-y) < 2:
        return 0x2128
    if glyph('EXIT',((x-(3 if direction else 9))*2)//(3 if direction else 4),
             (y-6)//3) or arrow:
        return 0xfffe
    return 0x130c if direction else 0xd184


for direction in range(4):  # 12..15
    for y in range(32):
        for x in range(64):
            blob += pack(">H", plate(direction,x,y)|1)

# An emergency power outlet and a slatted air return.
texture(lambda x,y: (43 if (x//8 in (2,5) and y%28 in range(10,19)) else 217)
        if 3<x<60 and 3<y<60 else 106)
texture(lambda x,y: (38 if y%5 < 3 else 161) if 4<x<59 and 5<y<58 else 192)

# Build mono sources for the real-time stereo mixer at 24 kHz.
assert len(blob) == 4096*19
Path('target').mkdir(exist_ok=True)
letters.update(EXTRA)
compile_models(blob, glyph)
audio_start = len(blob)
rate = 24000


def pcm(data):
    for v in data:
        blob.extend(pack(">h", max(-32767,min(32767,int(v)))))


def step():
    # Soft carpet: rubber heel impact, short sole scrape, delayed toe.
    # Different resonances per take avoid a metronomic repeated sample.
    bass = body = grit = edge = 0
    pitch = 1 + noise(0.12)
    offset = 0.099 + noise(0.017)
    for n in range(8400):
        t = n/rate
        white = noise(1)
        grit += 0.40*(white-grit)
        edge += 0.15*(grit-edge)
        body += 0.069*(edge-body)
        bass += 0.046*(body-bass)
        contact = min(t*320,1)*exp(-t*32)
        toe = exp(-((t-offset)*33)**2)
        swish = exp(-((t-offset*1.42)*26)**2)
        heel = sin(2*pi*pitch*(66*t+1.4*(1-exp(-t*62))))
        thud = 4600*heel + 29000*bass + 16000*body + 4100*edge
        yield (thud*contact + (15500*bass + 4400*body + 1150*edge)*toe
               + (730*edge+530*grit)*swish + 650*edge*exp(-t*17))


def hum():
    wind = 0
    for n in range(rate*3):
        t = n/rate
        a = 2*pi*t
        wind = 0.956*wind+noise(230)
        buzz = sum(sin(a*f+i)*level for i,(f,level) in enumerate(
            [(60,1090),(120,920),(180,415),(240,212),(360,174),(600,89),(960,49)]))
        yield 1.12*buzz+wind+sin(121*a)*172+sin(59*a)*315


def switch():
    # Quiet plastic pocket-light switch, independent of the room lights.
    for n in range(960):
        t = n/rate
        yield (noise(1800) + 1200*sin(2*pi*940*t))*exp(-t*174)


def starter(name):
    with wave.open(f'samples/{name}.wav', 'rb') as f:
        if (f.getnchannels(), f.getsampwidth(), f.getframerate()) != (1, 2, rate):
            raise ValueError(f'{name} must be 24 kHz mono 16-bit PCM')
        samples = f.readframes(f.getnframes())
    # The R4300 reads signed big-endian halfwords directly from the bank.
    start = (len(blob)-audio_start)//2
    blob.extend(samples[i ^ 1] for i in range(len(samples)))
    return f'{start}..{start+len(samples)//2}'


pcm(hum())
for i in range(4):
    pcm(step())
pcm(switch())
pcm([sin(x*pi/512)*32760 for x in range(1024)])
starters = [starter(name) for name in ('TRP-574100', 'mmaruska-232447')]
Path('target/starters.rs').write_text(
    f'const BASE: usize = {audio_start};\n'
    'const STARTERS: [core::ops::Range<usize>; 2] = [' + ', '.join(starters) + '];\n')
Path('target/assets.bin').write_bytes(blob)


# Sculta's OBJ export is tiny. Keep it alongside the source so a normal
# build only needs Python. Tessellate the bevel caps into fans.
points, faces = [], []
for line in Path('chair.obj').read_text().splitlines():
    fields = line.split()
    if fields[0] == 'o':
        seat = fields[1] in ['seat', 'back']
    elif fields[0] == 'v':
        x,y,z = map(float,fields[1:])
        points.append(f'({x:.4f},{z-48:.4f},{y:.4f})')
    elif fields[0] == 'f':
        poly = [int(i)-1 for i in fields[1:]]
        for i in range(1,len(poly)-1,2):
            face = [poly[0],poly[i],poly[i+1],poly[min(i+2,len(poly)-1)]]
            faces.append(f'({face},{str(seat).lower()})')

mesh = f'const POINTS:[(f32,f32,f32);{len(points)}]=[' + ','.join(points) + '];\n'
mesh += 'const FACES:&[([usize;4],bool)]=&[' + ','.join(faces) + '];\n'
Path('target/chair.rs').write_text(mesh)
