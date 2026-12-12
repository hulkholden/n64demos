ELF := target/mips-nintendo64-none/release/solaris64
ROM := build/solaris64.z64

.PHONY: all clean
all: $(ROM)

$(ELF): $(wildcard src/*.rs) .cargo/config.toml Cargo.toml Cargo.lock rust-toolchain.toml linker.ld mips-nintendo64-none.json
	cargo build --release --locked

$(ROM): $(ELF)
	mkdir -p build
	nust64 --libdragon release --name "SOLARIS 64" --elf $(ELF)
	cp $(ELF).z64 $(ROM)

clean:
	rm -rf build target
