use crate::crypto;
use crate::error::Result;
use crate::types::*;

/// A single entry in the MPQ hash table (16 bytes).
#[derive(Debug, Clone, Copy)]
pub struct HashEntry {
    pub hash_a: u32,
    pub hash_b: u32,
    pub locale: u16,
    pub platform: u8,
    pub flags: u8,
    pub block_index: u32,
}

impl HashEntry {
    pub fn is_free(&self) -> bool {
        self.block_index == HASH_ENTRY_FREE
    }

    pub fn is_deleted(&self) -> bool {
        self.block_index == HASH_ENTRY_DELETED
    }

    pub fn is_occupied(&self) -> bool {
        !self.is_free() && !self.is_deleted()
    }

    /// Masked block index (upper 4 bits stripped).
    pub fn masked_block_index(&self) -> u32 {
        self.block_index & BLOCK_INDEX_MASK
    }

    /// Serialize this entry to 16 bytes (little-endian).
    pub fn to_bytes(&self) -> [u8; 16] {
        let mut buf = [0u8; 16];
        buf[0..4].copy_from_slice(&self.hash_a.to_le_bytes());
        buf[4..8].copy_from_slice(&self.hash_b.to_le_bytes());
        buf[8..10].copy_from_slice(&self.locale.to_le_bytes());
        buf[10] = self.platform;
        buf[11] = self.flags;
        buf[12..16].copy_from_slice(&self.block_index.to_le_bytes());
        buf
    }

    /// Create a free (empty) hash entry.
    pub fn free() -> Self {
        HashEntry {
            hash_a: HASH_ENTRY_FREE,
            hash_b: HASH_ENTRY_FREE,
            locale: 0xFFFF,
            platform: 0xFF,
            flags: 0xFF,
            block_index: HASH_ENTRY_FREE,
        }
    }
}

/// A single entry in the MPQ block table (16 bytes).
#[derive(Debug, Clone, Copy)]
pub struct BlockEntry {
    /// File offset relative to archive start (32-bit low part)
    pub offset: u32,
    /// Compressed size of the file data
    pub compressed_size: u32,
    /// Uncompressed file size
    pub file_size: u32,
    /// File flags
    pub flags: FileFlags,
}

impl BlockEntry {
    pub fn exists(&self) -> bool {
        self.flags.contains(FileFlags::EXISTS)
    }

    /// Serialize this entry to 16 bytes (little-endian).
    pub fn to_bytes(&self) -> [u8; 16] {
        let mut buf = [0u8; 16];
        buf[0..4].copy_from_slice(&self.offset.to_le_bytes());
        buf[4..8].copy_from_slice(&self.compressed_size.to_le_bytes());
        buf[8..12].copy_from_slice(&self.file_size.to_le_bytes());
        buf[12..16].copy_from_slice(&self.flags.bits().to_le_bytes());
        buf
    }
}

/// Parse the hash table from raw decrypted bytes.
pub fn parse_hash_table(data: &[u8]) -> Vec<HashEntry> {
    data.chunks_exact(16)
        .map(|chunk| {
            let hash_a = u32::from_le_bytes(chunk[0..4].try_into().unwrap());
            let hash_b = u32::from_le_bytes(chunk[4..8].try_into().unwrap());
            let locale = u16::from_le_bytes(chunk[8..10].try_into().unwrap());
            let platform = chunk[10];
            let flags = chunk[11];
            let block_index = u32::from_le_bytes(chunk[12..16].try_into().unwrap());
            HashEntry {
                hash_a,
                hash_b,
                locale,
                platform,
                flags,
                block_index,
            }
        })
        .collect()
}

/// Parse the block table from raw decrypted bytes.
pub fn parse_block_table(data: &[u8]) -> Vec<BlockEntry> {
    data.chunks_exact(16)
        .map(|chunk| {
            let offset = u32::from_le_bytes(chunk[0..4].try_into().unwrap());
            let compressed_size = u32::from_le_bytes(chunk[4..8].try_into().unwrap());
            let file_size = u32::from_le_bytes(chunk[8..12].try_into().unwrap());
            let flags_raw = u32::from_le_bytes(chunk[12..16].try_into().unwrap());
            BlockEntry {
                offset,
                compressed_size,
                file_size,
                flags: FileFlags::from_bits_retain(flags_raw),
            }
        })
        .collect()
}

/// Parse the hi-block table (array of u16 high offset bits).
pub fn parse_hi_block_table(data: &[u8]) -> Vec<u16> {
    data.chunks_exact(2)
        .map(|chunk| u16::from_le_bytes(chunk[0..2].try_into().unwrap()))
        .collect()
}

/// Load and decrypt the hash table from a reader.
pub fn load_hash_table<R: std::io::Read + std::io::Seek>(
    reader: &mut R,
    file_offset: u64,
    count: u32,
) -> Result<Vec<HashEntry>> {
    let size = count as usize * 16;
    let mut data = vec![0u8; size];
    reader.seek(std::io::SeekFrom::Start(file_offset))?;
    reader.read_exact(&mut data)?;
    crypto::decrypt_block(&mut data, KEY_HASH_TABLE);
    Ok(parse_hash_table(&data))
}

