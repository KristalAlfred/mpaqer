use crate::error::{Error, Result};
use bzip2::read::BzDecoder;
use std::io::Read;

/// Decompress bzip2 data.
pub fn decompress(input: &[u8], output: &mut Vec<u8>, expected_size: usize) -> Result<()> {
    output.clear();
    output.reserve(expected_size);
    let mut decoder = BzDecoder::new(input);
    decoder
        .read_to_end(output)
        .map_err(|e| Error::Decompression(format!("bzip2: {e}")))?;
    Ok(())
}
