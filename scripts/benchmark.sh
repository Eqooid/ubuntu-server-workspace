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
if ! command -v cargo >/dev/null || ! messages=$(cargo build --quiet --locked --offline \
    --release -p workspace-benchmark --bin workspace-benchmark \
    --message-format=json-render-diagnostics); then
    echo 'Build failed. Check installed stable Rust, Cargo, linker and lockfile.' >&2
    exit 1
fi
# Accept one Cargo binary artifact with an unescaped absolute Linux path.
# Fail closed on ambiguous targets or unsupported JSON escaping/layouts.
artifact=',"executable":"(/[^"\\]*/workspace-benchmark)","fresh":(true|false)\}$'
binary=
while IFS= read -r line; do
    [[ $line == '{"reason":"compiler-artifact",'* ]] || continue
    [[ $line == *'"kind":["bin"]'* && $line == *'"name":"workspace-benchmark"'* ]] || continue
    if [[ -n $binary || ! $line =~ $artifact ]]; then
        echo 'Unsupported or ambiguous Cargo benchmark artifact.' >&2
        exit 1
    fi
    binary=${BASH_REMATCH[1]}
done <<< "$messages"
if [[ ! -f $binary || ! -x $binary ]]; then
    echo 'Cargo did not identify an executable release benchmark.' >&2
    exit 1
fi
unset messages
exec "$binary" "$@"
