mod cli;
mod commands;

use clap::Parser;
use cli::{Cli, Command};

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Command::Node => commands::node(),
        Command::Submit { urls } => commands::submit(&urls),
        Command::Status { job, follow } => commands::status(&job, follow),
        Command::Stats { job } => commands::stats(&job),
    }
}
