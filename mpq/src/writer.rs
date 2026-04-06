use crate::attributes;
use crate::compression;
use crate::error::{Error, Result};
use crate::header::MpqHeader;
use crate::listfile;
use crate::tables::{self, BlockEntry};
use crate::types::*;
use std::collections::HashSet;
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

/// Options for creating an MPQ archive.
pub struct CreateOptions {
    /// Sector size shift (actual sector size = 512 << shift). Default: 3 (4096 bytes).
    pub sector_size_shift: u16,
    /// Compression level for zlib. Default: level 6.
    pub compression: flate2::Compression,
    /// Whether to include `(attributes)` with CRC32 and MD5. Default: true.
    pub write_attributes: bool,
}

impl Default for CreateOptions {
    fn default() -> Self {
        CreateOptions {
            sector_size_shift: 3,
            compression: flate2::Compression::default(),
            write_attributes: true,
        }
    }
}

struct PendingFile {
    name: String,
    data: Vec<u8>,
}

/// Builder for creating new MPQ archives.
pub struct ArchiveWriter {
    options: CreateOptions,
    files: Vec<PendingFile>,
}

impl Default for ArchiveWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl ArchiveWriter {
    pub fn new() -> Self {
        Self::with_options(CreateOptions::default())
    }

    pub fn with_options(options: CreateOptions) -> Self {
        ArchiveWriter {
            options,
            files: Vec::new(),
        }
    }

    /// Add a file to the archive.
    pub fn add_file(&mut self, name: impl Into<String>, data: Vec<u8>) -> &mut Self {
        self.files.push(PendingFile {
            name: name.into(),
            data,
        });
        self
    }

    /// Write the archive to a file path.
    pub fn write_to_path(&self, path: impl AsRef<Path>) -> Result<()> {
        let file = std::fs::File::create(path)?;
        let writer = std::io::BufWriter::new(file);
        self.write(writer)
    }

    /// Write the archive to any seekable writer.
    pub fn write<W: Write + Seek>(&self, mut writer: W) -> Result<()> {
        self.check_duplicates()?;

        let sector_size = 512u32 << self.options.sector_size_shift;

        // Placeholder header — overwritten at the end
        writer.write_all(&[0u8; HEADER_SIZE_V1 as usize])?;

        let mut block_entries: Vec<BlockEntry> = Vec::new();
        let mut all_names: Vec<&str> = Vec::new();
        let mut all_file_data: Vec<&[u8]> = Vec::new();

        // Write each user file
        for pending in &self.files {
            let offset = writer.stream_position()? as u32;
            let (compressed_size, flags) =
                self.write_file_data(&mut writer, &pending.data, sector_size)?;

            block_entries.push(BlockEntry {
                offset,
                compressed_size,
                file_size: pending.data.len() as u32,
                flags,
            });
            all_names.push(&pending.name);
            all_file_data.push(&pending.data);
        }

        // Write (listfile)
        let listfile_data = listfile::build_listfile(&all_names);
        let listfile_offset = writer.stream_position()? as u32;
        let (listfile_csize, listfile_flags) =
            self.write_file_data(&mut writer, &listfile_data, sector_size)?;
        block_entries.push(BlockEntry {
            offset: listfile_offset,
            compressed_size: listfile_csize,
            file_size: listfile_data.len() as u32,
            flags: listfile_flags,
        });
        all_names.push(LISTFILE_NAME);
        all_file_data.push(&listfile_data);

        // Write (attributes) if enabled
        if self.options.write_attributes {
            let attrs_block_index = block_entries.len();
            let attr_flags = AttributeFlags::CRC32 | AttributeFlags::MD5;

            // Placeholder for attributes' own slot — self_index zeroes its hashes
            all_file_data.push(&[]);
            let attrs_data =
                attributes::build_attributes(&all_file_data, attrs_block_index, attr_flags);

            let attrs_offset = writer.stream_position()? as u32;
            let (attrs_csize, attrs_fflags) =
                self.write_file_data(&mut writer, &attrs_data, sector_size)?;
            block_entries.push(BlockEntry {
                offset: attrs_offset,
                compressed_size: attrs_csize,
                file_size: attrs_data.len() as u32,
                flags: attrs_fflags,
            });
            all_names.push(ATTRIBUTES_NAME);
        }

        // Write hash table
        let hash_table_offset = writer.stream_position()? as u32;
        let hash_table_size = tables::hash_table_size_for(all_names.len());
        let block_indices: Vec<u32> = (0..all_names.len() as u32).collect();
        let hash_entries = tables::build_hash_table(&all_names, &block_indices, hash_table_size)?;
        writer.write_all(&tables::serialize_hash_table(&hash_entries))?;

        // Write block table
        let block_table_offset = writer.stream_position()? as u32;
        writer.write_all(&tables::serialize_block_table(&block_entries))?;

        let archive_size = writer.stream_position()?;
        if archive_size > u32::MAX as u64 {
            return Err(Error::ArchiveTooLarge);
        }

        // Write final header
        let header = MpqHeader {
            archive_offset: 0,
            header_size: HEADER_SIZE_V1,
            archive_size: archive_size as u32,
            format_version: FORMAT_VERSION_1,
            sector_size_shift: self.options.sector_size_shift,
            hash_table_offset,
            block_table_offset,
            hash_table_size,
            block_table_size: block_entries.len() as u32,
            hi_block_table_offset: 0,
            hash_table_offset_hi: 0,
            block_table_offset_hi: 0,
        };

        writer.seek(SeekFrom::Start(0))?;
        writer.write_all(&header.to_v1_bytes())?;
        writer.flush()?;

        Ok(())
    }

