use std::collections::{HashSet, VecDeque};

use url::Url;

use crate::fetcher::{Fetcher, Page};
use crate::parser;
use crate::stats::WebStats;

pub struct Crawler {
    fetcher: Fetcher,
}

impl Crawler {
     pub fn new(fetcher: Fetcher) -> Self {
          Self { fetcher }
     }

     // Crawls every page reachable from `start` that lies under `start`, and returns statistics about the files that exist.
     pub async fn crawl(&self, start: Url) -> WebStats {
          let base = start.clone();

          let mut queue = VecDeque::from([start.clone()]);
          let mut seen = HashSet::from([start]);
          let mut stats = WebStats::default();

          while let Some(url) = queue.pop_front() {
               match self.fetcher.fetch(&url).await {
                    Ok(Page::Html(body)) => {
                         let page = parser::parse(&body, &url);
                         stats.add_words(page.word_count);

                         for link in page.links {
                              if is_under(&link, &base) && seen.insert(link.clone()) {
                                   queue.push_back(link);
                              }
                         }

                         stats.add_file(&url);
                    }
                    Ok(Page::Other) => stats.add_file(&url),
                    Err(error) => eprintln!("skipping {url}: {error}"),
               }
          }
          stats
    }
}

fn is_under(url: &Url, base: &Url) -> bool {
     url.as_str().starts_with(base.as_str()) // Only URLs that start with the base path are part of the crawl.
}