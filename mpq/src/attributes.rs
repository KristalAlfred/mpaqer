use crate::error::{Error, Result};
use crate::types::{AttributeFlags, ATTRIBUTES_VERSION};

/// Parsed `(attributes)` file data.
#[derive(Debug, Clone, Default)]
pub struct Attributes {
    pub flags: AttributeFlags,
    pub crc32s: Vec<u32>,
    pub file_times: Vec<u64>,
    pub md5s: Vec<[u8; 16]>,
}

/// Build the `(attributes)` file content.
///
/// `file_data` contains the uncompressed data for each block table entry, in order.
/// The entry at `self_index` (the attributes file's own block) gets zeroed hashes.
pub fn build_attributes(file_data: &[&[u8]], self_index: usize, flags: AttributeFlags) -> Vec<u8> {
    use crc32fast::Hasher as CrcHasher;
    use md5::{Digest, Md5};

    let mut result = Vec::new();

    result.extend_from_slice(&ATTRIBUTES_VERSION.to_le_bytes());
    result.extend_from_slice(&flags.bits().to_le_bytes());

    if flags.contains(AttributeFlags::CRC32) {
        for (i, data) in file_data.iter().enumerate() {
            if i == self_index {
                result.extend_from_slice(&0u32.to_le_bytes());
            } else {
                let mut hasher = CrcHasher::new();
                hasher.update(data);
                result.extend_from_slice(&hasher.finalize().to_le_bytes());
            }
        }
    }

    if flags.contains(AttributeFlags::MD5) {
        for (i, data) in file_data.iter().enumerate() {
            if i == self_index {
                result.extend_from_slice(&[0u8; 16]);
            } else {
                let mut hasher = Md5::new();
                hasher.update(data);
                let digest: [u8; 16] = hasher.finalize().into();
                result.extend_from_slice(&digest);
            }
        }
    }

    result
}

/// Parse the `(attributes)` file content.
///
/// Format: 4-byte version (must be 100), 4-byte flags,
/// then arrays of CRC32/filetime/MD5 depending on flags.
pub fn parse_attributes(data: &[u8], block_table_size: u32) -> Result<Attributes> {
    if data.len() < 8 {
        return Err(Error::Corrupt("attributes too short".into()));
    }

    let version = u32::from_le_bytes(data[0..4].try_into().unwrap());
    if version != ATTRIBUTES_VERSION {
        return Err(Error::Corrupt(format!(
            "attributes version {version}, expected {ATTRIBUTES_VERSION}"
        )));
    }

    let flags_raw = u32::from_le_bytes(data[4..8].try_into().unwrap());
    let flags = AttributeFlags::from_bits_retain(flags_raw);
    let count = block_table_size as usize;

    let mut pos = 8;
    let mut attrs = Attributes {
        flags,
        ..Default::default()
    };

    if flags.contains(AttributeFlags::CRC32) {
        let needed = count * 4;
        if pos + needed > data.len() {
            return Err(Error::Corrupt("attributes CRC32 array truncated".into()));
        }
        attrs.crc32s = data[pos..pos + needed]
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
            .collect();
        pos += needed;
    }

    if flags.contains(AttributeFlags::FILETIME) {
        let needed = count * 8;
        if pos + needed > data.len() {
            return Err(Error::Corrupt("attributes filetime array truncated".into()));
        }
        attrs.file_times = data[pos..pos + needed]
            .chunks_exact(8)
            .map(|c| u64::from_le_bytes(c.try_into().unwrap()))
            .collect();
        pos += needed;
    }

    if flags.contains(AttributeFlags::MD5) {
        let needed = count * 16;
        if pos + needed > data.len() {
            return Err(Error::Corrupt("attributes MD5 array truncated".into()));
        }
        attrs.md5s = data[pos..pos + needed]
            .chunks_exact(16)
            .map(|c| {
                let mut arr = [0u8; 16];
                arr.copy_from_slice(c);
                arr
            })
            .collect();
    }

    Ok(attrs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_crc_only() {
        let mut data = Vec::new();
        data.extend_from_slice(&100u32.to_le_bytes()); // version
        data.extend_from_slice(&1u32.to_le_bytes()); // flags = CRC32 only
        data.extend_from_slice(&0xDEADBEEFu32.to_le_bytes());
        data.extend_from_slice(&0xCAFEBABEu32.to_le_bytes());

        let attrs = parse_attributes(&data, 2).unwrap();
        assert!(attrs.flags.contains(AttributeFlags::CRC32));
        assert_eq!(attrs.crc32s, vec![0xDEADBEEF, 0xCAFEBABE]);
        assert!(attrs.file_times.is_empty());
        assert!(attrs.md5s.is_empty());
    }

    #[test]
    fn build_and_parse_roundtrip() {
        let file1 = b"hello world";
        let file2 = b"goodbye";
        let attrs_placeholder: &[u8] = b"";
        let file_data: Vec<&[u8]> = vec![file1, file2, attrs_placeholder];

        let flags = AttributeFlags::CRC32 | AttributeFlags::MD5;
        let data = build_attributes(&file_data, 2, flags);
        let parsed = parse_attributes(&data, 3).unwrap();

        assert!(parsed.flags.contains(AttributeFlags::CRC32));
        assert!(parsed.flags.contains(AttributeFlags::MD5));
        assert_eq!(parsed.crc32s.len(), 3);
        assert_eq!(parsed.md5s.len(), 3);

        // Self-referential entry should be zeroed
        assert_eq!(parsed.crc32s[2], 0);
        assert_eq!(parsed.md5s[2], [0u8; 16]);

        // Real entries should have non-zero hashes
        assert_ne!(parsed.crc32s[0], 0);
        assert_ne!(parsed.crc32s[1], 0);
        assert_ne!(parsed.md5s[0], [0u8; 16]);
        assert_ne!(parsed.md5s[1], [0u8; 16]);

        // Verify CRC32 values match direct computation
        assert_eq!(parsed.crc32s[0], crc32fast::hash(file1));
        assert_eq!(parsed.crc32s[1], crc32fast::hash(file2));
    }
}
