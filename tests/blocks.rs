mod support;

use bitshuffle::{Error, bitshuffle_into, bitunshuffle_into, default_block_size};

fn check(count: usize, width: usize, block: usize) {
    let len = count * width;
    let mut x = 0xf1234abcu32;
    let raw: Vec<_> = (0..len + 1)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect();
    let input = &raw[1..];
    let packed = support::expected(input, width, block);
    let mut guarded = vec![0xa5; len + 4];
    let out = &mut guarded[3..len + 3];
    bitshuffle_into(input, out, width, block).unwrap();
    assert_eq!(out, packed, "shuffle {count} × {width}, block {block}");
    out.fill(0x5a);
    bitunshuffle_into(&packed, out, width, block).unwrap();
    assert_eq!(out, input, "unshuffle {count} × {width}, block {block}");
    assert_eq!(guarded[..3], [0xa5; 3]);
    assert_eq!(guarded[len + 3], 0xa5);
}

#[test]
fn block_and_register_boundaries() {
    for width in [1, 2, 3, 4, 8, 16, 24, 65] {
        for count in (0..=41).chain([127, 128, 129, 136, 255, 256, 264]) {
            for block in [8, 16, 24, 128, usize::MAX - 7] {
                check(count, width, block);
            }
        }
    }
}

#[test]
fn crossing_default_blocks() {
    for (width, block) in [(1, 8192), (3, 2728), (8, 1024), (24, 336), (65, 128)] {
        assert_eq!(default_block_size(width), Ok(block));
        check(block * 2 + 13, width, block);
    }
}

#[test]
fn invalid_shapes_do_not_write() {
    assert_eq!(default_block_size(0), Err(Error::ZeroWidth));
    for f in [bitshuffle_into, bitunshuffle_into] {
        let mut out = [0xa5; 7];
        assert_eq!(f(&[0; 7], &mut out, 0, 8), Err(Error::ZeroWidth));
        assert_eq!(f(&[0; 7], &mut out, 2, 8), Err(Error::PartialElement));
        assert_eq!(f(&[0; 8], &mut out, 1, 8), Err(Error::LengthMismatch));
        for b in [0, 1, 9, usize::MAX] {
            assert_eq!(f(&[0; 7], &mut out, 1, b), Err(Error::InvalidBlockSize));
        }
        assert_eq!(out, [0xa5; 7]);
    }
}

#[test]
fn every_bit_in_a_short_and_a_full_block() {
    for width in [1, 3, 8] {
        let mut raw = vec![0u8; 25 * width];
        for i in 0..raw.len() * 8 {
            raw[i / 8] = 1 << (i % 8);
            for block in [16, 24] {
                let packed = support::expected(&raw, width, block);
                let mut out = vec![0; raw.len()];
                bitshuffle_into(&raw, &mut out, width, block).unwrap();
                assert_eq!(out, packed);
                bitunshuffle_into(&packed, &mut out, width, block).unwrap();
                assert_eq!(out, raw);
            }
            raw[i / 8] = 0;
        }
    }
}

#[test]
fn every_bit_across_overlapping_tiles() {
    // Two full tiles, then eight elements. The final tile starts
    // eight elements into the second and shares 120 of its elements.
    let count = 264;
    for width in [1, 8] {
        let mut raw = vec![0u8; count * width];
        let mut packed = vec![0u8; raw.len()];
        let mut out = vec![0u8; raw.len()];
        for row in 0..count {
            for column in 0..8 * width {
                let i = row * (8 * width) + column;
                let j = column * count + row;
                raw[i / 8] = 1 << (i % 8);
                packed[j / 8] = 1 << (j % 8);

                bitshuffle_into(&raw, &mut out, width, count).unwrap();
                assert_eq!(out, packed, "shuffle {width}: ({row}, {column})");
                bitunshuffle_into(&packed, &mut out, width, count).unwrap();
                assert_eq!(out, raw, "unshuffle {width}: ({row}, {column})");

                raw[i / 8] = 0;
                packed[j / 8] = 0;
            }
        }
    }
}

#[test]
fn exact_blocks_still_round_trip() {
    for input in [vec![], (0..64).collect()] {
        let n = input.len() / 4;
        let planes = bitshuffle::bitshuffle(&input, n, 4);
        assert_eq!(bitshuffle::bitunshuffle(&planes, n, 4), input);
    }
}

#[test]
fn every_overlap_in_both_full_and_short_blocks() {
    for width in [1, 8] {
        for n in (128..256).step_by(8) {
            check(2 * n + 3, width, n);
            check(384 + n + 7, width, 384);
        }
    }
}
