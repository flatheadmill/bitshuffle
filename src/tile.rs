//! Sixteen 8x8 bit squares at once. Each of eight registers holds
//! one row from each square. Lane q belongs to square q throughout
//! the three exchanges; no bits cross a lane boundary.
//!
//! Only compiled on little-endian AArch64 with NEON enabled.

use std::arch::aarch64::*;

type Rows = [uint8x16_t; 8];

// Read 128 bytes as sixteen records of eight bytes. LD4 separates
// offsets modulo four, so a.0 contains offsets 0,4,8,12,... . UZP
// takes alternate lanes to finish separating the eight offsets.
// Safety: p points to at least 128 readable bytes.
#[inline(always)]
unsafe fn deinterleave(p: *const u8) -> Rows {
    unsafe {
        let a = vld4q_u8(p);
        let b = vld4q_u8(p.add(64));
        [
            vuzp1q_u8(a.0, b.0),
            vuzp1q_u8(a.1, b.1),
            vuzp1q_u8(a.2, b.2),
            vuzp1q_u8(a.3, b.3),
            vuzp2q_u8(a.0, b.0),
            vuzp2q_u8(a.1, b.1),
            vuzp2q_u8(a.2, b.2),
            vuzp2q_u8(a.3, b.3),
        ]
    }
}

// Reverse the byte separation: pair rows four apart, then ST4.
// Safety: p points to at least 128 writable bytes.
#[inline(always)]
unsafe fn interleave(p: *mut u8, v: Rows) {
    unsafe {
        vst4q_u8(
            p,
            uint8x16x4_t(
                vzip1q_u8(v[0], v[4]),
                vzip1q_u8(v[1], v[5]),
                vzip1q_u8(v[2], v[6]),
                vzip1q_u8(v[3], v[7]),
            ),
        );
        vst4q_u8(
            p.add(64),
            uint8x16x4_t(
                vzip2q_u8(v[0], v[4]),
                vzip2q_u8(v[1], v[5]),
                vzip2q_u8(v[2], v[6]),
                vzip2q_u8(v[3], v[7]),
            ),
        );
    }
}

// Exchange the high bits of the first row with the low bits of the
// second in pairs, then in nibbles, then in whole bytes. E.g. at
// distance one row 0 keeps bits 0,2,4,6 and takes the even bits of
// row 1 shifted left. Row 1 gets the complementary half. For the
// last stage a shift-and-insert already has the right nibble mask.
#[inline(always)]
fn butterfly(mut v: Rows) -> Rows {
    // SAFETY: the target guarantees NEON; these operations use only registers.
    unsafe {
        for i in [0, 2, 4, 6] {
            let (a, b) = (v[i], v[i + 1]);
            let m = vdupq_n_u8(0xaa);
            v[i] = vbslq_u8(m, vshlq_n_u8::<1>(b), a);
            v[i + 1] = vbslq_u8(m, b, vshrq_n_u8::<1>(a));
        }
        for i in [0, 1, 4, 5] {
            let (a, b) = (v[i], v[i + 2]);
            let m = vdupq_n_u8(0xcc);
            v[i] = vbslq_u8(m, vshlq_n_u8::<2>(b), a);
            v[i + 2] = vbslq_u8(m, b, vshrq_n_u8::<2>(a));
        }
        for i in 0..4 {
            let (a, b) = (v[i], v[i + 4]);
            v[i] = vsliq_n_u8::<4>(a, b);
            v[i + 4] = vsriq_n_u8::<4>(b, a);
        }
        v
    }
}

// Safety for both directions: tile spans 128 bytes. Each of the eight
// addresses planes + i*stride spans 16 bytes. Source and destination
// must be disjoint, readable and writable respectively.
#[inline(always)]
unsafe fn into_planes(tile: *const u8, planes: *mut u8, stride: usize) {
    unsafe {
        let v = butterfly(deinterleave(tile));
        for (i, row) in v.into_iter().enumerate() {
            vst1q_u8(planes.add(i * stride), row);
        }
    }
}

#[inline(always)]
unsafe fn from_planes(planes: *const u8, tile: *mut u8, stride: usize) {
    unsafe {
        let v = std::array::from_fn(|i| vld1q_u8(planes.add(i * stride)));
        interleave(tile, butterfly(v));
    }
}

// For eight-byte elements, first split 128 elements into eight
// 128-byte channels on the stack. Each channel then uses exactly the
// same kernel as one-byte elements. Reverse these steps to unshuffle.
// Specialize by width so the one-byte path needs no staging buffer.
pub(super) fn transform<const INVERSE: bool, const WIDTH: usize>(src: &[u8], dst: &mut [u8]) {
    assert!(WIDTH == 1 || WIDTH == 8);
    assert_eq!(src.len(), dst.len());
    let n = src.len() / WIDTH;
    assert!(n >= 128 && n.is_multiple_of(8));
    let stride = n / 8;
    let mut scratch = [[0u8; 128]; 8];
    // Anchor the last tile at the end of the block. In the overlap
    // both passes read the same immutable groups of eight and write
    // identical bytes, with the same full-block plane stride.
    for t in (0..n).step_by(128) {
        let e = t.min(n - 128);
        let start = e * WIDTH;
        let offset = e / 8;
        // SAFETY: e is a multiple of eight with e + 128 <= n, so
        // offset + 16 <= stride. Each of the 8*width planes therefore
        // contains a whole vector here. The element side has 128*width
        // bytes from start, accessed as width consecutive 128-byte
        // tiles. Each scratch channel holds eight 16-byte vectors.
        // All loads/stores use byte pointers; the three buffers are
        // disjoint and no pointer survives this iteration.
        unsafe {
            if WIDTH == 1 {
                if INVERSE {
                    from_planes(
                        src.as_ptr().add(offset),
                        dst.as_mut_ptr().add(start),
                        stride,
                    );
                } else {
                    into_planes(
                        src.as_ptr().add(start),
                        dst.as_mut_ptr().add(offset),
                        stride,
                    );
                }
            } else if INVERSE {
                for (j, channel) in scratch.iter_mut().enumerate() {
                    from_planes(
                        src.as_ptr().add(j * n + offset),
                        channel.as_mut_ptr(),
                        stride,
                    );
                }
                for i in 0..8 {
                    let rows = std::array::from_fn(|j| vld1q_u8(scratch[j].as_ptr().add(i * 16)));
                    interleave(dst.as_mut_ptr().add(start + i * 128), rows);
                }
            } else {
                for i in 0..8 {
                    let rows = deinterleave(src.as_ptr().add(start + i * 128));
                    for (channel, row) in scratch.iter_mut().zip(rows) {
                        vst1q_u8(channel.as_mut_ptr().add(i * 16), row);
                    }
                }
                for (j, channel) in scratch.iter().enumerate() {
                    into_planes(
                        channel.as_ptr(),
                        dst.as_mut_ptr().add(j * n + offset),
                        stride,
                    );
                }
            }
        }
    }
}
