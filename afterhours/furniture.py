"""Compile the office props into culled quads and collision rectangles.

Dimensions are centimetres. +Y is up, the player approaches from -Z.
Each maker builds the initial object and its one possible unseen change.
"""
from math import cos, sin, tau, sqrt
from pathlib import Path

from decals import Plates, WHITE, INK, RED, GOLD, STEEL, GLASS, MINT

WOOD = 0x915435
CHROME = 0xcbd3d6
CREAM = 0xddd8c3
BLACK = 0x202122
RUST = 0xa04022


class Mesh:
    def __init__(self, plates, angle):
        self.c, self.s = cos(angle), sin(angle)
        self.plates = plates
        self.faces = []
        self.width = self.depth = 0

    def face(self, pts, colour, plate=None):
        pts = [(x*self.c + z*self.s,y,z*self.c - x*self.s) for x,y,z in pts]
        a,b,c = pts[:3]
        x,y,z = (i-j for i,j in zip(b,a))
        u,v,w = (i-j for i,j in zip(c,a))
        nx,ny,nz = y*w-z*v, z*u-x*w, x*v-y*u
        length = sqrt(nx*nx+ny*ny+nz*nz)
        assert length > 0
        nx,ny,nz = nx/length, ny/length, nz/length
        dist = nx*a[0]+ny*a[1]+nz*a[2]
        # Fluorescent key from above, soft fill on vertical surfaces.
        light = 0.75 + ny*0.34 - nx*0.13 - nz*0.14
        rgb = sum(min(255, round(((colour>>s)&255)*light)) << s for s in (0,8,16))
        corners = [[round(i) for i in p] for p in pts]
        if len(corners)==3:
            corners.append(corners[2])
        self.width = max(self.width, *(abs(p[0]) for p in corners))
        self.depth = max(self.depth, *(abs(p[2]) for p in corners))
        tex = self.plates(plate) if plate else 'FLAT'
        self.faces.append(f'Face{{corners:{corners},plane:[{nx:.5f},{ny:.5f},{nz:.5f},{dist:.4f}],colour:{rgb},texture:{tex}}}')

    def panel(self, x,y,z,w,h,colour,plate=None):
        self.face([(x-w/2,y+h,z),(x+w/2,y+h,z),(x+w/2,y,z),(x-w/2,y,z)],colour,plate)

    def shell(self, rings, colour):
        for bottom,top in zip(rings,rings[1:]):
            for i in range(len(top)):
                self.face([top[i-1],top[i],bottom[i],bottom[i-1]],colour)
        for ring in (rings[0], list(reversed(rings[-1]))):
            if ring[0][1] <= 0:
                continue
            for i in range(1,len(ring)-1,2):
                self.face([ring[0],ring[i],ring[i+1],ring[min(i+2,len(ring)-1)]],colour)

    def box(self, x,y,z,w,h,d,colour,top=None):
        def corners(y,w,d):
            return [(x+i*w/2,y,z+j*d/2) for i,j in [(-1,-1),(1,-1),(1,1),(-1,1)]]
        self.shell([corners(y,w,d),corners(y+h,*(top or (w,d)))],colour)

    def round(self,x,z,profile,colour,n=8):
        self.shell([[(x+sin(i*tau/n)*r,y,z-cos(i*tau/n)*r) for i in range(n)]
                    for y,r in profile],colour)

    def legs(self, x,y,z,w,h,d,size,colour):
        for a in (-1,1):
            for b in (-1,1):
                self.box(x+a*w/2,y,z+b*d/2,size,h,size,colour)

    def emit(self):
        assert self.width < 110 and self.depth < 110
        return ('Model{faces:&[\n'+',\n'.join(self.faces)+
                f'],size:({self.width/320:.5f},{self.depth/320:.5f})}}')


