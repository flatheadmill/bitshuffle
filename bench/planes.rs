use bitshuffle::{bitshuffle_into, bitunshuffle_into};

#[path = "../tests/support/mod.rs"]
mod support;

unsafe extern "C" {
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

pub fn compare(n: usize, width: usize) {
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
        let runners: &mut [super::Runner<u8>] = &mut [
            ("Rust crate", &mut |s, d| rust(s, d, width, n).unwrap()),
            ("Rust direct", &mut |s, d| direct(s, d, width)),
            ("C direct", &mut |s, d| unsafe {
                c_planes(s.as_ptr(), d.as_mut_ptr(), n, width, inverse)
            }),
            #[cfg(blood)]
            ("Blood direct", &mut |s, d| unsafe {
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
            }),
            #[cfg(reference)]
            ("C stock", &mut |s, d| unsafe {
                let count = stock(s.as_ptr(), d.as_mut_ptr(), n, width, n);
                assert_eq!(count, s.len() as i64);
            }),
            #[cfg(blood)]
            ("Blood tile", &mut |s, d| unsafe {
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
            }),
        ];
        #[cfg(blood)]
        let runners = if n < 128 || !matches!(width, 1 | 8) {
            // The final runner is the 128-element Blood tile, not a wrapper.
            runners.split_last_mut().unwrap().1
        } else {
            runners
        };
        super::race(&format!("{op} {n}x{width}"), src, expected, runners);
    }
}
