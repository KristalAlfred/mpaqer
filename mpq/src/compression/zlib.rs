use crate::error::{Error, Result};
use flate2::{Compress, Decompress};

/// Decompress zlib (raw deflate) data.
pub fn decompress(input: &[u8], output: &mut Vec<u8>, expected_size: usize) -> Result<()> {
    output.resize(expected_size, 0);
    let mut decompressor = Decompress::new(true);
    let status = decompressor
        .decompress(input, output, flate2::FlushDecompress::Finish)
        .map_err(|e| Error::Decompression(format!("zlib: {e}")))?;

    match status {
        flate2::Status::Ok | flate2::Status::StreamEnd => {
            let written = decompressor.total_out() as usize;
            output.truncate(written);
            Ok(())
        }
        flate2::Status::BufError => Err(Error::Decompression("zlib: buffer error".into())),
    }
}

/// Compress data using zlib (matching the `Decompress::new(true)` on the read side).
pub fn compress(input: &[u8], level: flate2::Compression) -> Result<Vec<u8>> {
    let mut compressor = Compress::new(level, true);
    let mut output = Vec::with_capacity(input.len());
    compressor
        .compress_vec(input, &mut output, flate2::FlushCompress::Finish)
        .map_err(|e| Error::Compression(format!("zlib: {e}")))?;
    Ok(output)
}