def cooler(m, changed):
    m.box(0,0,0,43,6,43,INK)
    m.box(0,6,0,42,95,42,0xe6e9df)
    m.box(0,49,-21,34,34,3,0x5c6a72)
    m.box(0,47,-24,38,4,14,STEEL)
    for x,col in [(-9,RED),(9,0x1758aa)]:
        m.box(x,71,-26,6,10,9,col)
        m.box(x,68,-29,4,5,4,WHITE)
    m.round(0,0,[(101,19),(105,18)],GLASS)
    if not changed:
        m.round(0,0,[(105,7),(110,8),(118,17),(147,17),(150,14)],0x629ec0,10)
        for y in (121,139,145):
            m.round(0,0,[(y,18),(y+2,18)],0x97c8d9,10)
        m.panel(-5,124,-17,3,12,0xbce3f4)


def cabinet(m, changed):
    m.box(0,0,0,66,151,70,0x656b68)
    for i in range(4):
        y = 4+i*36
        z = -65 if i==2 and not changed else -37
        if z < -40:
            m.box(0,y+1,-49,54,19,30,0x858a7d)
            for j in range(4):
                m.box(0,y+17,-40-j*6,48,16+j%2*3,3,(GOLD,CREAM,MINT,WHITE)[j])
        m.box(0,y,z,62,34,4,0xa2a694)
        m.box(0,y+12,z-3,22,5,4,INK)
        m.panel(0,y+21,z-3,19,8,WHITE)


def copier(m, changed):
    m.box(0,0,0,75,9,62,BLACK)
    m.box(0,9,0,86,64,70,CREAM)
    for y in (12,34,53):
        m.box(0,y,-36,80,17,3,0xc3c5b7)
        m.box(0,y+9,-38,25,5,4,GLASS)
    m.box(0,73,8,80,22,48,INK)
    m.box(0,94,0,89,10,74,CREAM)
    m.box(0,104,0,87,4,70,GLASS)
    m.box(0,108,4,84,8,62,WHITE)
    m.box(21,105,-35,36,6,16,STEEL)
    m.box(16,111,-35,18,1,11,MINT)
    m.box(32,111,-35,5,2,5,RED)
    m.box(-55,79,0,28,4,48,GLASS)
    m.box(-53,83,0,32,8 if changed else 1,39,WHITE)
    m.box(6,116,0,57,8,43,0xb3bbaf)


def chairs(m, changed):
    # Reuse the Sculta export at its real scale. Nest successive seats
    # forward and stagger the steel legs as they clear the backrests.
    points = []
    for line in Path('chair.obj').read_text().splitlines():
        kind,*v = line.split()
        if kind=='o':
            plastic = v[0] in ('seat','back')
        if kind=='v':
            x,z,y = map(float,v)
            points.append((x,y,z))
        if kind=='f':
            poly = [points[int(i)-1] for i in reversed(v)]
            for n in range(3 if changed else 5):
                col = (0x275b75 if n%2 else 0x457c89) if plastic else STEEL
                p = [(x*(1+n*0.055),y+12*n,z+13-7*n) for x,y,z in poly]
                for i in range(1,len(p)-1,2):
                    m.face([p[0],*p[i:i+3]],col)


def boxes(m, changed):
    cartons = [(-33,0,0,62,56,54),(35,0,6,69,49,65),
               (-26,56,2,61,42,50),(34,49,0,50,36,43),(0,98,2,55,32,41)]
    for i,(x,y,z,w,h,d) in enumerate(cartons[:-1] if changed else cartons):
        m.box(x,y,z,w,h,d,0xc39862 if i%2 else 0xb68757)
        m.box(x,y+h-1,z,11,2,d+2,0xecd198)
        m.panel(x,y+h-11,z-d/2-1,11,11,0xe4c084)
        m.panel(x+5,y+6,z-d/2-1,26,13,0xffffff,'parcel')


def vending(m, changed):
    m.box(0,0,0,92,10,75,INK)
    m.box(0,10,0,102,183,84,0xb52a23)
    m.box(0,191,0,102,4,84,0x672720)
    m.panel(0,142,-43,96,45,0xffffff,'soda')
    m.panel(0,72,-43,94,65,0xffffff,'empty' if changed else 'drinks')
    m.box(-5,28,-43,68,24,4,INK)
    m.box(-5,27,-47,68,4,9,STEEL)
    m.box(36,55,-44,17,13,5,GLASS)
    m.panel(36,61,-48,10,2,STEEL)
    for x in (-50,50):
        m.box(x,12,-43,3,177,5,0xe35940)


