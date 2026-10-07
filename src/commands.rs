// Each function is responsible for exactly one command.

use std::time::{Duration, Instant};

use crate::crawler::Crawler;
use crate::fetcher::Fetcher;

use url::Url;

pub fn node() {
    // TODO: This will be added later.
}

pub async fn submit(urls: &[Url]) {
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

pub fn status(job: &str, follow: bool) {
    println!("status of job {job}, follow: {follow}");
}

pub fn stats(job: &str) {
    println!("stats of job {job}");
}