    fn check_duplicates(&self) -> Result<()> {
        let mut seen = HashSet::new();
        for f in &self.files {
            let lower = f.name.to_ascii_lowercase();
            if !seen.insert(lower) {
                return Err(Error::DuplicateFile(f.name.clone()));
            }
        }
        Ok(())
    }

    /// Write a single file's data to the output.
    ///
    /// Returns `(compressed_size, flags)`.
    fn write_file_data<W: Write + Seek>(
        &self,
        writer: &mut W,
        data: &[u8],
        sector_size: u32,
    ) -> Result<(u32, FileFlags)> {
        if data.is_empty() {
            return Ok((0, FileFlags::EXISTS));
        }

        let sector_size = sector_size as usize;

        if data.len() <= sector_size {
            return self.write_single_unit(writer, data);
        }

        self.write_sectored(writer, data, sector_size)
    }

    fn write_single_unit<W: Write + Seek>(
        &self,
        writer: &mut W,
        data: &[u8],
    ) -> Result<(u32, FileFlags)> {
        let mut flags = FileFlags::EXISTS | FileFlags::SINGLE_UNIT;

        if let Some(compressed) = compression::compress_sector(data, self.options.compression) {
            flags |= FileFlags::COMPRESS;
            let size = compressed.len() as u32;
            writer.write_all(&compressed)?;
            Ok((size, flags))
        } else {
            let size = data.len() as u32;
            writer.write_all(data)?;
            Ok((size, flags))
        }
    }

    fn write_sectored<W: Write + Seek>(
        &self,
        writer: &mut W,
        data: &[u8],
        sector_size: usize,
    ) -> Result<(u32, FileFlags)> {
        let sector_count = data.len().div_ceil(sector_size);

        let mut compressed_sectors: Vec<Option<Vec<u8>>> = Vec::with_capacity(sector_count);
        let mut any_compressed = false;

        for i in 0..sector_count {
            let start = i * sector_size;
            let end = (start + sector_size).min(data.len());

            let compressed =
                compression::compress_sector(&data[start..end], self.options.compression);
            if compressed.is_some() {
                any_compressed = true;
            }
            compressed_sectors.push(compressed);
        }

        let mut flags = FileFlags::EXISTS;

        if any_compressed {
            flags |= FileFlags::COMPRESS;

            // Sector offset table: (sector_count + 1) entries of 4 bytes each.
            // offsets[0] = byte size of the table itself.
            let table_entries = sector_count + 1;
            let table_byte_size = table_entries * 4;

            let mut offsets: Vec<u32> = Vec::with_capacity(table_entries);
            offsets.push(table_byte_size as u32);

            let mut current_offset = table_byte_size;
            for (i, compressed) in compressed_sectors.iter().enumerate() {
                let raw_len = raw_sector_len(data, i, sector_size);
                let this_size = match compressed {
                    Some(c) => c.len(),
                    None => raw_len,
                };
                current_offset += this_size;
                offsets.push(current_offset as u32);
            }

            let start_pos = writer.stream_position()?;

            for offset in &offsets {
                writer.write_all(&offset.to_le_bytes())?;
            }

            for (i, compressed) in compressed_sectors.iter().enumerate() {
                let start = i * sector_size;
                let end = (start + sector_size).min(data.len());
                match compressed {
                    Some(c) => writer.write_all(c)?,
                    None => writer.write_all(&data[start..end])?,
                }
            }

            let compressed_size = (writer.stream_position()? - start_pos) as u32;
            Ok((compressed_size, flags))
        } else {
            // No sector compressed — store raw without offset table
            let start_pos = writer.stream_position()?;
            writer.write_all(data)?;
            let compressed_size = (writer.stream_position()? - start_pos) as u32;
            Ok((compressed_size, flags))
        }
    }
}