def palm(m, changed):
    m.round(0,0,[(0,18),(40,25),(45,26)],RUST)
    m.round(0,0,[(44,27),(49,27)],0xcf784a)
    m.round(0,0,[(49,24),(50,24)],0x382319)
    m.round(0,0,[(49,6),(135,3)],WOOD,6)
    for i in range(9 if changed else 15):
        a = i*2.4
        r = 28 + i%4*10
        y = 135 - i%5*9
        def leaf(f,w,h):
            return (r*f*cos(a)+w*sin(a),y+h,r*f*sin(a)-w*cos(a))
        for side in (1,-1):
            q = [leaf(0,0,0),leaf(0.58,side*10,18),leaf(1,0,-9),leaf(0.61,0,27)]
            m.face(q,0x507038)
            m.face(q[::-1],0x386134)


def janitor(m, changed):
    m.legs(5,0,13,50,8,32,8,BLACK)
    m.box(5,8,13,63,43,44,GOLD,(73,53))
    m.box(5,51,13,73,4,54,INK)
    m.box(22,54,15,4,102,4,WOOD)
    m.box(-13,53,14,29,21,32,0xc38b22)
    if not changed:
        for side in (-1,1):
            m.face([(-47,68,-28),(-5,68,-28),(-5,0,-28+side*20),(-47,0,-28+side*20)],GOLD)
        m.face([(-46,60,-32),(-6,60,-32),(-6,8,-47),(-46,8,-47)],0xffffff,'slip')
        m.box(-26,67,-28,39,5,6,BLACK)


def terminal(m, changed):
    m.legs(0,0,0,119,73,54,7,GLASS)
    m.box(0,73,0,142,6,75,WOOD)
    m.box(-7,79,7,62,14,47,CREAM)
    m.box(-7,93,7,55,44,42,0xd8d2bc,(50,37))
    m.panel(-7,100,-15,46,33,0xffffff,'sleep' if changed else 'screen')
    m.box(-7,79,-27,58,3,18,CREAM)
    for i in range(4):
        m.box(-7,82,-33+i*4,52,1,2,0x988d84)
    m.box(49,79,5,22,47,48,CREAM)
    m.panel(49,117,-20,17,3,INK)
    m.panel(52,86,-20,4,2,MINT)


def lockers(m, changed):
    m.box(0,0,0,119,183,48,GLASS)
    for x in (-40,0,40):
        colour = 0x89a1a0 if x else 0x739094
        m.box(x,6,-25,37,175,4,colour)
        for y in (19,149):
            m.panel(x,y,-28,25,18,0x99b3b5,None)
            for j in range(3):
                m.panel(x,y+j*5,-29,24,2,INK)
        m.box(x-11,92,-29,5,13,5,STEEL)
        if x or not changed:
            m.panel(x,134,-29,17,8,WHITE)
    if changed:
        m.box(-11,86,-32,8,8,5,RED)


def phone(m, changed):
    m.box(0,0,0,106,9,106,INK)
    m.box(0,9,0,97,199,97,0x9b1714)
    m.legs(0,8,0,97,207,97,9,0xc62722)
    m.box(0,9,-50,85,29,4,0xbb231f)
    m.panel(0,39,-51,79,165,0xffffff,'panes')
    for s in (-1,1):
        x = s*50
        m.face([(x,204,-40*s),(x,204,40*s),(x,39,40*s),(x,39,-40*s)],0xffffff,'panes')
        m.face([(56*s,233,-47*s),(56*s,233,47*s),(56*s,213,47*s),(56*s,213,-47*s)],0xffffff,'telephone')
    m.box(0,208,0,110,31,110,0xc62c26)
    m.panel(0,213,-56,95,20,0xffffff,'telephone')
    m.box(0,239,0,116,7,116,0x951716)
    m.box(0,246,0,112,16,112,0xd83427,(74,74))
    m.box(0,262,0,74,3,74,RED)
    m.box(36,101,-55,4,27,6,0xe7c27b)
    m.box(-22,129,-53,19,33,4,GLASS)
    if not changed:
        m.box(-26,132,-58,5,27,4,BLACK)
        for y in (131,153):
            m.box(-26,y,-59,10,8,7,BLACK)


