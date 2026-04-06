use anyhow::Result;
use clap::Args;
use mpq::Archive;
use std::path::PathBuf;

#[derive(Args)]
pub struct ListArgs {
    /// Path to the MPQ archive
    archive: PathBuf,

    /// Show detailed file information (size, compressed size, flags)
    #[arg(short, long)]
    long: bool,

    /// Filter files by glob pattern
    #[arg(long)]
    filter: Option<String>,

    /// Path to an external listfile
    #[arg(long)]
    listfile: Option<PathBuf>,
}

pub fn run(args: ListArgs) -> Result<()> {
    let mut archive = Archive::open(&args.archive)?;

    if let Some(listfile_path) = &args.listfile {
        let data = std::fs::read(listfile_path)?;
        let names = mpq::listfile::parse_listfile(&data);
        archive.add_file_names(&names);
    }

    let names = archive.file_names().to_vec();

    if names.is_empty() {
        eprintln!("No listfile found. Use --listfile to provide one.");
        // Show block table count as fallback
        println!("{} files in archive (names unknown)", archive.file_count());
        return Ok(());
    }

    let filter_pattern = args.filter.as_deref();

    if args.long {
        println!("{:<12} {:<12} {:<10} Name", "Size", "Compressed", "Flags");
        println!("{}", "-".repeat(60));
    }

    let mut count = 0;
    for name in &names {
        if let Some(pattern) = filter_pattern {
            if !glob_match(pattern, name) {
                continue;
            }
        }

        if args.long {
            // Look up the block entry for size info
            let block = archive.block_table().iter().enumerate().find(|(_, _)| {
                // Use hash table to find the right block for this name
                mpq::tables::find_file(archive.hash_table(), name).is_some()
            });

            if let Some(hash_idx) = mpq::tables::find_file(archive.hash_table(), name) {
                let block_idx = archive.hash_table()[hash_idx].masked_block_index() as usize;
                if let Some(block) = archive.block_table().get(block_idx) {
                    let flags_str = format_flags(block.flags);
                    println!(
                        "{:<12} {:<12} {:<10} {}",
                        block.file_size, block.compressed_size, flags_str, name,
                    );
                } else {
                    println!("{:<12} {:<12} {:<10} {}", "?", "?", "?", name);
                }
            } else {
                println!("{:<12} {:<12} {:<10} {}", "?", "?", "?", name);
            }
            let _ = block;
        } else {
            println!("{name}");
        }
        count += 1;
    }

    if args.long || filter_pattern.is_some() {
        eprintln!("{count} files listed");
    }

    Ok(())
}

fn format_flags(flags: mpq::types::FileFlags) -> String {
    use mpq::types::FileFlags;
    let mut s = String::new();
    if flags.contains(FileFlags::COMPRESS) {
        s.push('C');
    }
    if flags.contains(FileFlags::IMPLODE) {
        s.push('I');
    }
    if flags.contains(FileFlags::ENCRYPTED) {
        s.push('E');
    }
    if flags.contains(FileFlags::KEY_V2) {
        s.push('K');
    }
    if flags.contains(FileFlags::SINGLE_UNIT) {
        s.push('S');
    }
    if s.is_empty() {
        s.push('-');
    }
    s
}

/// Simple glob matching (supports `*` and `?`).
fn glob_match(pattern: &str, name: &str) -> bool {
    let pattern = pattern.to_ascii_lowercase();
    let name = name.to_ascii_lowercase().replace('/', "\\");
    glob_match_impl(pattern.as_bytes(), name.as_bytes())
}

fn glob_match_impl(pattern: &[u8], name: &[u8]) -> bool {
    let mut pi = 0;
    let mut ni = 0;
    let mut star_pi = usize::MAX;
    let mut star_ni = 0;

    while ni < name.len() {
        if pi < pattern.len() && (pattern[pi] == b'?' || pattern[pi] == name[ni]) {
            pi += 1;
            ni += 1;
        } else if pi < pattern.len() && pattern[pi] == b'*' {
            star_pi = pi;
            star_ni = ni;
            pi += 1;
        } else if star_pi != usize::MAX {
            pi = star_pi + 1;
            star_ni += 1;
            ni = star_ni;
        } else {
            return false;
        }
    }

    while pi < pattern.len() && pattern[pi] == b'*' {
        pi += 1;
    }

    pi == pattern.len()
}
