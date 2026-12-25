#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p "${OUT:-target/sport}"
out=$(cd "${OUT:-target/sport}" && pwd)

rustc -Vv
cc=${CC:-cc}
"$cc" --version
"$cc" -std=c11 -Wall -Wextra -O3 -c bench/direct.c -o "$out/direct.o"
flags=(-C "link-arg=$out/direct.o")

if [[ -n ${BLOOD:-} ]]; then
    blood=$(command -v "$BLOOD")
    "$blood" --version
    (cd bench/blood && "$blood" --db "$out/store" build squares \
        --emit staticlib --emit-header "$out/squares.h" -o "$out/libsquares.a")
    flags+=(--cfg blood -L "native=$out" -l static=squares)
fi

rustc --edition=2024 -O bench/sport.rs "${flags[@]}" -o "$out/sport"
exec "$out/sport" "$@"
