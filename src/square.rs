/// Transpose an 8x8 bit matrix packed in a u64.
pub(crate) fn transpose_8x8(mut x: u64) -> u64 {
    let mut t: u64;

    // Swap 1x1 blocks (adjacent bits in alternating positions)
    t = (x ^ (x >> 7)) & 0x00AA00AA00AA00AA;
    x = x ^ t ^ (t << 7);

    // Swap 2x2 blocks
    t = (x ^ (x >> 14)) & 0x0000CCCC0000CCCC;
    x = x ^ t ^ (t << 14);

    // Swap 4x4 blocks
    t = (x ^ (x >> 28)) & 0x00000000F0F0F0F0;
    x = x ^ t ^ (t << 28);

    x
}
