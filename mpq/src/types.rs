use bitflags::bitflags;

/// MPQ archive header signature: `MPQ\x1A`
pub const MPQ_MAGIC: u32 = 0x1A51504D;
/// MPQ user data header signature: `MPQ\x1B`
pub const MPQ_USERDATA_MAGIC: u32 = 0x1B51504D;

/// Format version 1 (up to The Burning Crusade)
pub const FORMAT_VERSION_1: u16 = 0;
/// Format version 2 (The Burning Crusade and newer)
pub const FORMAT_VERSION_2: u16 = 1;

/// Header sizes per format version
pub const HEADER_SIZE_V1: u32 = 0x20;
pub const HEADER_SIZE_V2: u32 = 0x2C;

// Hash types for `hash_string`
pub const HASH_TABLE_INDEX: u32 = 0x000;
pub const HASH_NAME_A: u32 = 0x100;
pub const HASH_NAME_B: u32 = 0x200;
pub const HASH_FILE_KEY: u32 = 0x300;
pub const HASH_KEY2_MIX: u32 = 0x400;

/// Well-known decryption key for the hash table
pub const KEY_HASH_TABLE: u32 = 0xC3AF3770;
/// Well-known decryption key for the block table
pub const KEY_BLOCK_TABLE: u32 = 0xEC83B3A3;

/// Sentinel: hash table entry has always been empty
pub const HASH_ENTRY_FREE: u32 = 0xFFFF_FFFF;
/// Sentinel: hash table entry was valid but file was deleted
pub const HASH_ENTRY_DELETED: u32 = 0xFFFF_FFFE;

/// Mask for valid block indices (upper 4 bits are ignored)
pub const BLOCK_INDEX_MASK: u32 = 0x0FFF_FFFF;

/// Internal file names
pub const LISTFILE_NAME: &str = "(listfile)";
pub const ATTRIBUTES_NAME: &str = "(attributes)";
pub const SIGNATURE_NAME: &str = "(signature)";

/// Attributes file format version
pub const ATTRIBUTES_VERSION: u32 = 100;

/// Alignment boundary when scanning for MPQ headers
pub const MPQ_HEADER_SEARCH_ALIGNMENT: u64 = 0x200;

bitflags! {
    /// Flags stored in `BlockEntry::flags`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct FileFlags: u32 {
        const IMPLODE        = 0x0000_0100;
        const COMPRESS       = 0x0000_0200;
        const ENCRYPTED      = 0x0001_0000;
        const KEY_V2         = 0x0002_0000;
        const PATCH_FILE     = 0x0010_0000;
        const SINGLE_UNIT    = 0x0100_0000;
        const DELETE_MARKER  = 0x0200_0000;
        const SECTOR_CRC     = 0x0400_0000;
        const SIGNATURE      = 0x1000_0000;
        const EXISTS         = 0x8000_0000;
    }
}

bitflags! {
    /// Compression method mask byte (first byte of compressed sector data).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Compression: u8 {
        const HUFFMAN      = 0x01;
        const ZLIB         = 0x02;
        const PKWARE       = 0x08;
        const BZIP2        = 0x10;
        const ADPCM_MONO   = 0x40;
        const ADPCM_STEREO = 0x80;
    }
}

bitflags! {
    /// Flags in the `(attributes)` file header.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct AttributeFlags: u32 {
        const CRC32     = 0x0000_0001;
        const FILETIME  = 0x0000_0002;
        const MD5       = 0x0000_0004;
        const PATCH_BIT = 0x0000_0008;
    }
}
