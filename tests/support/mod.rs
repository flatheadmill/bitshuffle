/// Independent specification: set one destination bit at a time. No
/// packed words, square transposes or library block splitting.
pub fn expected(input: &[u8], width: usize, block: usize) -> Vec<u8> {
    let count = input.len() / width;
    let mut output = vec![0; input.len()];
    for e in 0..count {
        let base = e / block * block;
        let n = block.min(count - base) / 8 * 8;
        for j in 0..width {
            let b = input[e * width + j];
            if e - base >= n {
                output[e * width + j] = b;
                continue;
            }
            for k in 0..8 {
                let index = base * width + (8 * j + k) * (n / 8) + (e - base) / 8;
                output[index] |= ((b >> k) & 1) << (e % 8);
            }
        }
    }
    output
}
