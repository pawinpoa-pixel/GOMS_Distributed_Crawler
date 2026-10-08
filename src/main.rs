mod cli;
mod commands;
mod crawler;
mod fetcher;
mod parser;
mod stats;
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
        Command::Local { urls } => commands::local(&urls).await,
        Command::Status { job, follow } => commands::status(&job, follow),
        Command::Stats { job } => commands::stats(&job),
    }
}