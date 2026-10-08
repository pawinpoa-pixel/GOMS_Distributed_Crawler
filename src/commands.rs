// Each function is responsible for exactly one command.

use std::time::{Duration, Instant};

use colored::Colorize;
use url::Url;

use crate::crawler::Crawler;
use crate::fetcher::Fetcher;
use crate::stats::WebStats;
use crate::store::Store;

// Starts a crawler node. For now it only connects to Redis.
pub async fn node(redis: &str) {
    let store = connect(redis).await;
    let active = store.active_job_count().await.expect("Redis stopped answering");
    println!("{} connected to {redis} ({active} active jobs)", "node".green().bold());
}

// Connects to Redis, or explains the problem and exits.
async fn connect(redis: &str) -> Store {
    match Store::connect(redis).await {
        Ok(store) => store,
        Err(error) => {
            eprintln!("{} can't connect to Redis at {redis}: {error}", "error:".red().bold());
            eprintln!("Is it running? Try: docker start crawl-redis");
            std::process::exit(1);
        }
    }
}

// This is before implementation of ReDis.
pub async fn submit_sequential(urls: &[Url]) {
    let crawler = Crawler::new(Fetcher::new());

    for url in urls {
        let mut start = url.clone();
        start.set_fragment(None);
        println!("{url}");

        let mut last_print = Instant::now();
        let stats = crawler
            .crawl(start, |progress| {
                if progress.done || last_print.elapsed() >= Duration::from_secs(1) {
                    println!("{progress}");
                    last_print = Instant::now();
                }
            })
            .await;

        println!("{stats}");
    }
}

pub async fn submit(redis: &str, urls: &[Url]) {
    let store = connect(redis).await;

    for url in urls {
        let mut start = url.clone();
        start.set_fragment(None);

        let (id, is_new) = store.submit(&start).await.expect("Redis stopped answering");
        let note = if is_new { "" } else { "  (already submitted)" };

        println!("{} {}  {start}{}", "job".dimmed(), id.to_string().bold(), note.dimmed());
    }
}

/* 
Temporary: crawls each URL right here in memory, printing its progress
(at most once a second) and then its stats.

TODO: Replace this by node commmand later.
*/
pub async fn local(urls: &[Url]) {
    let crawler = Crawler::new(Fetcher::new());

    for url in urls {
        let mut start = url.clone();
        start.set_fragment(None);
        println!("{}", url.as_str().bold().underline());

        let mut last_print = Instant::now();
        let stats = crawler
            .crawl(start, |progress| {
                if progress.done || last_print.elapsed() >= Duration::from_secs(1) {
                    println!("{progress}");
                    last_print = Instant::now();
                }
            })
            .await;

        println!("{}", &stats);
        
        // Spacing for readability
        if urls.len() > 1 { println!(""); }
    }
}

pub fn status(job: &str, follow: bool) {
    println!("status of job {job}, follow: {follow}");
}

pub fn stats(job: &str) {
    println!("stats of job {job}");
}
