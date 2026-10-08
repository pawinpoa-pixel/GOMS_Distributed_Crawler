// For anything related to the CLI portion of the project.

use clap::{Parser, Subcommand};
use url::Url;

#[derive(Parser)]
#[command(name = "crawl", about = "A distributed web crawler")]
pub struct Cli {
    // Address of the Redis instance
    #[arg(long, global = true, default_value = "redis://127.0.0.1:6379")]
    pub redis: String,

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
        job: u64,

        /// Keep printing updates until the job finishes
        #[arg(short, long)]
        follow: bool,
    },

    /// Print the final statistics of a finished job
    Stats {
        /// The job ID printed by `submit`
        job: u64,
    },

    /*
    /// Crawl URLs right here, without Redis (temporary, for testing)
    Local {
        #[arg(required = true)]
        urls: Vec<Url>,
    },
    */
}
