use crate::compression;
use crate::crypto;
use crate::error::{Error, Result};
use crate::header::MpqHeader;
use crate::tables::BlockEntry;
use crate::types::*;
use std::io::{Read, Seek, SeekFrom};

/// Read an entire file from an MPQ archive.
///
/// This handles sector-based reading, decryption, and decompression.
pub fn read_file<R: Read + Seek>(
    reader: &mut R,
    header: &MpqHeader,
    block: &BlockEntry,
    hi_offset: u16,
    file_key: Option<u32>,
) -> Result<Vec<u8>> {
    if !block.exists() {
        return Err(Error::FileDeleted);
    }

    if block.file_size == 0 {
        return Ok(Vec::new());
    }

    let flags = block.flags;

    // 64-bit file offset within the archive
    let file_offset_in_archive = block.offset as u64 | ((hi_offset as u64) << 32);
    let raw_file_pos = header.archive_offset + file_offset_in_archive;

    // Encrypted files need a key
    let needs_key = flags.contains(FileFlags::ENCRYPTED);
    let key = if needs_key {
        file_key.ok_or(Error::UnknownFileKey)?
    } else {
        0
    };

    if flags.contains(FileFlags::SINGLE_UNIT) {
        read_single_unit(reader, raw_file_pos, block, key)
    } else {
        read_sectored(reader, header, raw_file_pos, block, key)
    }
}

/// Read a file stored as a single unit (one blob, not split into sectors).
fn read_single_unit<R: Read + Seek>(
    reader: &mut R,
    raw_file_pos: u64,
    block: &BlockEntry,
    key: u32,
) -> Result<Vec<u8>> {
    let flags = block.flags;
    let compressed_size = block.compressed_size as usize;
    let file_size = block.file_size as usize;

    // Read raw data
    reader.seek(SeekFrom::Start(raw_file_pos))?;
    let mut raw = vec![0u8; compressed_size];
    reader.read_exact(&mut raw)?;

    // Decrypt if needed
    if flags.contains(FileFlags::ENCRYPTED) {
        crypto::decrypt_block(&mut raw, key);
    }

    // Decompress if compressed and sizes differ
    let is_compressed = flags.intersects(FileFlags::COMPRESS | FileFlags::IMPLODE);
    if is_compressed && compressed_size < file_size {
        compression::decompress_sector(&raw, file_size, flags)
    } else {
        raw.truncate(file_size);
        Ok(raw)
    }
}

/// Read a file stored in sectors.
fn read_sectored<R: Read + Seek>(
    reader: &mut R,
    header: &MpqHeader,
    raw_file_pos: u64,
    block: &BlockEntry,
    key: u32,
) -> Result<Vec<u8>> {
    let flags = block.flags;
    let file_size = block.file_size as usize;
    let sector_size = header.sector_size() as usize;
    let is_compressed = flags.intersects(FileFlags::COMPRESS | FileFlags::IMPLODE);

    // Number of data sectors
    let sector_count = file_size.div_ceil(sector_size);

    // Load sector offset table if file is compressed/imploded
    let sector_offsets = if is_compressed {
        let table_entries = sector_count + 1;
        // Sector CRC appends an extra entry
        let extra = if flags.contains(FileFlags::SECTOR_CRC) {
            1
        } else {
            0
        };
        let total_entries = table_entries + extra;
        let table_size = total_entries * 4;

        reader.seek(SeekFrom::Start(raw_file_pos))?;
        let mut table_data = vec![0u8; table_size];
        reader.read_exact(&mut table_data)?;

        // The sector offset table is encrypted with (key - 1)
        if flags.contains(FileFlags::ENCRYPTED) {
            crypto::decrypt_block(&mut table_data, key.wrapping_sub(1));
        }

        let offsets: Vec<u32> = table_data
            .chunks_exact(4)
            .take(table_entries)
            .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
            .collect();

        Some(offsets)
    } else {
        None
    };

    let mut output = Vec::with_capacity(file_size);

    for i in 0..sector_count {
        let bytes_remaining = file_size - output.len();
        let this_sector_size = bytes_remaining.min(sector_size);

        let (raw_offset, raw_size) = if let Some(ref offsets) = sector_offsets {
            let off = offsets[i] as u64;
            let next_off = offsets[i + 1] as u64;
            (off, (next_off - off) as usize)
        } else {
            // Uncompressed, unencrypted: sectors are at fixed positions
            let off = (i * sector_size) as u64;
            (off, this_sector_size)
        };

        // Read raw sector data
        reader.seek(SeekFrom::Start(raw_file_pos + raw_offset))?;
        let mut sector_data = vec![0u8; raw_size];
        reader.read_exact(&mut sector_data)?;

        // Decrypt sector with (key + sector_index)
        if flags.contains(FileFlags::ENCRYPTED) {
            crypto::decrypt_block(&mut sector_data, key.wrapping_add(i as u32));
        }

        // Decompress if the raw size is smaller than the expected sector size
        if is_compressed && raw_size < this_sector_size {
            let decompressed =
                compression::decompress_sector(&sector_data, this_sector_size, flags)?;
            output.extend_from_slice(&decompressed);
        } else {
            output.extend_from_slice(&sector_data[..this_sector_size.min(raw_size)]);
        }
    }

    output.truncate(file_size);
    Ok(output)
}

/// Compute the file key for a named file in the archive.
pub fn compute_file_key(name: &str, block: &BlockEntry, hi_offset: u16) -> u32 {
    let offset = block.offset as u64 | ((hi_offset as u64) << 32);
    crypto::file_key(name, offset, block.file_size, block.flags)
}
