// Each function is responsible for exactly one command.

use std::time::Duration;

use colored::Colorize;
use url::Url;

use crate::crawler::Crawler;
use crate::fetcher::Fetcher;
use crate::stats::WebStats;
use crate::store::Store;
use crate::panel;

/*
How the final stats are printed. Change this one line to switch:
`false = simple lines, `true` = colored panel with percentage bars.
*/
const PANEL_STYLE: bool = true;

// Starts a crawler node: it crawls work from Redis until stopped (Ctrl+C).
pub async fn node(redis: &str) {
    let store = connect(redis).await;
    let active = store.active_job_count().await.expect("Redis stopped answering");

    println!(
        "{} connected to {redis} ({active} active jobs). Press Ctrl+C to stop.",
        "node".green().bold()
    );

    let crawler = Crawler::new(Fetcher::new(), store);
    if let Err(error) = crawler.run().await {
        eprintln!("{} lost the connection to Redis: {error}", "error:".red().bold());
        std::process::exit(1);
    }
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

// Prints the final stats in the style chosen by `PANEL_STYLE`.
fn print_stats(stats: &WebStats) {
    if PANEL_STYLE {
        println!("\n{}", panel::render(stats));
    } else {
        println!("{}", "─".repeat(64).dimmed());
        println!("{stats}");
    }
}

// This is before implementation of ReDis.
/*
pub async fn submit_pre_redis(urls: &[Url]) {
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
*/

/// Prints a job's progress once or, with `follow`, every second until the job is done.
pub async fn status(redis: &str, job: u64, follow: bool) {
    let store = connect(redis).await;

    loop {
        let Some(progress) = store.progress(job).await.expect("Redis stopped answering") else {
            no_such_job(job);
        };
        println!("{progress}");

        if !follow || progress.done {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// Prints a finished job's stats, or says that it isn't done yet.
pub async fn stats(redis: &str, job: u64) {
    let store = connect(redis).await;

    let Some(progress) = store.progress(job).await.expect("Redis stopped answering") else {
        no_such_job(job);
    };
    if !progress.done {
        println!("job {job} is not done yet: {progress}");
        return;
    }

    let stats = store.stats(job).await.expect("Redis stopped answering");
    print_stats(&stats);
}

/// Says that the job doesn't exist, and exits.
fn no_such_job(job: u64) -> ! {
    eprintln!("{} no such job: {job}", "error:".red().bold());
    std::process::exit(1);
}

/* 
Temporary: crawls each URL right here in memory, printing its progress
(at most once a second) and then its stats.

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
*/