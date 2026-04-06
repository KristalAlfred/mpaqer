use crate::error::{Error, Result};
use crate::types::*;
use std::io::{Read, Seek, SeekFrom};

/// Parsed MPQ header (v1 and v2 fields).
#[derive(Debug, Clone)]
pub struct MpqHeader {
    /// Offset of this header within the file
    pub archive_offset: u64,
    /// Header size in bytes (0x20 for v1, 0x2C for v2)
    pub header_size: u32,
    /// 32-bit archive size (deprecated in v2, but still present)
    pub archive_size: u32,
    /// Format version (0 = v1, 1 = v2)
    pub format_version: u16,
    /// Sector size shift (actual sector size = 512 << sector_size_shift)
    pub sector_size_shift: u16,
    /// Offset to hash table relative to archive start (32-bit)
    pub hash_table_offset: u32,
    /// Offset to block table relative to archive start (32-bit)
    pub block_table_offset: u32,
    /// Number of entries in the hash table
    pub hash_table_size: u32,
    /// Number of entries in the block table
    pub block_table_size: u32,

    // v2 extensions
    /// Offset to hi-block table relative to archive start (64-bit, v2+)
    pub hi_block_table_offset: u64,
    /// High 16 bits of hash table offset (v2+)
    pub hash_table_offset_hi: u16,
    /// High 16 bits of block table offset (v2+)
    pub block_table_offset_hi: u16,
}

impl MpqHeader {
    /// Actual sector size in bytes.
    pub fn sector_size(&self) -> u32 {
        512 << self.sector_size_shift
    }

    /// Full 64-bit hash table position relative to archive start.
    pub fn hash_table_pos(&self) -> u64 {
        if self.format_version >= FORMAT_VERSION_2 {
            self.hash_table_offset as u64 | ((self.hash_table_offset_hi as u64) << 32)
        } else {
            self.hash_table_offset as u64
        }
    }

    /// Full 64-bit block table position relative to archive start.
    pub fn block_table_pos(&self) -> u64 {
        if self.format_version >= FORMAT_VERSION_2 {
            self.block_table_offset as u64 | ((self.block_table_offset_hi as u64) << 32)
        } else {
            self.block_table_offset as u64
        }
    }

    /// Absolute file offset of the hash table.
    pub fn hash_table_file_pos(&self) -> u64 {
        self.archive_offset + self.hash_table_pos()
    }

    /// Absolute file offset of the block table.
    pub fn block_table_file_pos(&self) -> u64 {
        self.archive_offset + self.block_table_pos()
    }

    /// Absolute file offset of the hi-block table (v2 only, 0 if absent).
    pub fn hi_block_table_file_pos(&self) -> u64 {
        if self.format_version >= FORMAT_VERSION_2 && self.hi_block_table_offset != 0 {
            self.archive_offset + self.hi_block_table_offset
        } else {
            0
        }
    }

    /// Serialize this header as a v1 (0x20 byte) header.
    pub fn to_v1_bytes(&self) -> [u8; 0x20] {
        let mut buf = [0u8; 0x20];
        buf[0..4].copy_from_slice(&MPQ_MAGIC.to_le_bytes());
        buf[4..8].copy_from_slice(&HEADER_SIZE_V1.to_le_bytes());
        buf[8..12].copy_from_slice(&self.archive_size.to_le_bytes());
        buf[12..14].copy_from_slice(&FORMAT_VERSION_1.to_le_bytes());
        buf[14..16].copy_from_slice(&self.sector_size_shift.to_le_bytes());
        buf[16..20].copy_from_slice(&self.hash_table_offset.to_le_bytes());
        buf[20..24].copy_from_slice(&self.block_table_offset.to_le_bytes());
        buf[24..28].copy_from_slice(&self.hash_table_size.to_le_bytes());
        buf[28..32].copy_from_slice(&self.block_table_size.to_le_bytes());
        buf
    }
}

/// Read a little-endian u32 from a byte slice at the given offset.
fn read_u32(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
}

fn read_u16(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(data[offset..offset + 2].try_into().unwrap())
}

fn read_u64(data: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(data[offset..offset + 8].try_into().unwrap())
}

