//! One clock and one set of buffers. Nothing here is linked into the crate.
use std::hint::black_box;
use std::time::{Duration, Instant};

mod planes;
#[path = "../src/scalar.rs"]
mod scalar;
#[path = "../src/square.rs"]
mod square;
use square::transpose_8x8;

unsafe extern "C" {
    fn c_word(x: u64) -> u64;
    fn c_words(src: *const u64, dst: *mut u64, n: usize);
}

#[cfg(blood)]
unsafe extern "C" {
    fn blood_thread_enter() -> i32;
    fn blood_thread_leave();
    fn blood_last_trap_code() -> i32;
    fn squares_word(x: u64) -> u64;
    fn squares_words(src: *const u64, n: usize, dst: *mut u64, m: usize) -> u64;
}

type Runner<'a, T> = (&'static str, &'a mut dyn FnMut(&[T], &mut [T]));

fn race<T: Copy + Eq + std::ops::Not<Output = T>>(
    label: &str,
    input: &[T],
    expected: &[T],
    runners: &mut [Runner<T>],
) {
    const TRIALS: usize = 7;
    let bytes = size_of_val(input);
    assert_eq!(input.len(), expected.len());
    let mut out = expected.to_vec();
    let mut samples = vec![[0.; TRIALS]; runners.len()];
    let mut counts = vec![1; runners.len()];
    // Rotate the first runner. Calibrate once per runner, outside the samples.
    for trial in 0..=TRIALS {
        for offset in 0..runners.len() {
            let i = (offset + trial) % runners.len();
            let (name, run) = &mut runners[i];
            for (d, &e) in out.iter_mut().zip(expected) {
                *d = !e;
            }
            run(input, &mut out);
            verify(label, name, &out, expected);
            loop {
                let start = Instant::now();
                for _ in 0..counts[i] {
                    run(black_box(input), black_box(&mut out));
                }
                let elapsed = start.elapsed();
                verify(label, name, &out, expected);
                if trial > 0 {
                    samples[i][trial - 1] = elapsed.as_secs_f64() * 1e9 / counts[i] as f64;
                    break;
                }
                if elapsed >= Duration::from_millis(10) {
                    break;
                }
                counts[i] *= 2;
            }
        }
    }
    for ((name, _), mut ns) in runners.iter().zip(samples) {
        ns.sort_by(f64::total_cmp);
        let median = ns[TRIALS / 2];
        println!(
            "{label:<22} {name:<15} {bytes:>7} B  {median:>9.1} ns [{:>8.1}..{:>8.1}] {:>7.2} GB/s",
            ns[0],
            ns[TRIALS - 1],
            bytes as f64 / median
        );
    }
}

fn verify<T: Eq>(label: &str, name: &str, got: &[T], expected: &[T]) {
    if let Some(i) = got.iter().zip(expected).position(|(a, b)| a != b) {
        panic!("{label} {name} mismatch at index {i}");
    }
}

fn random_words(n: usize) -> Vec<u64> {
    let mut x = 0xd1b5_4a32_d192_ed03u64;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        })
        .collect()
}

#[inline(never)]
fn rust_words(src: &[u64], dst: &mut [u64]) {
    for (d, &s) in dst.iter_mut().zip(src) {
        *d = transpose_8x8(s);
    }
}

fn words() {
    let input = random_words(1024);
    let expected: Vec<_> = input
        .iter()
        .map(|&x| {
            let mut y = 0u64;
            for i in 0..64 {
                y |= ((x >> i) & 1) << (8 * (i % 8) + i / 8);
            }
            assert_eq!(transpose_8x8(x), y);
            unsafe {
                assert_eq!(c_word(x), y);
            }
            #[cfg(blood)]
            unsafe {
                assert_eq!(squares_word(x), y);
                assert_eq!(blood_last_trap_code(), 0);
            }
            y
        })
        .collect();
    // The foreign kernels receive disjoint, equally sized slices for the call.
    race(
        "independent squares",
        &input,
        &expected,
        &mut [
            ("Rust", &mut rust_words),
            ("C", &mut |s, d| unsafe {
                c_words(s.as_ptr(), d.as_mut_ptr(), s.len())
            }),
            #[cfg(blood)]
            ("Blood", &mut |s, d| unsafe {
                let count = squares_words(s.as_ptr(), s.len(), d.as_mut_ptr(), d.len());
                assert_eq!(blood_last_trap_code(), 0);
                assert_eq!(count, s.len() as u64);
            }),
        ],
    );
}

fn main() {
    #[cfg(blood)]
    unsafe {
        assert_eq!(blood_thread_enter(), 0);
    }
    #[cfg(reference)]
    planes::check_reference();
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => {
            words();
            for (n, width) in [(8192, 1), (1024, 8), (24, 8), (2728, 3), (336, 24)] {
                planes::compare(n, width);
            }
        }
        [op] if op == "words" => words(),
        [op] if op == "check" => planes::check_blocks(),
        [count, width] => planes::compare(count.parse().unwrap(), width.parse().unwrap()),
        _ => panic!("usage: sport [words | check | ELEMENTS WIDTH]"),
    }
    #[cfg(blood)]
    unsafe {
        blood_thread_leave();
    }
}
