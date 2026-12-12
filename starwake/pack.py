"""Place the streamed stereo score outside the ELF loaded by IPL3."""
from pathlib import Path

project = Path(__file__).resolve().parent
output = project / "build"
output.mkdir(exist_ok=True)
target = project / "target"
rom = bytearray((target / "n64/release/starwake.z64").read_bytes())
score = (target / "music.pcm").read_bytes()
assert len(rom) < 0x200000 and len(score) == 64 * 24000 * 4
rom[62] = ord("E")
rom = rom.ljust(0x200000, b"\xff") + score
(output / "Starwake.z64").write_bytes(rom.ljust(0x800000, b"\xff"))
