/// Move bit `8*row + column` to `8*column + row`.
///
/// For d = 1, 2, 4, exchange the bits of weight d in the two
/// indices. The mask picks positions with that bit clear in the
/// row and set in the column. Each partner is d rows down and
/// d columns left: `7*d` bits higher in the word. XOR finds pairs
/// that differ, then flips both members of just those pairs.
pub(crate) fn transpose_8x8(mut x: u64) -> u64 {
    let mut t: u64;

    // Swap 1x1 blocks: odd bits of rows 0, 2, 4, 6 with the even
    // bits of the following rows.
    t = (x ^ (x >> 7)) & 0x00AA00AA00AA00AA;
    x = x ^ t ^ (t << 7);

    // Swap 2x2 blocks.
    t = (x ^ (x >> 14)) & 0x0000CCCC0000CCCC;
    x = x ^ t ^ (t << 14);

    // Swap 4x4 blocks.
    t = (x ^ (x >> 28)) & 0x00000000F0F0F0F0;
    x = x ^ t ^ (t << 28);

    x
}
