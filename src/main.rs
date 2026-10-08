mod cli;
mod commands;
mod crawler;
mod fetcher;
mod parser;
mod stats;
mod panel;
mod progress;
mod store;

use clap::Parser;
use cli::{Cli, Command};

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    match cli.command {
        Command::Node => commands::node(&cli.redis).await,
        Command::Submit { urls } => commands::submit(&cli.redis, &urls).await,
        Command::Status { job, follow } => commands::status(&cli.redis, job, follow).await,
        Command::Stats { job } => commands::stats(&cli.redis, job).await,
    }
}