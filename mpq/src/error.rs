use std::io;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("not an MPQ archive (bad magic)")]
    BadMagic,

    #[error("unsupported format version {0}")]
    UnsupportedVersion(u16),

    #[error("header too small ({0} bytes)")]
    HeaderTooSmall(u32),

    #[error("file not found: {0}")]
    FileNotFound(String),

    #[error("file has been deleted")]
    FileDeleted,

    #[error("unknown file key (encrypted file without known name)")]
    UnknownFileKey,

    #[error("decompression failed: {0}")]
    Decompression(String),

    #[error("unsupported compression mask: 0x{0:02X}")]
    UnsupportedCompression(u8),

    #[error("CRC mismatch (expected 0x{expected:08X}, got 0x{actual:08X})")]
    CrcMismatch { expected: u32, actual: u32 },

    #[error("MD5 mismatch")]
    Md5Mismatch,

    #[error("sector CRC mismatch at sector {sector}")]
    SectorCrcMismatch { sector: u32 },

    #[error("corrupt data: {0}")]
    Corrupt(String),

    #[error("hash table full, cannot insert: {0}")]
    HashTableFull(String),

    #[error("archive too large for format v1 (>4GB)")]
    ArchiveTooLarge,

    #[error("duplicate file name: {0}")]
    DuplicateFile(String),

    #[error("compression failed: {0}")]
    Compression(String),
}

pub type Result<T> = std::result::Result<T, Error>;
