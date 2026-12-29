# Bitshuffle

A pure Rust implementation of Bitshuffle and its inverse, with no dependencies. There are also implementations of the inner loops in C and Blood. They're here to answer a question about porting software: **If the port is faster, how much of that speed can you take back to the original language?**

Bitshuffle puts the low bits of consecutive elements next to one another, then the next bits, and so on. Suppose you have a block of unsigned 64-bit integers smaller than 65,536. Three quarters of the shuffled block will be uninterrupted zero bytes. You still have exactly as many bytes as you started with, but you've given a compressor something easy to do.

## What the comparison tells us

On this block, the Rust library shuffles almost four times as fast as the [reference C library](https://github.com/kiyo-masui/bitshuffle). So does the Blood implementation. The interesting row is the last one.

| Implementation | Shuffle (GB/s) | Unshuffle (GB/s) |
|---|---:|---:|
| Reference C library, NEON enabled | 5.75 | 6.21 |
| Rust library, NEON | 21.76 | 22.49 |
| Blood, vector tile | 20.83 | 21.21 |
| C, same vector tile | 22.79 | 23.14 |

That's one hot 8 KiB block of 1,024 eight-byte elements on an arm64 Mac. Each number is the median of seven batches, measured in input bytes per second. The two libraries run through their public interfaces. The reference library allocates scratch space. The C and Blood tiles take one block of a supported shape. The [benchmark notes](bench/README.md) describe what's timed and how the output is checked.

If you stopped at the first three rows, you might reasonably wonder what Rust and Blood know that C doesn't. Put the same algorithm in C and you can have all the speed back. That's a good reason to keep both C implementations in the benchmark. One tells you whether you've improved on the library. The other tells you whether you needed to change languages to do it.

The part worth borrowing is how the bytes get into and out of the registers. The [scalar transform](src/square.rs) transposes an eight-by-eight square of bits in a single word. That leaves you with eight bytes that belong in eight different places.

The [NEON transform](src/tile.rs) works on sixteen squares at once. The first register holds the first byte of each square, the second holds the second byte of each square, and so on. After the bit exchanges, what's in the first register? Sixteen consecutive bytes of output. You can store the whole register.

The [Blood implementation](bench/blood/tile.blood) is worth reading alongside the Rust one. Where Rust asks NEON to unzip two vectors, Blood spells out the even and odd entries of two arrays and converts the results back to vectors. On this machine the compiler recognized the permutation and emitted the unzip instructions.

## Using the library

For reusable buffers, use `bitshuffle_into` and `bitunshuffle_into`. Both check the arguments before writing and neither allocates on the heap.

```rust
use bitshuffle::{bitshuffle_into, bitunshuffle_into, default_block_size};

fn main() -> Result<(), bitshuffle::Error> {
    let input: Vec<u8> = (0..1024_u64).flat_map(u64::to_le_bytes).collect();
    let mut shuffled = vec![0; input.len()];
    let mut decoded = vec![0; input.len()];
    let width = 8;                         // bytes per element
    let block = default_block_size(width)?; // elements per block

    bitshuffle_into(&input, &mut shuffled, width, block)?;
    bitunshuffle_into(&shuffled, &mut decoded, width, block)?;
    assert_eq!(decoded, input);
    Ok(())
}
```

Keep the width and block size with the data. The shuffled bytes have no header, and a different valid block size can silently give you the wrong answer. The last zero to seven elements are copied unchanged. For a single block containing a multiple of eight elements, `bitshuffle` and `bitunshuffle` allocate and return the result.

## What would make this a better library?

Try a block of 32-bit integers. It's a perfectly ordinary use of Bitshuffle and none of the vector timings above apply to it. The fast path currently covers one- and eight-byte elements in blocks of at least 128 elements on little-endian AArch64 with NEON. Everything else uses the scalar implementation.

Two- and four-byte elements and an x86-64 vector implementation would be useful next steps. The compatibility test for each is already here: compare the bytes in both directions against an independent bit-by-bit definition and the reference C library. A round trip alone lets two implementations make the same mistake.

The other measurement worth having is the cost of reading a block back through a real compressor. How much smaller did the block get, and how long did it take to turn it back into usable values? That's what I'd want to know before putting Bitshuffle in a storage format.

## Build and test

Use stable Rust with Cargo (tested with Rust 1.95.0). The library and its tests require neither C nor Blood.

```sh
git clone https://github.com/flatheadmill/bitshuffle.git
cd bitshuffle
cargo build --release --locked
cargo test --locked
```

For the optional benchmarks, add a C11 compiler with vector shuffle support. To run the comparison above, put Blood on `PATH` and point `REF` at the pinned C checkout. The run above used Apple Clang 21.0.0 and Blood 0.0.22.

```sh
git clone https://github.com/kiyo-masui/bitshuffle.git target/reference
git -C target/reference checkout 54b949450d3c8fbac57d7968d4a4c35861cc038a
REF="$PWD/target/reference" BLOOD=blood bench/run.sh 1024 8
target/sport/sport check
```
