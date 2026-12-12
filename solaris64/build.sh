#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"
cargo +nightly-2026-07-16 build --release --offline
nust64 \
  --elf target/mips-nintendo64-none/release/solaris64 \
  --name "SOLARIS 64" \
  --libdragon release
cp target/mips-nintendo64-none/release/solaris64.z64 solaris64.z64
ls -lh solaris64.z64
