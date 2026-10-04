use std::collections::{HashSet, VecDeque};

use url::Url;

use crate::fetcher::{Fetcher, Page};
use crate::parser;

pub struct Crawler {
    fetcher: Fetcher,
}

impl Crawler {
    pub fn new(fetcher: Fetcher) -> Self {
        Self { fetcher }
    }

    /// Crawls every page reachable from `start` that lies under `start`,
    /// and returns the URLs that exist (broken links are skipped).
    pub async fn crawl(&self, start: Url) -> Vec<Url> {
        let base = start.clone();

        let mut queue = VecDeque::from([start.clone()]);
        let mut seen = HashSet::from([start]);
        let mut found = Vec::new();

        while let Some(url) = queue.pop_front() {
          match self.fetcher.fetch(&url).await {
               Ok(Page::Html(body)) => {
                    for link in parser::extract_links(&body, &url) {
                         // `insert` returns false if the URL was already seen.
                         if is_under(&link, &base) && seen.insert(link.clone()) {
                              queue.push_back(link);
                         }
                    }
                    found.push(url);
               }
               Ok(Page::Other) => found.push(url),
               Err(error) => eprintln!("skipping {url}: {error}"),
          }
     }
     found
     }
}

fn is_under(url: &Url, base: &Url) -> bool {
    url.as_str().starts_with(base.as_str()) // Only URLs that start with the base path are part of the crawl.
}
