PYTHON ?= python3
ROM = build/AfterHours.z64
ELF = target/n64/release/afterhours

.PHONY: all check
all: $(ROM)

target/assets.bin: assets.py furniture.py decals.py chair.obj samples/TRP-574100.wav samples/mmaruska-232447.wav
	$(PYTHON) assets.py

$(ELF): target/assets.bin $(wildcard src/*.rs) build.rs .cargo/config.toml Cargo.toml Cargo.lock rust-toolchain.toml linker.ld n64.json
	cargo build --release --locked

$(ROM): $(ELF) pack.py
	nust64 --libdragon release --name "AFTER HOURS" --elf $(ELF)
	$(PYTHON) pack.py

check: $(ROM)
	$(PYTHON) check.py
