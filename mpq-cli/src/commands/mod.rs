pub mod create;
pub mod extract;
pub mod info;
pub mod list;
pub mod verify;

use clap::Subcommand;

#[derive(Subcommand)]
pub enum Command {
    /// Create a new MPQ archive from a directory
    Create(create::CreateArgs),
    /// List files in an MPQ archive
    List(list::ListArgs),
    /// Extract files from an MPQ archive
    Extract(extract::ExtractArgs),
    /// Show archive header information
    Info(info::InfoArgs),
    /// Verify file integrity
    Verify(verify::VerifyArgs),
}

impl Command {
    pub fn run(self) -> anyhow::Result<()> {
        match self {
            Command::Create(args) => create::run(args),
            Command::List(args) => list::run(args),
            Command::Extract(args) => extract::run(args),
            Command::Info(args) => info::run(args),
            Command::Verify(args) => verify::run(args),
        }
    }
}
