// For anything related to the CLI portion of the project.

use clap::{Parser, Subcommand};
use url::Url;

#[derive(Parser)]
#[command(name = "crawl", about = "A distributed web crawler")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Start a crawler node that joins the cluster
    #[command(alias = "run")]
    Node,

    /// Submit one or more URLs, each as its own crawl job
    Submit {
        #[arg(required = true)]
        urls: Vec<Url>,
    },

    /// Show the progress of a job
    Status {
        /// The job ID printed by `submit`
        job: String,

        /// Keep printing updates until the job finishes
        #[arg(short, long)]
        follow: bool,
    },

    /// Print the final statistics of a finished job
    Stats {
        /// The job ID printed by `submit`
        job: String,
    },
}
