use anyhow::Result;
use clap::Args;
use mpq::Archive;
use std::path::PathBuf;

#[derive(Args)]
pub struct VerifyArgs {
    /// Path to the MPQ archive
    archive: PathBuf,

    /// Specific file to verify (verifies all known files if omitted)
    file: Option<String>,
}

pub fn run(args: VerifyArgs) -> Result<()> {
    let mut archive = Archive::open(&args.archive)?;

    let files: Vec<String> = if let Some(ref name) = args.file {
        vec![name.clone()]
    } else {
        archive.file_names().to_vec()
    };

    if files.is_empty() {
        eprintln!("No files to verify (no listfile available).");
        return Ok(());
    }

    let mut ok = 0;
    let mut failed = 0;
    let mut skipped = 0;

    for name in &files {
        // Try CRC verification
        match archive.verify_file_crc(name) {
            Ok(true) => {}
            Ok(false) => {
                println!("FAIL (crc): {name}");
                failed += 1;
                continue;
            }
            Err(mpq::Error::CrcMismatch { expected, actual }) => {
                println!("FAIL (crc): {name} expected=0x{expected:08X} actual=0x{actual:08X}");
                failed += 1;
                continue;
            }
            Err(mpq::Error::FileNotFound(_)) => {
                skipped += 1;
                continue;
            }
            Err(e) => {
                println!("ERROR: {name}: {e}");
                failed += 1;
                continue;
            }
        }

        // Try MD5 verification
        match archive.verify_file_md5(name) {
            Ok(true) => {
                ok += 1;
            }
            Ok(false) => {
                println!("FAIL (md5): {name}");
                failed += 1;
            }
            Err(mpq::Error::Md5Mismatch) => {
                println!("FAIL (md5): {name}");
                failed += 1;
            }
            Err(e) => {
                println!("ERROR: {name}: {e}");
                failed += 1;
            }
        }
    }

    eprintln!("{ok} OK, {failed} failed, {skipped} skipped");
    if failed > 0 {
        std::process::exit(1);
    }
    Ok(())
}
