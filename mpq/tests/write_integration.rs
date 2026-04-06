use mpq::writer::{ArchiveWriter, CreateOptions};
use mpq::Archive;

fn asset_path(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("test-assets")
        .join(name)
}

/// Write archive to a temp file and reopen it for reading.
fn write_and_open(writer: &ArchiveWriter) -> (tempfile::NamedTempFile, Archive) {
    let tmp = tempfile::NamedTempFile::new().unwrap();
    writer.write_to_path(tmp.path()).unwrap();
    let archive = Archive::open(tmp.path()).unwrap();
    (tmp, archive)
}

#[test]
fn basic_roundtrip() {
    let mut w = ArchiveWriter::new();
    w.add_file("test.txt", b"Hello MPQ!".to_vec());
    let (_tmp, mut archive) = write_and_open(&w);
    assert_eq!(archive.read_file("test.txt").unwrap(), b"Hello MPQ!");
}

#[test]
fn listfile_roundtrip() {
    let mut w = ArchiveWriter::new();
    w.add_file("alpha.txt", b"aaa".to_vec());
    w.add_file("bravo.bin", b"bbb".to_vec());
    w.add_file("charlie.dat", b"ccc".to_vec());

    let (_tmp, archive) = write_and_open(&w);
    let names = archive.file_names();
    for expected in ["alpha.txt", "bravo.bin", "charlie.dat"] {
        assert!(
            names.iter().any(|n| n == expected),
            "missing {expected} in file_names: {names:?}"
        );
    }
}

#[test]
fn attributes_roundtrip() {
    let files: Vec<(&str, Vec<u8>)> = vec![
        ("one.txt", b"first file".to_vec()),
        ("two.bin", vec![0xDE, 0xAD, 0xBE, 0xEF]),
        ("three.dat", (0..1024).map(|i| (i % 256) as u8).collect()),
    ];

    let mut w = ArchiveWriter::new();
    for (name, data) in &files {
        w.add_file(*name, data.clone());
    }

    let (_tmp, mut archive) = write_and_open(&w);

    assert!(
        archive.attributes().is_some(),
        "attributes should be present"
    );

    for (name, _) in &files {
        assert!(
            archive.verify_file_crc(name).unwrap(),
            "CRC32 verification failed for {name}"
        );
        assert!(
            archive.verify_file_md5(name).unwrap(),
            "MD5 verification failed for {name}"
        );
    }
}

#[test]
fn multi_sector_file() {
    // 10 KiB — exceeds the default 4096-byte sector size, forcing multi-sector layout.
    let data: Vec<u8> = (0..10240).map(|i| (i % 251) as u8).collect();

    let mut w = ArchiveWriter::new();
    w.add_file("big.bin", data.clone());

    let (_tmp, mut archive) = write_and_open(&w);
    assert_eq!(archive.read_file("big.bin").unwrap(), data);
}

#[test]
fn incompressible_data() {
    // Pseudo-random via Knuth multiplicative hash — defeats zlib.
    let data: Vec<u8> = (0u64..8192)
        .map(|i| (i.wrapping_mul(2654435761) >> 16) as u8)
        .collect();

    let mut w = ArchiveWriter::new();
    w.add_file("random.bin", data.clone());

    let (_tmp, mut archive) = write_and_open(&w);
    assert_eq!(archive.read_file("random.bin").unwrap(), data);
}

#[test]
fn empty_file() {
    let mut w = ArchiveWriter::new();
    w.add_file("empty.bin", Vec::new());

    let (_tmp, mut archive) = write_and_open(&w);
    let data = archive.read_file("empty.bin").unwrap();
    assert!(data.is_empty());
}

#[test]
fn many_files_hash_collisions() {
    let mut w = ArchiveWriter::new();
    let count = 64;

    let files: Vec<(String, Vec<u8>)> = (0..count)
        .map(|i| {
            let name = format!("file_{i:04}.dat");
            let data = format!("content of file {i}").into_bytes();
            (name, data)
        })
        .collect();

    for (name, data) in &files {
        w.add_file(name.clone(), data.clone());
    }

    let (_tmp, mut archive) = write_and_open(&w);

    for (name, data) in &files {
        let read_back = archive.read_file(name).unwrap();
        assert_eq!(&read_back, data, "mismatch for {name}");
    }
}

#[test]
fn repack_test() {
    let mut original = Archive::open(asset_path("test_02.mpq")).unwrap();
    let names: Vec<String> = original
        .file_names()
        .iter()
        .filter(|n| !n.starts_with('('))
        .cloned()
        .collect();
    assert!(!names.is_empty(), "test_02.mpq has no user files to repack");

    // Extract all user files from the original.
    let extracted: Vec<(String, Vec<u8>)> = names
        .iter()
        .map(|name| {
            let data = original.read_file(name).unwrap();
            (name.clone(), data)
        })
        .collect();

    // Build a new archive from extracted data.
    let mut w = ArchiveWriter::new();
    for (name, data) in &extracted {
        w.add_file(name.clone(), data.clone());
    }

    let (_tmp, mut repacked) = write_and_open(&w);

    // Verify byte-identical content after roundtrip.
    for (name, original_data) in &extracted {
        let repacked_data = repacked.read_file(name).unwrap();
        assert_eq!(
            &repacked_data, original_data,
            "repacked content differs for {name}"
        );
    }
}

#[test]
fn no_attributes() {
    let opts = CreateOptions {
        write_attributes: false,
        ..CreateOptions::default()
    };

    let mut w = ArchiveWriter::with_options(opts);
    w.add_file("test.txt", b"no attrs".to_vec());

    let (_tmp, mut archive) = write_and_open(&w);

    assert!(
        archive.attributes().is_none(),
        "attributes should be absent when write_attributes=false"
    );
    assert_eq!(archive.read_file("test.txt").unwrap(), b"no attrs");
}

#[test]
fn backslash_paths() {
    let mut w = ArchiveWriter::new();
    w.add_file("Dir\\SubDir\\file.txt", b"nested content".to_vec());
    w.add_file("Root\\readme.md", b"top level".to_vec());

    let (_tmp, mut archive) = write_and_open(&w);

    assert_eq!(
        archive.read_file("Dir\\SubDir\\file.txt").unwrap(),
        b"nested content"
    );
    assert_eq!(archive.read_file("Root\\readme.md").unwrap(), b"top level");

    let names = archive.file_names();
    assert!(
        names.iter().any(|n| n == "Dir\\SubDir\\file.txt"),
        "backslash path missing from file_names: {names:?}"
    );
}

#[test]
fn various_sector_shifts() {
    // 12 KiB data — enough to exercise multi-sector at all shift values.
    let data: Vec<u8> = (0..12288).map(|i| (i % 199) as u8).collect();

    for shift in [1u16, 5u16] {
        let sector_size = 512 << shift;
        let opts = CreateOptions {
            sector_size_shift: shift,
            ..CreateOptions::default()
        };

        let mut w = ArchiveWriter::with_options(opts);
        w.add_file("data.bin", data.clone());

        let (_tmp, mut archive) = write_and_open(&w);

        let header = archive.header();
        assert_eq!(
            header.sector_size(),
            sector_size as u32,
            "header sector_size mismatch for shift={shift}"
        );

        let read_back = archive.read_file("data.bin").unwrap();
        assert_eq!(
            read_back, data,
            "roundtrip failed for sector_size_shift={shift}"
        );
    }
}
