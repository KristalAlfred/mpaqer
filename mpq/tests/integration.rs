use mpq::{Archive, Error};

fn asset_path(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("test-assets")
        .join(name)
}

/// Pick the first user file from the archive, skipping internal files like `(listfile)`.
fn first_user_file(archive: &Archive) -> String {
    archive
        .file_names()
        .iter()
        .find(|n| !n.starts_with('('))
        .expect("archive has no user files")
        .clone()
}

#[test]
fn open_test_01() {
    Archive::open(asset_path("test_01.mpq")).unwrap();
}

#[test]
fn open_test_02() {
    Archive::open(asset_path("test_02.mpq")).unwrap();
}

#[test]
fn header_sanity() {
    for name in ["test_01.mpq", "test_02.mpq"] {
        let archive = Archive::open(asset_path(name)).unwrap();
        let h = archive.header();

        assert!(
            h.format_version <= 1,
            "{name}: unexpected format version {}",
            h.format_version
        );

        let ss = h.sector_size();
        assert!(ss >= 512, "{name}: sector_size too small: {ss}");
        assert!(
            ss.is_power_of_two(),
            "{name}: sector_size not power of 2: {ss}"
        );

        assert!(h.hash_table_size > 0, "{name}: empty hash table");
        assert!(h.block_table_size > 0, "{name}: empty block table");
    }
}

#[test]
fn file_names_non_empty() {
    let archive = Archive::open(asset_path("test_02.mpq")).unwrap();
    assert!(
        !archive.file_names().is_empty(),
        "expected at least one file name"
    );
}

#[test]
fn read_first_file() {
    let mut archive = Archive::open(asset_path("test_02.mpq")).unwrap();
    let name = first_user_file(&archive);
    let data = archive.read_file(&name).unwrap();
    assert!(!data.is_empty(), "file {name} returned empty data");
}

#[test]
fn read_same_file_twice() {
    let mut archive = Archive::open(asset_path("test_02.mpq")).unwrap();
    let name = first_user_file(&archive);
    let a = archive.read_file(&name).unwrap();
    let b = archive.read_file(&name).unwrap();
    assert_eq!(a, b, "consecutive reads of {name} differ");
}

#[test]
fn verify_crc_passes() {
    let mut archive = Archive::open(asset_path("test_02.mpq")).unwrap();
    let name = first_user_file(&archive);
    assert_eq!(archive.verify_file_crc(&name).unwrap(), true);
}

#[test]
fn verify_md5_passes() {
    let mut archive = Archive::open(asset_path("test_02.mpq")).unwrap();
    let name = first_user_file(&archive);
    assert_eq!(archive.verify_file_md5(&name).unwrap(), true);
}

#[test]
fn file_not_found() {
    let mut archive = Archive::open(asset_path("test_01.mpq")).unwrap();
    let err = archive.read_file("nonexistent_file_xyz").unwrap_err();
    assert!(
        matches!(err, Error::FileNotFound(ref s) if s == "nonexistent_file_xyz"),
        "expected FileNotFound, got: {err:?}",
    );
}

#[test]
fn extract_to_writer() {
    let mut archive = Archive::open(asset_path("test_02.mpq")).unwrap();
    let name = first_user_file(&archive);
    let mut buf = Vec::new();
    let count = archive.extract(&name, &mut buf).unwrap();
    assert!(count > 0, "extract wrote zero bytes");
    assert_eq!(count as usize, buf.len(), "returned count != buffer length");
}
