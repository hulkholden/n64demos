PYTHON ?= python3
ELF := target/n64/release/abyss
ROM := build/Abyss.z64

.PHONY: all check
all: $(ROM)

target/fields.bin: fields.rs
	mkdir -p target
	rustc -O fields.rs -o target/fields
	target/fields

target/music.pcm: music.py
	mkdir -p target
	$(PYTHON) music.py

target/title.bin: title.py
	mkdir -p target
	$(PYTHON) title.py

$(ELF): target/fields.bin target/title.bin $(wildcard src/*.rs) .cargo/config.toml Cargo.toml Cargo.lock rust-toolchain.toml linker.ld n64.json
	cargo build --release --locked

$(ROM): $(ELF) target/fields.bin target/music.pcm pack.py
	nust64 --libdragon release --name ABYSS --elf $(ELF)
	$(PYTHON) pack.py

check: $(ROM)
	bun check.js
