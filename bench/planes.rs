use bitshuffle::{bitshuffle_into, bitunshuffle_into};

#[path = "../tests/support/mod.rs"]
mod support;

unsafe extern "C" {
    #[cfg(c_tile)]
    fn c_tile(src: *const u8, dst: *mut u8, n: usize, width: usize, inverse: bool);
    fn c_planes(src: *const u8, dst: *mut u8, n: usize, width: usize, inverse: bool);
    #[cfg(blood)]
    fn squares_tile(
        src: *const u8,
        len: usize,
        dst: *mut u8,
        cap: usize,
        width: u64,
        inverse: bool,
    ) -> u64;
    #[cfg(blood)]
    fn squares_planes(
        src: *const u8,
        len: usize,
        dst: *mut u8,
        cap: usize,
        width: u64,
        inverse: bool,
    ) -> u64;
}

#[cfg(reference)]
unsafe extern "C" {
    fn bshuf_bitshuffle(src: *const u8, dst: *mut u8, n: usize, width: usize, block: usize) -> i64;
    fn bshuf_bitunshuffle(
        src: *const u8,
        dst: *mut u8,
        n: usize,
        width: usize,
        block: usize,
    ) -> i64;
    fn bshuf_using_NEON() -> i32;
    fn bshuf_using_SSE2() -> i32;
    fn bshuf_using_AVX2() -> i32;
    fn bshuf_using_AVX512() -> i32;
}

fn input(len: usize) -> Vec<u8> {
    super::random_words(len.div_ceil(8))
        .into_iter()
        .flat_map(u64::to_le_bytes)
        .take(len)
        .collect()
}

#[cfg(reference)]
pub fn check_reference() {
    unsafe {
        println!(
            "stock C compiled support: NEON={} SSE2={} AVX2={} AVX512={}",
            bshuf_using_NEON(),
            bshuf_using_SSE2(),
            bshuf_using_AVX2(),
            bshuf_using_AVX512()
        );
    }
    for width in [1, 3, 8, 24, 65] {
        let default = bitshuffle::default_block_size(width).unwrap();
        for (n, block) in [(5, 16), (25, 16), (25, 24), (2 * default + 13, 0)] {
            let resolved = if block == 0 { default } else { block };
            let raw = input(n * width);
            let packed = support::expected(&raw, width, resolved);
            let mut out = vec![0; raw.len()];
            for inverse in [false, true] {
                let (src, expected) = if inverse {
                    (&packed, &raw)
                } else {
                    (&raw, &packed)
                };
                let rust = if inverse {
                    bitunshuffle_into
                } else {
                    bitshuffle_into
                };
                let stock = if inverse {
                    bshuf_bitunshuffle
                } else {
                    bshuf_bitshuffle
                };
                out.fill(0x5a);
                rust(src, &mut out, width, resolved).unwrap();
                assert_eq!(&out, expected);
                out.fill(0xa5);
                let count = unsafe { stock(src.as_ptr(), out.as_mut_ptr(), n, width, block) };
                assert_eq!(count, raw.len() as i64);
                assert_eq!(&out, expected);
            }
        }
    }
    println!("stock C and Rust agree with the bit rule on blocked inputs");
}

pub fn check_blocks() {
    for width in [1, 8] {
        for n in (8..=384).step_by(8) {
            run(n, width, false);
        }
    }
    for width in [2, 3, 4, 16, 24, 65] {
        for n in [8, 24, 136, 264] {
            run(n, width, false);
        }
    }
    println!("all applicable runners match the bit rule on 120 shapes, both directions");
}

pub fn compare(n: usize, width: usize) {
    run(n, width, true)
}

fn run(n: usize, width: usize, measure: bool) {
    assert!(n > 0 && n.is_multiple_of(8) && width > 0);
    let raw = input(n.checked_mul(width).unwrap());
    let packed = support::expected(&raw, width, n);
    for inverse in [false, true] {
        let (op, src, expected) = if inverse {
            ("unshuffle", &packed, &raw)
        } else {
            ("shuffle", &raw, &packed)
        };
        let rust = if inverse {
            bitunshuffle_into
        } else {
            bitshuffle_into
        };
        #[cfg(reference)]
        let stock = if inverse {
            bshuf_bitunshuffle
        } else {
            bshuf_bitshuffle
        };
        // Each foreign call gets disjoint buffers of n*width bytes and one
        // complete block. The stock wrapper chooses its own compiled backend.
        let direct = if inverse {
            super::scalar::block::<true>
        } else {
            super::scalar::block::<false>
        };
        let mut library = |s: &[u8], d: &mut [u8]| rust(s, d, width, n).unwrap();
        let mut scalar = |s: &[u8], d: &mut [u8]| direct(s, d, width);
        let mut c = |s: &[u8], d: &mut [u8]| unsafe {
            c_planes(s.as_ptr(), d.as_mut_ptr(), n, width, inverse)
        };
        let mut runners: Vec<super::Runner<u8>> = vec![
            ("Rust crate", &mut library),
            ("Rust direct", &mut scalar),
            ("C direct", &mut c),
        ];
        #[cfg(reference)]
        let mut reference = |s: &[u8], d: &mut [u8]| unsafe {
            let count = stock(s.as_ptr(), d.as_mut_ptr(), n, width, n);
            assert_eq!(count, s.len() as i64);
        };
        #[cfg(reference)]
        runners.push(("C stock", &mut reference));

        #[cfg(blood)]
        let mut blood = |s: &[u8], d: &mut [u8]| unsafe {
            let count = squares_planes(
                s.as_ptr(),
                s.len(),
                d.as_mut_ptr(),
                d.len(),
                width as u64,
                inverse,
            );
            assert_eq!(super::blood_last_trap_code(), 0);
            assert_eq!(count, s.len() as u64);
        };
        #[cfg(blood)]
        runners.push(("Blood direct", &mut blood));

        #[cfg(c_tile)]
        let mut tiled_c = |s: &[u8], d: &mut [u8]| unsafe {
            c_tile(s.as_ptr(), d.as_mut_ptr(), n, width, inverse)
        };
        #[cfg(blood)]
        let mut tiled_blood = |s: &[u8], d: &mut [u8]| unsafe {
            let count = squares_tile(
                s.as_ptr(),
                s.len(),
                d.as_mut_ptr(),
                d.len(),
                width as u64,
                inverse,
            );
            assert_eq!(super::blood_last_trap_code(), 0);
            assert_eq!(count, s.len() as u64);
        };
        if n >= 128 && matches!(width, 1 | 8) {
            #[cfg(c_tile)]
            runners.push(("C tile", &mut tiled_c));
            #[cfg(blood)]
            runners.push(("Blood tile", &mut tiled_blood));
        }
        let label = format!("{op} {n}x{width}");
        if measure {
            super::race(&label, src, expected, &mut runners);
        } else {
            for (name, run) in runners {
                let mut guarded = vec![0xa5; src.len() + 32];
                let out = &mut guarded[16..16 + src.len()];
                for (byte, &want) in out.iter_mut().zip(expected) {
                    *byte = !want;
                }
                run(src, out);
                super::verify(&label, name, out, expected);
                assert_eq!(guarded[..16], [0xa5; 16], "{label} {name}");
                assert_eq!(guarded[16 + src.len()..], [0xa5; 16], "{label} {name}");
            }
        }
    }
}
