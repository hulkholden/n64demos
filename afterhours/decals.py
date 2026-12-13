"""64 by 32 RGBA16 plates for furniture. One TMEM load per design."""
from math import atan2, hypot
from struct import pack

WHITE, INK, RED, GOLD = 0xfff5cd, 0x172127, 0xb6231d, 0xf8bc35
STEEL, GLASS, MINT = 0xa3aead, 0x243740, 0x9cd6b0
EXTRA = {
    'B': [127,73,73,73,54], 'C': [62,65,65,65,34], 'D': [127,65,65,34,28],
    'G': [62,65,69,69,38], 'K': [127,8,20,34,65], 'L': [127,1,1,1,1],
    'M': [127,32,16,32,127], 'N': [127,32,16,8,127], 'P': [127,72,72,72,48],
    'V': [124,2,1,2,124], 'W': [126,1,14,1,126], 'Y': [96,16,15,16,96],
    '0': [62,69,73,81,62], '1': [0,33,127,1,0], '2': [33,67,69,73,49],
    '3': [66,65,81,105,70], '4': [12,20,36,127,4], '5': [114,81,81,81,78],
}


class Plates:
    def __init__(self, bank, glyph):
        self.bank = bank
        self.glyph = glyph
        self.ids = {}

    def __call__(self, name):
        if name in self.ids:
            return self.ids[name]
        index = len(self.bank)//4096 - 1
        self.ids[name] = index
        for y in range(32):
            for x in range(64):
                rgb = self.paint(name, x, y)
                value = ((rgb >> 8) & 0xf800) | ((rgb >> 5) & 0x7c0) | ((rgb >> 2) & 62)
                self.bank.extend(pack('>H',value | 1))
        return index

    def paint(self, name, x, y):
        def text(word, left, top, w=1, h=1):
            return self.glyph(word, (x-left)//w, (y-top)//h)

        if name == 'telephone':
            if text('TELEPHONE',5,9,1,2):
                return INK
            return WHITE if min(x,63-x,y,31-y)>1 else 0x501615
        if name == 'panes':
            if x%21 < 3 or y%8 == 0 or y==31:
                return 0xcb3028
            if abs(x-2*y-7)<4 or abs(x-2*y-19)<2:
                return 0x819092
            return 0x30454b if y<17 else 0x223538
        if name == 'soda':
            if text('SODA',8,15,2,2):
                return WHITE
            if abs(2*y+x//4-23)<3:
                return 0xffcc70
            return RED if x>1 else 0xf06756
        if name in ('drinks','empty'):
            if x>51:
                if 3<y<27 and x<62:
                    return (RED if name=='empty' else MINT) if y%6<3 else INK
                return STEEL
            if x<3 or y%10 in (0,9) or x%10<=2:
                return INK
            if name=='empty':
                return 0x373533
            if x%10==4 or y%10 in (1,8):
                return WHITE
            return (0xdd4631,0x4894cc,0xedbc42,0x58a074,0xe39772)[(x//10+y//10)%5]
        if name=='parcel':
            if x < 36:
                if 6<y<22 and (x%15 in (7,8,9) or abs(x%15-8)<=y-7<6):
                    return INK
                return INK if y==25 else 0xd9b484
            if y<19 and ((x*137)%19)<9:
                return INK
            return WHITE if y not in (23,25) else STEEL
        if name=='keys':
            k=x%12
            return INK if k%3==0 or (k in (2,3,5,6,8,9) and y<18 and k!=6) else WHITE
        if name=='screen' or name=='sleep':
            if name=='screen' and 4<x<48 and y%4 in (1,2) and 4<y<24:
                return 0x85cb8e if x<(y//4*23)%37+11 and x%7!=0 else INK
            return 0x21332f if y<4 else INK
        if name in ('time','late'):
            a,b=x-31,2*y-31
            r=hypot(a,b)
            if r>29: return 0x49331b
            if r>26: return GOLD
            if r>21 and abs((atan2(a,b)*6/3.14159265+0.5)%1-0.5)<0.077: return INK
            if (abs(a)<2 and -20<b<2) or (abs(b)<2 and 0<(a if name=='time' else -a)<16):
                return INK
            return WHITE
        if name in ('wash','rinse'):
            r=hypot(x-31,2*y-31)
            if r>30: return 0xe4e5da
            if r>24: return 0x505658 if y>16 else STEEL
            if r>20: return INK
            if y>18 and name=='rinse': return 0x73aec3
            return 0x668490 if abs(x+2*y-53)<5 else GLASS
        if name=='slip':
            if text('CAUTION',11,3) or (y>12 and abs(x-32)==y-12) or y==29:
                return INK
            if (x-31)**2+(y-19)**2<5 or (21<y<27 and abs(x+y-54)<2):
                return INK
            return GOLD
        if name=='bus':
            return WHITE if text('BUS',15,8,2,2) else RED
        if name=='mail':
            return RED if text('POST',8,8,2,2) else WHITE
        if name=='arcade':
            return GOLD if text('ORBIT',3,8,2,2) else 0x2c265b
        if name=='play':
            if 4<y<17 and 4<x<59 and abs(x%11-5)+abs(y%7-3)<4:
                return (0xfe494f,0xffba51,0x71e7df)[y//7]
            if abs(x-32)<y-23<6: return MINT
            if (x*127+y*73)%167==0: return WHITE
            return 0x101527
        raise ValueError(name)
