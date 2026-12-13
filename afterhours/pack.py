"""Set the ED homebrew RTC flag and the NTSC region, outside the CRC range."""
from pathlib import Path

rom = bytearray(Path("target/n64/release/afterhours.z64").read_bytes())
rom[60:64] = b"EDE\x01"
Path("build").mkdir(exist_ok=True)
Path("build/AfterHours.z64").write_bytes(rom.ljust(2 << 20, b"\xff"))
