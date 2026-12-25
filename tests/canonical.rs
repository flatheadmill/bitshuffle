use bitshuffle::{bitshuffle, bitshuffle_into, bitunshuffle, bitunshuffle_into};

fn decode_hex(hex: &str) -> Vec<u8> {
    assert!(hex.len().is_multiple_of(2));
    (0..hex.len())
        .step_by(2)
        .map(|offset| u8::from_str_radix(&hex[offset..offset + 2], 16).unwrap())
        .collect()
}

#[test]
fn test_canonical_fixtures() {
    for (line_number, line) in include_str!("fixtures/canonical.txt").lines().enumerate() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }

        let mut fields = line.split_whitespace();
        let element_count: usize = fields.next().unwrap().parse().unwrap();
        let element_size: usize = fields.next().unwrap().parse().unwrap();
        let block_size: usize = fields.next().unwrap().parse().unwrap();
        let input = decode_hex(fields.next().unwrap());
        let shuffled = decode_hex(fields.next().unwrap());

        assert!(fields.next().is_none());
        assert_eq!(input.len(), element_count * element_size);
        assert_eq!(shuffled.len(), input.len());
        let mut out = vec![0; input.len()];
        bitshuffle_into(&input, &mut out, element_size, block_size).unwrap();
        assert_eq!(out, shuffled, "shuffle fixture line {}", line_number + 1);
        out.fill(0);
        bitunshuffle_into(&shuffled, &mut out, element_size, block_size).unwrap();
        assert_eq!(out, input, "unshuffle fixture line {}", line_number + 1);

        if element_count == block_size {
            assert_eq!(bitshuffle(&input, element_count, element_size), shuffled);
            assert_eq!(bitunshuffle(&shuffled, element_count, element_size), input);
        }
    }
}
