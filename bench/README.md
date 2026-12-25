# Timing the transpose

Run `bench/run.sh` from the checkout with Rust (edition 2024) and a C11
compiler. To include Blood, run `BLOOD=blood bench/run.sh` with Blood on
PATH (tested with 0.0.22 on macOS arm64). This builds a static library and
generates its C header, so it needs a target with Blood staticlib support.
`OUT` selects a build directory instead of `target/sport`. For example:

```sh
BLOOD=blood bench/run.sh
objdump -d --demangle target/sport/sport > target/sport/loops.asm
```

The first race transposes 1024 independent 8×8 squares, **not** a
Bitshuffle block. Inspect `rust_words`, `c_words` and `squares_words`
in the linked executable. The isolated word functions are checked, not
timed across an FFI boundary. Blood's export guard, trap check and
returned length check are included once per buffer, not once per word.
The direct C loop uses disjoint buffers (`restrict`). No LTO or manual
vectorization flags are used.

Each runner sees the same deterministic input. Before timing, every
destination is initialized to the complement of its expected result
and checked in full after one invocation. The harness also checks the
result after each batch. It rotates order, calibrates batches to at
least 10 ms, then reports median call time [min..max] over seven batches
and decimal GB/s of input. Buffers are reused and hot. Repeat a close
race on an idle machine before drawing conclusions.
