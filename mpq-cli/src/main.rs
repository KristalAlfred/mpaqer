mod commands;

use clap::Parser;

#[derive(Parser)]
#[command(name = "mpq", about = "MPQ archive tool for WoW 3.3.5")]
struct Cli {
    #[command(subcommand)]
    command: commands::Command,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    cli.command.run()
}
