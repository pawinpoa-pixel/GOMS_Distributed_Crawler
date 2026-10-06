// Each function is responsible for exactly one command.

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

        let stats = crawler.crawl(start).await;
        println!("{url}");
        println!("{stats}");
    }
}

pub fn status(job: &str, follow: bool) {
    // TODO: This will be added later.
}

pub fn stats(job: &str) {
    // TODO: This will be added later.
}
