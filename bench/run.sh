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

if [[ ${C_TILE:-1} == 1 ]]; then
    "$cc" -std=c11 -Wall -Wextra -O3 -c bench/tile.c -o "$out/tile.o"
    flags+=(--cfg c_tile -C "link-arg=$out/tile.o")
fi

if [[ -n ${BLOOD:-} ]]; then
    blood=$(command -v "$BLOOD")
    [[ $blood = /* ]] || blood="$PWD/$blood"
    "$blood" --version
    (cd bench/blood && "$blood" --db "$out/store" build squares --release --opt 3 --lto off \
        --emit staticlib --emit-header "$out/squares.h" -o "$out/libsquares.a")
    flags+=(--cfg blood -L "native=$out" -l static=squares)
fi

if [[ -n ${REF:-} ]]; then
    git -C "$REF" rev-parse HEAD
    for source in bitshuffle_core iochain; do
        "$cc" -std=c11 -O3 -Wno-pointer-sign -c "$REF/src/$source.c" -o "$out/$source.o"
        flags+=(-C "link-arg=$out/$source.o")
    done
    flags+=(--cfg reference)
fi

rustc --edition=2024 -O --crate-type rlib --crate-name bitshuffle src/lib.rs -o "$out/libbitshuffle.rlib"
rustc --edition=2024 -O bench/sport.rs --extern "bitshuffle=$out/libbitshuffle.rlib" "${flags[@]}" -o "$out/sport"
exec "$out/sport" "$@"
