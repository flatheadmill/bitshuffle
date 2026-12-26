use crate::square::transpose_8x8;

// Each square covers one byte offset in eight consecutive elements.
// In element order those bytes are width apart. In plane order they
// are groups apart. Only the square itself is its own inverse.
pub(crate) fn block<const INVERSE: bool>(src: &[u8], dst: &mut [u8], width: usize) {
    let n = src.len() / width;
    let groups = n / 8;
    for j in 0..width {
        for q in 0..groups {
            let element = 8 * q * width + j;
            let plane = j * n + q;
            if INVERSE {
                square(&src[plane..], groups, &mut dst[element..], width);
            } else {
                square(&src[element..], width, &mut dst[plane..], groups);
            }
        }
    }
}

#[inline]
fn square(src: &[u8], read_step: usize, dst: &mut [u8], write_step: usize) {
    let bytes = std::array::from_fn(|r| src[r * read_step]);
    let packed = transpose_8x8(u64::from_le_bytes(bytes)).to_le_bytes();
    for (k, byte) in packed.into_iter().enumerate() {
        dst[k * write_step] = byte;
    }
}
