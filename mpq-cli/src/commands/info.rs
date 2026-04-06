use anyhow::Result;
use clap::Args;
use mpq::Archive;
use std::path::PathBuf;

#[derive(Args)]
pub struct InfoArgs {
    /// Path to the MPQ archive
    archive: PathBuf,

    /// Show verbose details
    #[arg(short, long)]
    verbose: bool,
}

pub fn run(args: InfoArgs) -> Result<()> {
    let archive = Archive::open(&args.archive)?;
    let h = archive.header();

    println!("Archive: {}", args.archive.display());
    println!("Format version: {}", h.format_version);
    println!("Header size: 0x{:X}", h.header_size);
    println!("Archive offset: 0x{:X}", h.archive_offset);
    println!("Archive size: 0x{:X}", h.archive_size);
    println!(
        "Sector size: {} bytes (shift {})",
        h.sector_size(),
        h.sector_size_shift
    );
    println!(
        "Hash table: {} entries at 0x{:X}",
        h.hash_table_size,
        h.hash_table_pos()
    );
    println!(
        "Block table: {} entries at 0x{:X}",
        h.block_table_size,
        h.block_table_pos()
    );

    if h.format_version >= 1 && h.hi_block_table_offset != 0 {
        println!("Hi-block table: at 0x{:X}", h.hi_block_table_offset);
    }

    let file_names = archive.file_names();
    println!("Known file names: {} (from listfile)", file_names.len());

    if let Some(attrs) = archive.attributes() {
        println!(
            "Attributes: flags=0x{:X}, CRCs={}, times={}, MD5s={}",
            attrs.flags.bits(),
            attrs.crc32s.len(),
            attrs.file_times.len(),
            attrs.md5s.len(),
        );
    }

    if args.verbose {
        // Count occupied hash entries and existing blocks
        let occupied = archive
            .hash_table()
            .iter()
            .filter(|e| e.is_occupied())
            .count();
        let existing = archive.block_table().iter().filter(|b| b.exists()).count();
        println!("Occupied hash entries: {occupied}");
        println!("Existing block entries: {existing}");
    }

    Ok(())
}