/// Load and decrypt the block table from a reader.
pub fn load_block_table<R: std::io::Read + std::io::Seek>(
    reader: &mut R,
    file_offset: u64,
    count: u32,
) -> Result<Vec<BlockEntry>> {
    let size = count as usize * 16;
    let mut data = vec![0u8; size];
    reader.seek(std::io::SeekFrom::Start(file_offset))?;
    reader.read_exact(&mut data)?;
    crypto::decrypt_block(&mut data, KEY_BLOCK_TABLE);
    Ok(parse_block_table(&data))
}

/// Load the hi-block table from a reader (not encrypted).
pub fn load_hi_block_table<R: std::io::Read + std::io::Seek>(
    reader: &mut R,
    file_offset: u64,
    count: u32,
) -> Result<Vec<u16>> {
    let size = count as usize * 2;
    let mut data = vec![0u8; size];
    reader.seek(std::io::SeekFrom::Start(file_offset))?;
    reader.read_exact(&mut data)?;
    Ok(parse_hi_block_table(&data))
}

/// Look up a file name in the hash table. Returns the hash entry index.
pub fn hash_table_lookup(hash_table: &[HashEntry], name: &str, locale: u16) -> Option<usize> {
    if hash_table.is_empty() {
        return None;
    }

    let mask = hash_table.len() - 1; // Hash table size is always power of 2
    let start = crypto::hash_string(name, HASH_TABLE_INDEX) as usize & mask;
    let hash_a = crypto::hash_string(name, HASH_NAME_A);
    let hash_b = crypto::hash_string(name, HASH_NAME_B);

    let mut index = start;
    loop {
        let entry = &hash_table[index];

        if entry.is_free() {
            return None;
        }

        if entry.hash_a == hash_a
            && entry.hash_b == hash_b
            && (entry.locale == locale || entry.locale == 0 || locale == 0xFFFF)
            && entry.is_occupied()
        {
            return Some(index);
        }

        index = (index + 1) & mask;
        if index == start {
            return None;
        }
    }
}

/// Look up by name, trying locale 0 (neutral).
pub fn find_file(hash_table: &[HashEntry], name: &str) -> Option<usize> {
    hash_table_lookup(hash_table, name, 0)
}

/// Serialize and encrypt a hash table for writing.
pub fn serialize_hash_table(entries: &[HashEntry]) -> Vec<u8> {
    let mut data: Vec<u8> = Vec::with_capacity(entries.len() * 16);
    for entry in entries {
        data.extend_from_slice(&entry.to_bytes());
    }
    crypto::encrypt_block(&mut data, KEY_HASH_TABLE);
    data
}

/// Serialize and encrypt a block table for writing.
pub fn serialize_block_table(entries: &[BlockEntry]) -> Vec<u8> {
    let mut data: Vec<u8> = Vec::with_capacity(entries.len() * 16);
    for entry in entries {
        data.extend_from_slice(&entry.to_bytes());
    }
    crypto::encrypt_block(&mut data, KEY_BLOCK_TABLE);
    data
}

/// Compute hash table size: next power of 2 >= n * 4 / 3 (targeting ~75% load).
pub fn hash_table_size_for(n: usize) -> u32 {
    let min_size = (n * 4 / 3).max(4);
    min_size.next_power_of_two() as u32
}

