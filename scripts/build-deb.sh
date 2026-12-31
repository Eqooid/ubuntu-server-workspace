#!/usr/bin/env bash
# Build only the production pair on the supported native distribution.
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
export LC_ALL=C.UTF-8
umask 022
source /etc/os-release
if [[ $ID != ubuntu || $VERSION_ID != 24.04 || $(dpkg --print-architecture) != amd64 ||
      $(uname -m) != x86_64 || $EUID == 0 ]]; then
    echo "Build as an ordinary user on Ubuntu 24.04 amd64." >&2
    exit 1
fi

# Separate packaging flags from normal builds. Do not embed the builder's paths.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/build/user"$'\x1f'"--remap-path-prefix=$PWD=/build/workspace"
cargo build --locked --release --target x86_64-unknown-linux-gnu \
    --target-dir target/debian -p desktop-session -p workspace-home
python3 -I -B packaging/debian/build.py
