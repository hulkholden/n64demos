#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"
make
ls -lh build/solaris64.z64