def tree(m, changed):
    m.box(0,0,0,36,20,36,WOOD)
    m.round(0,0,[(18,8),(55,8)],WOOD)
    for i in range(4):
        y = 31 + i*38
        r = 71-i*12
        m.round(0,0,[(y,r),(y+68,5)],0x226243+i*0x020601,10)
        for j in range(6):
            a = (j+i*0.42)*tau/6
            t = r*0.79
            m.round(sin(a)*t,-cos(a)*t,[(y+7,2),(y+12,6),(y+18,2)],
                    (RED,GOLD,WHITE)[(j+i)%3],5)
    if not changed:
        for j in range(5):
            def point(k,r):
                return (sin(k*tau/10)*r,222+cos(k*tau/10)*r,0)
            q = [(0,222,0),point(j*2-1,8),point(j*2,19),point(j*2+1,8)]
            m.face(q,GOLD)
            m.face(q[::-1],GOLD)
    for x,z,h,col in [(-28,-38,24,RED),(22,-49,34,0x36549c)]:
        m.box(x,0,z,36,h,28,col)
        m.box(x,0,z,7,h+1,30,GOLD)


def sweets(m, changed):
    m.round(0,0,[(0,25),(6,26),(16,10),(73,9)],RED)
    m.round(0,0,[(72,21),(78,27),(102,24)],RUST)
    m.round(0,0,[(102,20),(117,31),(143,31),(160,19)],0x94adad,10)
    if not changed:
        for row in range(3):
            for i in range(7):
                a = (i-3+0.35*(row%2))*0.37
                m.round(30*sin(a),-30*cos(a),[(114+row*11,5),(124+row*11,5)],
                        (GOLD,RED,0x4cab80,0x5177cd)[(i+row)%4],5)
    m.round(0,0,[(160,23),(169,10)],RED)
    m.box(0,76,-24,19,25,6,STEEL)
    m.box(0,92,-29,17,4,5,INK)
    m.panel(0,78,-28,12,9,BLACK)


def piano(m, changed):
    m.box(0,0,17,148,121,43,0x432a20)
    m.box(0,121,17,154,5,48,WOOD)
    m.box(0,67,-16,152,12,31,WOOD)
    for x in (-70,70):
        m.box(x,0,-26,9,67,9,0x462b1f)
    m.box(0,79,-13,150,9,21,0x35231c)
    if not changed:
        m.face([(-64,89,-21),(64,89,-21),(64,81,-32),(-64,81,-32)],0xffffff,'keys')
        m.panel(0,79,-33,128,4,CREAM)
        m.box(0,89,-8,48,27,3,WHITE)
        m.panel(0,91,-10,2,23,STEEL)
    else:
        m.box(0,79,-21,133,11,24,WOOD)
    m.legs(0,0,-55,52,44,23,5,WOOD)
    m.box(0,44,-55,62,9,31,BLACK)


def clock(m, changed):
    m.box(0,0,0,68,25,45,WOOD)
    m.box(0,25,0,55,116,34,0x603623)
    m.panel(0,30,-18,39,107,GLASS)
    m.box(0,54,-19,3,81,2,GOLD)
    m.panel(0,43,-21,17,17,0xe1af50)
    m.box(0,141,0,67,7,46,0x804423)
    m.box(0,148,0,62,61,43,WOOD)
    m.panel(0,151,-23,56,56,0xffffff,'late' if changed else 'time')
    m.box(0,209,0,71,6,48,0x52311f)
    m.box(0,215,0,68,14,42,WOOD,(19,38))


