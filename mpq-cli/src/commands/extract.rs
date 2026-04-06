use anyhow::{bail, Context, Result};
use clap::Args;
use mpq::Archive;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Args)]
pub struct ExtractArgs {
    /// Path to the MPQ archive
    archive: PathBuf,

    /// Specific files to extract (extracts all if omitted)
    files: Vec<String>,

    /// Output directory
    #[arg(short, long, default_value = ".")]
    output: PathBuf,

    /// Overwrite existing files
    #[arg(long)]
    overwrite: bool,

    /// Path to an external listfile
    #[arg(long)]
    listfile: Option<PathBuf>,
}

pub fn run(args: ExtractArgs) -> Result<()> {
    let mut archive = Archive::open(&args.archive)?;

    if let Some(listfile_path) = &args.listfile {
        let data = std::fs::read(listfile_path)?;
        let names = mpq::listfile::parse_listfile(&data);
        archive.add_file_names(&names);
    }

    let files_to_extract: Vec<String> = if args.files.is_empty() {
        archive.file_names().to_vec()
    } else {
        args.files.clone()
    };

    if files_to_extract.is_empty() {
        bail!("No files to extract. Provide file names or use --listfile.");
    }

    let mut extracted = 0;
    let mut errors = 0;

    for name in &files_to_extract {
        let out_path = build_output_path(&args.output, name);

        if out_path.exists() && !args.overwrite {
            eprintln!("skip (exists): {name}");
            continue;
        }

        match archive.read_file(name) {
            Ok(data) => {
                if let Some(parent) = out_path.parent() {
                    fs::create_dir_all(parent)
                        .with_context(|| format!("creating directory for {name}"))?;
                }
                fs::write(&out_path, &data)
                    .with_context(|| format!("writing {}", out_path.display()))?;
                extracted += 1;
            }
            Err(e) => {
                eprintln!("error: {name}: {e}");
                errors += 1;
            }
        }
    }

    eprintln!("{extracted} extracted, {errors} errors");
    Ok(())
}

/// Convert an MPQ internal path (backslash-separated) to a local file path.
fn build_output_path(base: &Path, mpq_name: &str) -> PathBuf {
    let normalized = mpq_name.replace('\\', "/");
    // Strip any leading slashes
    let normalized = normalized.trim_start_matches('/');
    base.join(normalized)
}
