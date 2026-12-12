PYTHON ?= python3
ROM = build/Starwake.z64
ELF = target/n64/release/starwake

.PHONY: all check
all: $(ROM)

target/skies.bin: art.py
	$(PYTHON) art.py

target/music.pcm: music.py
	$(PYTHON) music.py

$(ELF): target/skies.bin $(wildcard src/*.rs) build.rs .cargo/config.toml Cargo.toml Cargo.lock rust-toolchain.toml linker.ld n64.json
	cargo build --release --locked

$(ROM): $(ELF) target/music.pcm pack.py
	nust64 --libdragon release --name STARWAKE --elf $(ELF)
	$(PYTHON) pack.py

check: $(ROM)
	bun check.js