def washer(m, changed):
    m.box(0,0,0,85,98,74,0xd8dfde)
    m.box(0,98,0,87,5,77,WHITE)
    m.panel(0,7,-38,70,70,0xffffff,'rinse' if changed else 'wash')
    m.box(-20,80,-38,34,14,4,STEEL)
    m.box(12,81,-38,13,13,7,GLASS)
    m.panel(30,84,-39,14,7,BLACK)
    m.panel(30,86,-40,9,2,MINT)


def post(m, changed):
    m.round(0,0,[(0,26),(21,26),(26,22)],BLACK,12)
    m.round(0,0,[(26,22),(132,22)],RED,12)
    m.round(0,0,[(132,28),(139,28),(151,10)],0xdc392c,12)
    m.box(0,110,-21,34,11,5,0x781711)
    m.panel(0,112,-24,31,6,BLACK)
    m.box(0,121,-23,38,4,9,0xd33422)
    m.panel(0,87,-23,31,15,0xffffff,'mail')
    if not changed:
        m.panel(0,61,-23,22,22,WHITE)
        for y in range(64,81,4):
            m.panel(0,y,-24,16,2,STEEL)


def luggage(m, changed):
    for i,(x,y,w,h,d,col) in enumerate([(-7,0,92,35,64,0x613824),
                                         (7,35,84,29,55,0x468485),(-2,64,67,26,47,RUST)]):
        if changed and i == 2:
            break
        m.box(x,y,0,w,h,d,col)
        for offset in (-1,1):
            m.box(x+offset*w*0.33,y,0,6,h+1,d+2,0xdaa25d)
            m.box(x+offset*18,y+h//2,-d/2-1,5,6,4,GOLD)
        m.box(x,y+h//2,-d/2-4,23,5,7,BLACK)


def arcade(m, changed):
    m.box(0,0,0,84,88,77,0x36334e)
    m.box(0,88,-7,84,17,94,0x69479b)
    m.box(0,105,9,84,66,57,BLACK)
    m.box(0,171,0,88,31,86,0x443381)
    m.panel(0,174,-44,82,24,0xffffff,'arcade')
    m.panel(0,111,-21,71,56,0xffffff,'sleep' if changed else 'play')
    m.box(0,38,-39,28,30,5,BLACK)
    for x in (-8,8):
        m.box(x,56,-43,7,6,3,RED)
    m.box(-22,105,-37,3,12,3,STEEL)
    m.round(-22,-37,[(115,5),(122,5)],RED,6)
    for x in (10,19,28):
        m.round(x,-39,[(105,4),(109,4)],GOLD,6)


def bus(m, changed):
    m.legs(-15,0,0,113,47,33,7,GLASS)
    for j in range(4):
        m.box(-15,47,-18+12*j,142,5,10,WOOD)
    for x in (-72,42):
        m.box(x,47,20,6,57,6,GLASS)
    for y in (62,77,92):
        m.box(-15,y,16,142,12,6,WOOD)
    m.box(73,0,20,7,227,7,STEEL)
    m.box(73,187,20,54,41,9,RED)
    m.panel(73,191,14,51,33,0xffffff,'bus')
    if not changed:
        m.box(73,106,16,25,47,6,STEEL)
        m.panel(73,110,12,21,39,WHITE)
        for y in range(114,149,5):
            m.panel(73,y,11,16,2,GLASS)


def compile_models(bank, glyph):
    plates = Plates(bank, glyph)
    models = [cooler, cabinet, copier, chairs, boxes, vending, palm, janitor, terminal, lockers,
              phone, tree, sweets, piano, clock, washer, post, luggage, arcade, bus]
    source = 'static MODELS:[[Model;2];20]=[\n'
    angle = {copier: -0.16, phone: 0.14, chairs: 0.45, boxes: -0.15, terminal: 0.12,
             cooler: -0.2, tree: 0.12, arcade: -0.15, piano: -0.12, luggage: -0.23}
    for maker in models:
        pair = []
        for changed in (False, True):
            mesh = Mesh(plates, angle.get(maker, 0))
            maker(mesh,changed)
            pair.append(mesh.emit())
        source += '[' + ','.join(pair) + '],\n'
    Path('target/furniture.rs').write_text(source + '];\n')
