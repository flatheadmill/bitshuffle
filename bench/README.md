# Timing the transpose

Run `bench/run.sh` from the checkout with Rust (edition 2024) and a C11
compiler. The C tile uses the Clang/GCC vector extensions and
`__builtin_shufflevector`; set `C_TILE=0` to omit it on other compilers.
To include Blood, run `BLOOD=blood bench/run.sh` with Blood on
PATH (tested with 0.0.22 on macOS arm64). This builds a static library and
generates its C header, so it needs a target with Blood staticlib support.
`OUT` selects a build directory instead of `target/sport`. For example:

```sh
BLOOD=blood bench/run.sh
objdump -d --demangle target/sport/sport > target/sport/loops.asm
```

To include the stock C library, set `REF` to the pinned checkout below.
Build flags: Rust `-O`, C `-O3`, Blood `--release --opt 3 --lto off`.
Rust and C use their usual optimized arithmetic; Blood retains checked
integer arithmetic. Each build prints toolchain versions.

```sh
REF=/path/to/bitshuffle BLOOD=blood bench/run.sh
target/sport/sport check  # no timing; exercise tile boundaries and guard bytes
target/sport/sport words  # just the independent squares
target/sport/sport 1024 8 # one block of 1024 eight-byte elements
```

The first race transposes 1024 independent 8×8 squares, **not** a
Bitshuffle block. Inspect `rust_words`, `c_words` and `squares_words`
in the linked executable. The isolated word functions are checked, not
timed across an FFI boundary. Blood's export guard, trap check and
returned length check are included once per buffer, not once per word.
The direct C loop uses disjoint buffers (`restrict`). No LTO or manual
vectorization flags are used.

In the plane races each timed call processes one complete block.
The direct Rust, C and Blood kernels gather eight bytes at one stride and
scatter the transposed square at the other. C takes a valid shape as a
precondition. Blood checks its slices. "Rust direct" runs the scalar block
function alone. "Rust crate" calls the checked API including its choice
of kernel. On little-endian AArch64 with NEON, it takes a vector path
for widths one and eight when at least 128 elements fit. "Blood tile"
competes on those shapes using portable vector operations. Both tiles
move sixteen squares at a time, use 1 KiB of stack staging at width
eight, and overlap the last tile if needed. "C tile" uses the same
algorithm with explicit constant lane shuffles. It is a separate
competitor from "C stock", the reference library's public wrapper
including dispatch and scratch allocation. The latter's compiled
features are printed before timing.
With `REF` set we also check both public wrappers on multi-block and
all-tail inputs outside timing. Inverse input comes from the independent
bit-by-bit specification, not from the runner under test.

Each runner sees the same deterministic input. Before timing, every
destination is initialized to the complement of its expected result
and checked in full after one invocation. The harness also checks the
result after each batch. It rotates order, calibrates batches to at
least 10 ms, then reports median call time [min..max] over seven batches
and decimal GB/s of input. Buffers are reused and hot. Repeat a close
race on an idle machine before drawing conclusions.

## Reproduce the byte fixtures

Point `REF` at a clean checkout of
[the C reference](https://github.com/kiyo-masui/bitshuffle).
The generator checks the return counts and C inverse before printing
each input/output pair. Neither it nor Blood is needed for `cargo test`.

```sh
test "$(git -C "$REF" rev-parse HEAD)" = 54b949450d3c8fbac57d7968d4a4c35861cc038a
mkdir -p target/sport
cc -std=c11 -O3 -I"$REF/src" tests/fixtures/generate.c \
    "$REF/src/bitshuffle_core.c" "$REF/src/iochain.c" -o target/sport/generate
target/sport/generate > target/sport/canonical.txt
diff -u tests/fixtures/canonical.txt target/sport/canonical.txt
```
