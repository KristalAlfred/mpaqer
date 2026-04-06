pub mod adpcm;
pub mod bzip2;
pub mod huffman;
pub mod pkware;
pub mod zlib;

use crate::error::{Error, Result};
use crate::types::{Compression, FileFlags};

/// Decompress a sector's data based on the file flags and compression mask.
///
/// For `IMPLODE` files, the data is directly PKWARE-exploded (no mask byte).
/// For `COMPRESS` files, the first byte is a compression mask indicating
/// which algorithms were applied, in a fixed order.
pub fn decompress_sector(data: &[u8], expected_size: usize, flags: FileFlags) -> Result<Vec<u8>> {
    if data.len() == expected_size {
        return Ok(data.to_vec());
    }

    // IMPLODE flag: straight PKWARE explode, no compression mask byte
    if flags.contains(FileFlags::IMPLODE) {
        let mut output = Vec::new();
        pkware::decompress(data, &mut output, expected_size)?;
        return Ok(output);
    }

    if !flags.contains(FileFlags::COMPRESS) || data.is_empty() {
        return Ok(data.to_vec());
    }

    // First byte is the compression mask
    let mask = Compression::from_bits_retain(data[0]);
    let remaining = &data[1..];
    let mut current = Vec::new();

    // Apply decompressors in StormLib's dcmp_table order:
    // bzip2 → pkware → zlib → huffman → adpcm_stereo → adpcm_mono
    let steps: &[(Compression, &str)] = &[
        (Compression::BZIP2, "bzip2"),
        (Compression::PKWARE, "pkware"),
        (Compression::ZLIB, "zlib"),
        (Compression::HUFFMAN, "huffman"),
        (Compression::ADPCM_STEREO, "adpcm_stereo"),
        (Compression::ADPCM_MONO, "adpcm_mono"),
    ];

    let mut applied = Compression::empty();
    let mut step_count = 0;
    for &(flag, _) in steps {
        if mask.contains(flag) {
            step_count += 1;
        }
    }

    if step_count == 0 {
        return Err(Error::UnsupportedCompression(data[0]));
    }

    for &(flag, _name) in steps {
        if !mask.contains(flag) {
            continue;
        }

        let out_size = expected_size;

        let input = if current.is_empty() {
            remaining
        } else {
            &current
        };

        let mut output = Vec::new();
        match flag {
            Compression::BZIP2 => bzip2::decompress(input, &mut output, out_size)?,
            Compression::PKWARE => pkware::decompress(input, &mut output, out_size)?,
            Compression::ZLIB => zlib::decompress(input, &mut output, out_size)?,
            Compression::HUFFMAN => huffman::decompress(input, &mut output, out_size)?,
            Compression::ADPCM_STEREO => adpcm::decompress_stereo(input, &mut output, out_size)?,
            Compression::ADPCM_MONO => adpcm::decompress_mono(input, &mut output, out_size)?,
            _ => return Err(Error::UnsupportedCompression(flag.bits())),
        };

        applied |= flag;
        current = output;
    }

    // Check for unknown bits
    let unknown = mask.bits() & !applied.bits();
    if unknown != 0 {
        return Err(Error::UnsupportedCompression(unknown));
    }

    Ok(current)
}

/// Compress a sector for writing. Returns `None` if compression doesn't reduce size.
pub fn compress_sector(data: &[u8], level: flate2::Compression) -> Option<Vec<u8>> {
    let compressed = match zlib::compress(data, level) {
        Ok(c) => c,
        Err(_) => return None,
    };

    // +1 for the mask byte
    if compressed.len() + 1 >= data.len() {
        return None;
    }

    let mut result = Vec::with_capacity(1 + compressed.len());
    result.push(Compression::ZLIB.bits());
    result.extend_from_slice(&compressed);
    Some(result)
}