/// Build a hash table from file names and their block indices.
///
/// Uses the same probing logic as `hash_table_lookup()` to ensure
/// files can be found by the reader.
pub fn build_hash_table(
    names: &[&str],
    block_indices: &[u32],
    table_size: u32,
) -> std::result::Result<Vec<HashEntry>, crate::error::Error> {
    let size = table_size as usize;
    let mut table = vec![HashEntry::free(); size];
    let mask = size - 1;

    for (i, name) in names.iter().enumerate() {
        let start = crypto::hash_string(name, HASH_TABLE_INDEX) as usize & mask;
        let hash_a = crypto::hash_string(name, HASH_NAME_A);
        let hash_b = crypto::hash_string(name, HASH_NAME_B);

        let mut index = start;
        let mut inserted = false;
        loop {
            if table[index].is_free() {
                table[index] = HashEntry {
                    hash_a,
                    hash_b,
                    locale: 0,
                    platform: 0,
                    flags: 0,
                    block_index: block_indices[i],
                };
                inserted = true;
                break;
            }
            index = (index + 1) & mask;
            if index == start {
                break;
            }
        }
        if !inserted {
            return Err(crate::error::Error::HashTableFull(name.to_string()));
        }
    }

    Ok(table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_roundtrip() {
        // Create a raw hash entry
        let mut raw = [0u8; 16];
        raw[0..4].copy_from_slice(&0xAABBCCDDu32.to_le_bytes());
        raw[4..8].copy_from_slice(&0x11223344u32.to_le_bytes());
        raw[8..10].copy_from_slice(&0u16.to_le_bytes());
        raw[10] = 0;
        raw[11] = 0;
        raw[12..16].copy_from_slice(&5u32.to_le_bytes());

        let entries = parse_hash_table(&raw);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].hash_a, 0xAABBCCDD);
        assert_eq!(entries[0].hash_b, 0x11223344);
        assert_eq!(entries[0].masked_block_index(), 5);
        assert!(entries[0].is_occupied());
    }

    #[test]
    fn free_and_deleted() {
        let e_free = HashEntry {
            hash_a: 0,
            hash_b: 0,
            locale: 0,
            platform: 0,
            flags: 0,
            block_index: HASH_ENTRY_FREE,
        };
        assert!(e_free.is_free());
        assert!(!e_free.is_deleted());
        assert!(!e_free.is_occupied());

        let e_del = HashEntry {
            hash_a: 0,
            hash_b: 0,
            locale: 0,
            platform: 0,
            flags: 0,
            block_index: HASH_ENTRY_DELETED,
        };
        assert!(!e_del.is_free());
        assert!(e_del.is_deleted());
        assert!(!e_del.is_occupied());
    }

    #[test]
    fn block_entry_parse() {
        let mut raw = [0u8; 16];
        raw[0..4].copy_from_slice(&0x1000u32.to_le_bytes());
        raw[4..8].copy_from_slice(&500u32.to_le_bytes());
        raw[8..12].copy_from_slice(&1000u32.to_le_bytes());
        let flags = FileFlags::EXISTS | FileFlags::COMPRESS;
        raw[12..16].copy_from_slice(&flags.bits().to_le_bytes());

        let entries = parse_block_table(&raw);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].offset, 0x1000);
        assert_eq!(entries[0].compressed_size, 500);
        assert_eq!(entries[0].file_size, 1000);
        assert!(entries[0].exists());
        assert!(entries[0].flags.contains(FileFlags::COMPRESS));
    }

    #[test]
    fn hash_entry_roundtrip() {
        let entry = HashEntry {
            hash_a: 0xAABBCCDD,
            hash_b: 0x11223344,
            locale: 0,
            platform: 0,
            flags: 0,
            block_index: 5,
        };
        let bytes = entry.to_bytes();
        let parsed = parse_hash_table(&bytes);
        assert_eq!(parsed[0].hash_a, entry.hash_a);
        assert_eq!(parsed[0].hash_b, entry.hash_b);
        assert_eq!(parsed[0].block_index, entry.block_index);
    }

    #[test]
    fn block_entry_roundtrip() {
        let entry = BlockEntry {
            offset: 0x1000,
            compressed_size: 500,
            file_size: 1000,
            flags: FileFlags::EXISTS | FileFlags::COMPRESS,
        };
        let bytes = entry.to_bytes();
        let parsed = parse_block_table(&bytes);
        assert_eq!(parsed[0].offset, entry.offset);
        assert_eq!(parsed[0].compressed_size, entry.compressed_size);
        assert_eq!(parsed[0].file_size, entry.file_size);
        assert_eq!(parsed[0].flags, entry.flags);
    }

    #[test]
    fn serialize_encrypt_decrypt_hash_table() {
        let entries = vec![
            HashEntry {
                hash_a: 0xAABBCCDD,
                hash_b: 0x11223344,
                locale: 0,
                platform: 0,
                flags: 0,
                block_index: 0,
            },
            HashEntry::free(),
        ];
        let encrypted = serialize_hash_table(&entries);
        let mut decrypted = encrypted.clone();
        crypto::decrypt_block(&mut decrypted, KEY_HASH_TABLE);
        let parsed = parse_hash_table(&decrypted);
        assert_eq!(parsed[0].hash_a, 0xAABBCCDD);
        assert_eq!(parsed[1].is_free(), true);
    }

    #[test]
    fn serialize_encrypt_decrypt_block_table() {
        let entries = vec![BlockEntry {
            offset: 0x1000,
            compressed_size: 500,
            file_size: 1000,
            flags: FileFlags::EXISTS | FileFlags::COMPRESS,
        }];
        let encrypted = serialize_block_table(&entries);
        let mut decrypted = encrypted.clone();
        crypto::decrypt_block(&mut decrypted, KEY_BLOCK_TABLE);
        let parsed = parse_block_table(&decrypted);
        assert_eq!(parsed[0].offset, 0x1000);
        assert_eq!(parsed[0].file_size, 1000);
    }

    #[test]
    fn hash_table_size_power_of_two() {
        assert_eq!(hash_table_size_for(1), 4);
        assert_eq!(hash_table_size_for(3), 4);
        assert_eq!(hash_table_size_for(4), 8);
        assert_eq!(hash_table_size_for(10), 16);
        assert!(hash_table_size_for(100).is_power_of_two());
    }

    #[test]
    fn build_and_find() {
        let names = &["file1.txt", "dir\\file2.txt", "(listfile)"];
        let indices: Vec<u32> = (0..3).collect();
        let size = hash_table_size_for(names.len());
        let table = build_hash_table(names, &indices, size).unwrap();

        for (i, name) in names.iter().enumerate() {
            let idx = find_file(&table, name).expect(&format!("should find {}", name));
            assert_eq!(table[idx].masked_block_index(), i as u32);
        }
    }
}
