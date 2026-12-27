#!/usr/bin/env bash
set -eu
unset CDPATH
cd -P -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
export RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true
if command -v rustup >/dev/null; then
    export RUSTUP_TOOLCHAIN=stable
    if ! rustup which --toolchain stable cargo >/dev/null 2>&1; then
        echo 'An installed stable Rust toolchain with Cargo is required.' >&2
        exit 1
    fi
fi
if ! command -v cargo >/dev/null || ! cargo build --quiet --locked --offline \
    --release -p workspace-benchmark --bin workspace-benchmark; then
    echo 'Build failed. Check installed stable Rust, Cargo, linker and lockfile.' >&2
    exit 1
fi
target=${CARGO_TARGET_DIR:-target}
binary="$target/${CARGO_BUILD_TARGET:+$CARGO_BUILD_TARGET/}release/workspace-benchmark"
if [[ ! -x $binary ]]; then
    echo 'Release executable unavailable. Check Cargo target settings.' >&2
    exit 1
fi
exec "$binary" "$@"