/// Parse an MPQ header from a byte buffer.
/// `archive_offset` is the file position where the header was found.
pub fn parse_header(data: &[u8], archive_offset: u64) -> Result<MpqHeader> {
    if data.len() < HEADER_SIZE_V1 as usize {
        return Err(Error::HeaderTooSmall(data.len() as u32));
    }

    let magic = read_u32(data, 0);
    if magic != MPQ_MAGIC {
        return Err(Error::BadMagic);
    }

    let header_size = read_u32(data, 4);
    let archive_size = read_u32(data, 8);
    let format_version = read_u16(data, 12);
    let sector_size_shift = read_u16(data, 14);
    let hash_table_offset = read_u32(data, 16);
    let block_table_offset = read_u32(data, 20);
    let hash_table_size = read_u32(data, 24);
    let block_table_size = read_u32(data, 28);

    if format_version > FORMAT_VERSION_2 {
        return Err(Error::UnsupportedVersion(format_version));
    }

    let mut header = MpqHeader {
        archive_offset,
        header_size,
        archive_size,
        format_version,
        sector_size_shift,
        hash_table_offset,
        block_table_offset,
        hash_table_size,
        block_table_size,
        hi_block_table_offset: 0,
        hash_table_offset_hi: 0,
        block_table_offset_hi: 0,
    };

    // Parse v2 extensions if available
    if format_version >= FORMAT_VERSION_2 && data.len() >= HEADER_SIZE_V2 as usize {
        header.hi_block_table_offset = read_u64(data, 32);
        header.hash_table_offset_hi = read_u16(data, 40);
        header.block_table_offset_hi = read_u16(data, 42);
    }

    Ok(header)
}

/// Scan a reader for an MPQ header, searching at 0x200-byte aligned offsets.
/// Returns the parsed header if found.
pub fn find_header<R: Read + Seek>(reader: &mut R) -> Result<MpqHeader> {
    let file_size = reader.seek(SeekFrom::End(0))?;
    reader.seek(SeekFrom::Start(0))?;

    let mut buf = [0u8; HEADER_SIZE_V2 as usize];
    let mut offset: u64 = 0;

    while offset + HEADER_SIZE_V1 as u64 <= file_size {
        reader.seek(SeekFrom::Start(offset))?;

        // Try reading up to v2 header size
        let bytes_available = (file_size - offset).min(buf.len() as u64) as usize;
        reader.read_exact(&mut buf[..bytes_available])?;

        if read_u32(&buf, 0) == MPQ_MAGIC {
            if let Ok(header) = parse_header(&buf[..bytes_available], offset) {
                return Ok(header);
            }
        }

        offset += MPQ_HEADER_SEARCH_ALIGNMENT;
    }

    Err(Error::BadMagic)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn make_v1_header(hash_table_size: u32, block_table_size: u32) -> Vec<u8> {
        let mut buf = vec![0u8; HEADER_SIZE_V1 as usize];
        buf[0..4].copy_from_slice(&MPQ_MAGIC.to_le_bytes());
        buf[4..8].copy_from_slice(&HEADER_SIZE_V1.to_le_bytes());
        buf[8..12].copy_from_slice(&0x1000u32.to_le_bytes()); // archive size
        buf[12..14].copy_from_slice(&FORMAT_VERSION_1.to_le_bytes());
        buf[14..16].copy_from_slice(&3u16.to_le_bytes()); // sector shift => 4096 byte sectors
        buf[16..20].copy_from_slice(&0x100u32.to_le_bytes()); // hash table offset
        buf[20..24].copy_from_slice(&0x200u32.to_le_bytes()); // block table offset
        buf[24..28].copy_from_slice(&hash_table_size.to_le_bytes());
        buf[28..32].copy_from_slice(&block_table_size.to_le_bytes());
        buf
    }

    #[test]
    fn parse_v1() {
        let data = make_v1_header(16, 8);
        let h = parse_header(&data, 0).unwrap();
        assert_eq!(h.format_version, 0);
        assert_eq!(h.sector_size(), 4096);
        assert_eq!(h.hash_table_size, 16);
        assert_eq!(h.block_table_size, 8);
        assert_eq!(h.hash_table_pos(), 0x100);
        assert_eq!(h.block_table_pos(), 0x200);
    }

    #[test]
    fn find_header_at_start() {
        let data = make_v1_header(4, 2);
        let mut cursor = Cursor::new(data);
        let h = find_header(&mut cursor).unwrap();
        assert_eq!(h.archive_offset, 0);
    }

    #[test]
    fn bad_magic() {
        let data = vec![0u8; 64];
        assert!(parse_header(&data, 0).is_err());
    }

    #[test]
    fn v1_roundtrip() {
        let header = MpqHeader {
            archive_offset: 0,
            header_size: HEADER_SIZE_V1,
            archive_size: 0x5000,
            format_version: FORMAT_VERSION_1,
            sector_size_shift: 3,
            hash_table_offset: 0x1000,
            block_table_offset: 0x2000,
            hash_table_size: 16,
            block_table_size: 8,
            hi_block_table_offset: 0,
            hash_table_offset_hi: 0,
            block_table_offset_hi: 0,
        };
        let bytes = header.to_v1_bytes();
        let parsed = parse_header(&bytes, 0).unwrap();
        assert_eq!(parsed.archive_size, 0x5000);
        assert_eq!(parsed.sector_size_shift, 3);
        assert_eq!(parsed.hash_table_offset, 0x1000);
        assert_eq!(parsed.block_table_offset, 0x2000);
        assert_eq!(parsed.hash_table_size, 16);
        assert_eq!(parsed.block_table_size, 8);
    }
}
