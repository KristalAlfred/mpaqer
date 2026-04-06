use crate::attributes::{self, Attributes};
use crate::error::{Error, Result};
use crate::file;
use crate::header::{self, MpqHeader};
use crate::listfile;
use crate::tables::{self, BlockEntry, HashEntry};
use crate::types::*;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

/// A read-only MPQ archive.
pub struct Archive {
    reader: BufReader<File>,
    header: MpqHeader,
    hash_table: Vec<HashEntry>,
    block_table: Vec<BlockEntry>,
    hi_block_table: Vec<u16>,
    file_names: Vec<String>,
    attributes: Option<Attributes>,
}

impl Archive {
    /// Open an MPQ archive from a file path.
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let file = File::open(path.as_ref())?;
        let mut reader = BufReader::new(file);

        let header = header::find_header(&mut reader)?;

        let hash_table = tables::load_hash_table(
            &mut reader,
            header.hash_table_file_pos(),
            header.hash_table_size,
        )?;

        let block_table = tables::load_block_table(
            &mut reader,
            header.block_table_file_pos(),
            header.block_table_size,
        )?;

        let hi_block_table = if header.hi_block_table_file_pos() != 0 {
            tables::load_hi_block_table(
                &mut reader,
                header.hi_block_table_file_pos(),
                header.block_table_size,
            )?
        } else {
            Vec::new()
        };

        let mut archive = Archive {
            reader,
            header,
            hash_table,
            block_table,
            hi_block_table,
            file_names: Vec::new(),
            attributes: None,
        };

        // Try loading the internal listfile
        archive.file_names = match archive.read_file(LISTFILE_NAME) {
            Ok(data) => listfile::parse_listfile(&data),
            Err(_) => Vec::new(),
        };

        // Try loading the internal attributes
        archive.attributes = match archive.read_file(ATTRIBUTES_NAME) {
            Ok(data) => attributes::parse_attributes(&data, archive.header.block_table_size).ok(),
            Err(_) => None,
        };

        Ok(archive)
    }

    /// Return a reference to the parsed header.
    pub fn header(&self) -> &MpqHeader {
        &self.header
    }

    /// Number of entries in the block table.
    pub fn file_count(&self) -> u32 {
        self.header.block_table_size
    }

    /// Known file names (from the listfile).
    pub fn file_names(&self) -> &[String] {
        &self.file_names
    }

    /// Add external file names (e.g. from an external listfile).
    pub fn add_file_names(&mut self, names: &[String]) {
        for name in names {
            if !self.file_names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                self.file_names.push(name.clone());
            }
        }
    }

    /// Check if a file exists in the archive.
    pub fn contains(&self, name: &str) -> bool {
        self.find_block(name).is_some()
    }

    /// Read a file's contents by name.
    pub fn read_file(&mut self, name: &str) -> Result<Vec<u8>> {
        let (block_index, hash_idx) = self
            .find_block(name)
            .ok_or_else(|| Error::FileNotFound(name.to_string()))?;

        let block = self.block_table[block_index];
        let hi = self.hi_offset(block_index);

        let key = if block.flags.contains(FileFlags::ENCRYPTED) {
            Some(file::compute_file_key(name, &block, hi))
        } else {
            None
        };

        let _ = hash_idx; // used for locale lookup if needed later
        file::read_file(&mut self.reader, &self.header, &block, hi, key)
    }

    /// Extract a file to a writer.
    pub fn extract<W: std::io::Write>(&mut self, name: &str, writer: &mut W) -> Result<u64> {
        let data = self.read_file(name)?;
        writer.write_all(&data)?;
        Ok(data.len() as u64)
    }

    /// Verify a file's CRC32 against the attributes.
    pub fn verify_file_crc(&mut self, name: &str) -> Result<bool> {
        let (block_index, _) = self
            .find_block(name)
            .ok_or_else(|| Error::FileNotFound(name.to_string()))?;

        let expected_crc = self
            .attributes
            .as_ref()
            .and_then(|a| a.crc32s.get(block_index).copied());

        let expected_crc = match expected_crc {
            Some(crc) if crc != 0 => crc,
            _ => return Ok(true), // no CRC to check
        };

        let data = self.read_file(name)?;
        let actual_crc = crc32fast::hash(&data);

        if actual_crc != expected_crc {
            return Err(Error::CrcMismatch {
                expected: expected_crc,
                actual: actual_crc,
            });
        }
        Ok(true)
    }

    /// Verify a file's MD5 against the attributes.
    pub fn verify_file_md5(&mut self, name: &str) -> Result<bool> {
        use md5::{Digest, Md5};

        let (block_index, _) = self
            .find_block(name)
            .ok_or_else(|| Error::FileNotFound(name.to_string()))?;

        let expected_md5 = self
            .attributes
            .as_ref()
            .and_then(|a| a.md5s.get(block_index).copied());

        let expected_md5 = match expected_md5 {
            Some(md5) if md5 != [0u8; 16] => md5,
            _ => return Ok(true), // no MD5 to check
        };

        let data = self.read_file(name)?;
        let mut hasher = Md5::new();
        hasher.update(&data);
        let actual_md5: [u8; 16] = hasher.finalize().into();

        if actual_md5 != expected_md5 {
            return Err(Error::Md5Mismatch);
        }
        Ok(true)
    }

    /// Reference to the attributes, if loaded.
    pub fn attributes(&self) -> Option<&Attributes> {
        self.attributes.as_ref()
    }

    /// Reference to the hash table.
    pub fn hash_table(&self) -> &[HashEntry] {
        &self.hash_table
    }

    /// Reference to the block table.
    pub fn block_table(&self) -> &[BlockEntry] {
        &self.block_table
    }

    // -- private helpers --

    /// Find the block index for a file name.
    /// Returns (block_index, hash_table_index).
    fn find_block(&self, name: &str) -> Option<(usize, usize)> {
        let hash_idx = tables::find_file(&self.hash_table, name)?;
        let block_index = self.hash_table[hash_idx].masked_block_index() as usize;

        if block_index >= self.block_table.len() {
            return None;
        }

        let block = &self.block_table[block_index];
        if !block.exists() {
            return None;
        }

        Some((block_index, hash_idx))
    }

    fn hi_offset(&self, block_index: usize) -> u16 {
        self.hi_block_table.get(block_index).copied().unwrap_or(0)
    }
}
