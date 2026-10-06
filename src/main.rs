mod cli;
mod commands;
mod crawler;
mod fetcher;
mod parser;
mod stats;
mod progress;

use clap::Parser;
use cli::{Cli, Command};

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    match cli.command {
        Command::Node => commands::node(),
        Command::Submit { urls } => commands::submit(&urls).await,
        Command::Status { job, follow } => commands::status(&job, follow),
        Command::Stats { job } => commands::stats(&job),
    }
}