fn raw_sector_len(data: &[u8], sector_index: usize, sector_size: usize) -> usize {
    let start = sector_index * sector_size;
    let end = (start + sector_size).min(data.len());
    end - start
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::Archive;
    use std::io::Cursor;

    #[test]
    fn roundtrip_single_file() {
        let mut w = ArchiveWriter::new();
        w.add_file("hello.txt", b"Hello, world!".to_vec());

        let mut buf = Vec::new();
        w.write(Cursor::new(&mut buf)).unwrap();

        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), &buf).unwrap();

        let mut archive = Archive::open(tmp.path()).unwrap();
        let data = archive.read_file("hello.txt").unwrap();
        assert_eq!(data, b"Hello, world!");
    }

    #[test]
    fn roundtrip_multiple_files() {
        let mut w = ArchiveWriter::new();
        w.add_file("a.txt", b"alpha".to_vec());
        w.add_file("b.txt", b"bravo".to_vec());
        w.add_file("c.txt", b"charlie".to_vec());

        let mut buf = Vec::new();
        w.write(Cursor::new(&mut buf)).unwrap();

        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), &buf).unwrap();

        let mut archive = Archive::open(tmp.path()).unwrap();
        assert_eq!(archive.read_file("a.txt").unwrap(), b"alpha");
        assert_eq!(archive.read_file("b.txt").unwrap(), b"bravo");
        assert_eq!(archive.read_file("c.txt").unwrap(), b"charlie");
    }

    #[test]
    fn roundtrip_empty_file() {
        let mut w = ArchiveWriter::new();
        w.add_file("empty.bin", Vec::new());

        let mut buf = Vec::new();
        w.write(Cursor::new(&mut buf)).unwrap();

        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), &buf).unwrap();

        let mut archive = Archive::open(tmp.path()).unwrap();
        let data = archive.read_file("empty.bin").unwrap();
        assert!(data.is_empty());
    }

    #[test]
    fn roundtrip_large_file_multi_sector() {
        // 10 KiB of patterned data — exceeds 4096-byte sector size
        let data: Vec<u8> = (0..10240).map(|i| (i % 251) as u8).collect();

        let mut w = ArchiveWriter::new();
        w.add_file("big.bin", data.clone());

        let mut buf = Vec::new();
        w.write(Cursor::new(&mut buf)).unwrap();

        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), &buf).unwrap();

        let mut archive = Archive::open(tmp.path()).unwrap();
        let read_back = archive.read_file("big.bin").unwrap();
        assert_eq!(read_back, data);
    }

    #[test]
    fn duplicate_file_rejected() {
        let mut w = ArchiveWriter::new();
        w.add_file("File.txt", b"one".to_vec());
        w.add_file("file.txt", b"two".to_vec());

        let mut buf = Vec::new();
        let err = w.write(Cursor::new(&mut buf)).unwrap_err();
        assert!(matches!(err, Error::DuplicateFile(_)));
    }

    #[test]
    fn listfile_present() {
        let mut w = ArchiveWriter::new();
        w.add_file("test.txt", b"data".to_vec());

        let mut buf = Vec::new();
        w.write(Cursor::new(&mut buf)).unwrap();

        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), &buf).unwrap();

        let archive = Archive::open(tmp.path()).unwrap();
        assert!(archive.file_names().contains(&"test.txt".to_string()));
    }

    #[test]
    fn attributes_crc_verification() {
        let content = b"verify me";
        let mut w = ArchiveWriter::new();
        w.add_file("check.bin", content.to_vec());

        let mut buf = Vec::new();
        w.write(Cursor::new(&mut buf)).unwrap();

        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), &buf).unwrap();

        let mut archive = Archive::open(tmp.path()).unwrap();
        assert!(archive.verify_file_crc("check.bin").unwrap());
        assert!(archive.verify_file_md5("check.bin").unwrap());
    }

    #[test]
    fn write_to_path() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let mut w = ArchiveWriter::new();
        w.add_file("path_test.txt", b"via path".to_vec());
        w.write_to_path(tmp.path()).unwrap();

        let mut archive = Archive::open(tmp.path()).unwrap();
        assert_eq!(archive.read_file("path_test.txt").unwrap(), b"via path");
    }

    #[test]
    fn incompressible_data_roundtrips() {
        // Random-ish data that won't compress well
        let data: Vec<u8> = (0u64..8192)
            .map(|i| ((i.wrapping_mul(2654435761)) >> 16) as u8)
            .collect();

        let mut w = ArchiveWriter::new();
        w.add_file("random.bin", data.clone());

        let mut buf = Vec::new();
        w.write(Cursor::new(&mut buf)).unwrap();

        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), &buf).unwrap();

        let mut archive = Archive::open(tmp.path()).unwrap();
        assert_eq!(archive.read_file("random.bin").unwrap(), data);
    }
}
