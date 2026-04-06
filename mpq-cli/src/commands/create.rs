use anyhow::Result;
use clap::Args;
use mpq::writer::{ArchiveWriter, CreateOptions};
use std::path::PathBuf;

#[derive(Args)]
pub struct CreateArgs {
    /// Output MPQ archive path
    output: PathBuf,

    /// Source directory to archive
    #[arg(long)]
    from: PathBuf,

    /// Sector size shift (sector size = 512 << N, default: 3 = 4096 bytes)
    #[arg(long, default_value = "3")]
    sector_shift: u16,

    /// Compression level (0-9, default: 6)
    #[arg(long, default_value = "6")]
    compression_level: u32,

    /// Disable compression (store files raw)
    #[arg(long)]
    no_compress: bool,

    /// Don't generate (attributes) file
    #[arg(long)]
    no_attributes: bool,
}

pub fn run(args: CreateArgs) -> Result<()> {
    let options = CreateOptions {
        sector_size_shift: args.sector_shift,
        compression: if args.no_compress {
            flate2::Compression::none()
        } else {
            flate2::Compression::new(args.compression_level)
        },
        write_attributes: !args.no_attributes,
    };

    let mut writer = ArchiveWriter::with_options(options);

    let from = args.from.canonicalize()?;
    walk_dir(&from, &from, &mut writer)?;

    writer.write_to_path(&args.output)?;

    println!("Created {}", args.output.display());
    Ok(())
}

fn walk_dir(
    root: &std::path::Path,
    current: &std::path::Path,
    writer: &mut ArchiveWriter,
) -> Result<()> {
    for entry in std::fs::read_dir(current)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            walk_dir(root, &path, writer)?;
        } else if path.is_file() {
            let relative = path.strip_prefix(root)?;
            // MPQ paths use backslash separators
            let mpq_name = relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("\\");

            let data = std::fs::read(&path)?;
            writer.add_file(mpq_name, data);
        }
    }
    Ok(())
}
