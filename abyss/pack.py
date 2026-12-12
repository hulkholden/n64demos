"""Cartridge layout: IPL3/program, three escape fields, stereo PCM."""
from pathlib import Path

target = Path('target')
rom = bytearray((target / 'n64/release/abyss.z64').read_bytes())
fields = (target / 'fields.bin').read_bytes()
score = (target / 'music.pcm').read_bytes()
mib = 1 << 20
assert len(rom) <= mib and len(fields) == 3 * 2944 * 1024
assert len(score) == 64 * 24000 * 4
rom[62] = ord('E')
rom = rom.ljust(mib, b'\xff') + fields
rom = rom.ljust(10 * mib, b"\xff") + score
Path('build').mkdir(exist_ok=True)
Path('build/Abyss.z64').write_bytes(rom.ljust(16 * mib, b'\xff'))
