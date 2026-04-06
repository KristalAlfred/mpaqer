use assert_cmd::Command;
use predicates::prelude::*;
use std::path::PathBuf;

fn asset_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("test-assets")
        .join(name)
}

fn mpq_cmd() -> Command {
    assert_cmd::cargo_bin_cmd!("mpq")
}

#[test]
fn info_shows_header_fields() {
    mpq_cmd()
        .arg("info")
        .arg(asset_path("test_01.mpq"))
        .assert()
        .success()
        .stdout(predicate::str::contains("Format version"))
        .stdout(predicate::str::contains("Sector size"));
}

#[test]
fn list_shows_files() {
    mpq_cmd()
        .arg("list")
        .arg(asset_path("test_01.mpq"))
        .assert()
        .success()
        .stdout(predicate::str::is_empty().not());
}

#[test]
fn list_long_format() {
    mpq_cmd()
        .arg("list")
        .arg("-l")
        .arg(asset_path("test_01.mpq"))
        .assert()
        .success()
        .stdout(predicate::str::contains("Size"))
        .stdout(predicate::str::contains("Compressed"));
}

#[test]
fn extract_creates_files() {
    let dir = tempfile::tempdir().unwrap();

    mpq_cmd()
        .arg("extract")
        .arg(asset_path("test_01.mpq"))
        .arg("-o")
        .arg(dir.path())
        .arg("--overwrite")
        .assert()
        .success();

    let entries: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
    assert!(
        !entries.is_empty(),
        "extract should produce at least one file or directory"
    );
}

#[test]
fn verify_succeeds() {
    mpq_cmd()
        .arg("verify")
        .arg(asset_path("test_01.mpq"))
        .assert()
        .success();
}

#[test]
fn bad_archive_path() {
    mpq_cmd()
        .arg("info")
        .arg("/nonexistent/path.mpq")
        .assert()
        .failure()
        .stderr(predicate::str::is_empty().not());
}

#[test]
fn no_subcommand() {
    mpq_cmd().assert().failure();
}

#[test]
fn create_and_list() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("file1.txt"), "hello").unwrap();
    std::fs::create_dir_all(dir.path().join("subdir")).unwrap();
    std::fs::write(dir.path().join("subdir").join("file2.txt"), "world").unwrap();

    let output = tempfile::NamedTempFile::new().unwrap();

    mpq_cmd()
        .args([
            "create",
            output.path().to_str().unwrap(),
            "--from",
            dir.path().to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Created"));

    mpq_cmd()
        .args(["list", output.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("file1.txt"))
        .stdout(predicate::str::contains("file2.txt"));
}

#[test]
fn create_and_extract() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("data.bin"), "test content").unwrap();

    let archive = tempfile::NamedTempFile::new().unwrap();

    mpq_cmd()
        .args([
            "create",
            archive.path().to_str().unwrap(),
            "--from",
            dir.path().to_str().unwrap(),
        ])
        .assert()
        .success();

    let extract_dir = tempfile::tempdir().unwrap();
    mpq_cmd()
        .args([
            "extract",
            archive.path().to_str().unwrap(),
            "-o",
            extract_dir.path().to_str().unwrap(),
        ])
        .assert()
        .success();

    let extracted = std::fs::read_to_string(extract_dir.path().join("data.bin")).unwrap();
    assert_eq!(extracted, "test content");
}

#[test]
fn create_and_verify() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("test.txt"), "verify this").unwrap();

    let archive = tempfile::NamedTempFile::new().unwrap();

    mpq_cmd()
        .args([
            "create",
            archive.path().to_str().unwrap(),
            "--from",
            dir.path().to_str().unwrap(),
        ])
        .assert()
        .success();

    mpq_cmd()
        .args(["verify", archive.path().to_str().unwrap()])
        .assert()
        .success();
}
