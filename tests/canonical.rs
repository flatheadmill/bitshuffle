use bitshuffle::{bitshuffle, bitunshuffle};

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
        let input = decode_hex(fields.next().unwrap());
        let shuffled = decode_hex(fields.next().unwrap());

        assert!(fields.next().is_none());
        assert_eq!(input.len(), element_count * element_size);
        assert_eq!(shuffled.len(), input.len());
        assert_eq!(
            bitshuffle(&input, element_count, element_size),
            shuffled,
            "fixture line {}",
            line_number + 1
        );
        assert_eq!(
            bitunshuffle(&shuffled, element_count, element_size),
            input,
            "fixture line {}",
            line_number + 1
        );
    }
}
