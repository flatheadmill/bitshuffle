//! Bitshuffle rearranges bits of fixed-width elements without changing
//! the byte count. It does not compress the data or write a header.
//!
//! Within a block of `n` elements, bit `k` (low bit first) of byte `j`
//! of element `e` moves to bit `e % 8` of byte
//! `(8*j + k)*(n/8) + e/8`. Byte offsets are in memory order.
//!
//! [`bitshuffle_into`] and [`bitunshuffle_into`] operate on caller buffers.
//! On little-endian AArch64 targets with NEON, one- and eight-byte
//! elements use 128-element tiles when a full tile fits. All other
//! cases use the scalar square transpose. No heap scratch is needed.
//!
//! The decoder needs the same element width and block size as the encoder.
//!
//! ```
//! use bitshuffle::{bitshuffle_into, bitunshuffle_into};
//!
//! let mut bytes = [0u8; 75]; // 25 three-byte elements
//! bytes[17 * 3 + 1] = 1 << 2;
//! bytes[74] = 42;
//! let mut planes = [0u8; 75];
//! bitshuffle_into(&bytes, &mut planes, 3, 16)?;
//! assert_eq!(planes[58], 1 << 1); // second block: eight elements
//! assert_eq!(planes[74], 42);     // last element: copied as-is
//! let mut decoded = [0u8; 75];
//! bitunshuffle_into(&planes, &mut decoded, 3, 16)?;
//! assert_eq!(decoded, bytes);
//! # Ok::<(), bitshuffle::Error>(())
//! ```

mod square;
#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
mod tile;
use square::transpose_8x8;

/// An invalid shape. The output is untouched on error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    ZeroWidth,
    PartialElement,
    LengthMismatch,
    InvalidBlockSize,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ZeroWidth => "element size must be positive",
            Self::PartialElement => "input ends mid-element",
            Self::LengthMismatch => "input and output lengths differ",
            Self::InvalidBlockSize => "block size must be a positive multiple of eight elements",
        })
    }
}

impl std::error::Error for Error {}

/// The default block size in elements used by the C reference for a
/// given width in bytes. A zero width returns [`Error::ZeroWidth`].
pub fn default_block_size(element_size: usize) -> Result<usize, Error> {
    let target = 8192usize
        .checked_div(element_size)
        .ok_or(Error::ZeroWidth)?;
    Ok((target / 8 * 8).max(128))
}

/// Shuffle whole elements of `element_size` bytes like C's `bshuf_bitshuffle`.
///
/// `block_size` is in **elements**. All full blocks and one possible
/// shorter multiple of eight are shuffled separately. The last zero to
/// seven elements are copied unchanged. No heap allocation or alignment
/// beyond a byte is required.
///
/// # Errors
///
/// The buffers must have equal lengths divisible by the positive element
/// size. The block size must be a positive multiple of eight. To match
/// C's block size zero, pass the result of [`default_block_size`].
pub fn bitshuffle_into(
    input: &[u8],
    output: &mut [u8],
    element_size: usize,
    block_size: usize,
) -> Result<(), Error> {
    transform::<false>(input, output, element_size, block_size)
}

/// Undo [`bitshuffle_into`] using the same element width and block size.
///
/// # Errors
///
/// The same shape checks apply in both directions. There is no metadata
/// to detect a valid but incorrect width or block size.
pub fn bitunshuffle_into(
    input: &[u8],
    output: &mut [u8],
    element_size: usize,
    block_size: usize,
) -> Result<(), Error> {
    transform::<true>(input, output, element_size, block_size)
}

fn transform<const INVERSE: bool>(
    input: &[u8],
    output: &mut [u8],
    width: usize,
    block_size: usize,
) -> Result<(), Error> {
    if width == 0 {
        return Err(Error::ZeroWidth);
    }
    if !input.len().is_multiple_of(width) {
        return Err(Error::PartialElement);
    }
    if input.len() != output.len() {
        return Err(Error::LengthMismatch);
    }
    if block_size == 0 || !block_size.is_multiple_of(8) {
        return Err(Error::InvalidBlockSize);
    }

    let count = input.len() / width;
    let whole = count - count % 8;
    let end = whole * width;
    output[end..].copy_from_slice(&input[end..]);
    if whole == 0 {
        return Ok(());
    }

    // Limit the requested count before multiplying, even for a block
    // much larger than the input. The final chunk sets its own stride.
    let bytes = block_size.min(whole) * width;
    for (src, dst) in input[..end]
        .chunks(bytes)
        .zip(output[..end].chunks_mut(bytes))
    {
        block::<INVERSE>(src, dst, width);
    }
    Ok(())
}

// Each square covers one byte offset in eight consecutive elements.
// In element order those bytes are width apart. In plane order they
// are groups apart. Only the square itself is its own inverse.
fn block<const INVERSE: bool>(src: &[u8], dst: &mut [u8], width: usize) {
    let n = src.len() / width;
    #[cfg(all(
        target_arch = "aarch64",
        target_feature = "neon",
        target_endian = "little"
    ))]
    if n >= 128 && matches!(width, 1 | 8) {
        tile::transform::<INVERSE>(src, dst, width);
        return;
    }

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

/// Shuffle one exact block, allocating the output.
///
/// # Panics
///
/// Panics unless the input contains exactly `element_count` whole elements
/// of positive width and the count is a multiple of eight.
pub fn bitshuffle(input: &[u8], element_count: usize, element_size: usize) -> Vec<u8> {
    exact::<false>(input, element_count, element_size)
}

/// Unshuffle one exact block, allocating the output.
///
/// # Panics
///
/// Panics on the same invalid shapes as [`bitshuffle`].
pub fn bitunshuffle(input: &[u8], element_count: usize, element_size: usize) -> Vec<u8> {
    exact::<true>(input, element_count, element_size)
}

fn exact<const INVERSE: bool>(input: &[u8], count: usize, width: usize) -> Vec<u8> {
    assert!(
        count.is_multiple_of(8),
        "element_count must be divisible by 8"
    );
    assert_ne!(width, 0);
    assert_eq!(count.checked_mul(width), Some(input.len()));
    let mut output = vec![0; input.len()];
    transform::<INVERSE>(input, &mut output, width, count.max(8)).unwrap();
    output
}
