use std::collections::{HashSet, VecDeque};

use url::Url;

use tokio::task::JoinSet; // For tokio operations

use crate::fetcher::{Fetcher, Page};
use crate::parser::{self, ParsedPage};
use crate::progress::Progress;
use crate::stats::WebStats;

// Limit concurrent
const MAX_IN_FLIGHT: usize = 10;

type Visit = (Url, Result<Option<ParsedPage>, reqwest::Error>);

pub struct Crawler {
    fetcher: Fetcher,
}

impl Crawler {
     pub fn new(fetcher: Fetcher) -> Self {
          Self { fetcher }
     }

     // Crawls every page reachable from `start` that lies under `start`, and returns statistics about the files that exist.
     pub async fn crawl(&self, start: Url, mut report: impl FnMut(&Progress)) -> WebStats {
        let base = start.clone();

          let mut queue = VecDeque::from([start.clone()]);
          let mut seen = HashSet::from([start]);
          let mut stats = WebStats::default();
          let mut progress = Progress::default();
          let mut in_flight = JoinSet::new();

          loop {
               // Start workers until we hit the limit or run out of URLs.
               while in_flight.len() < MAX_IN_FLIGHT {
                    let Some(url) = queue.pop_front() else { break };
                    in_flight.spawn(visit(self.fetcher.clone(), url));
               }

               progress.frontier = queue.len();
               progress.in_flight = in_flight.len();
               report(&progress);

               /* 
               Wait for any worker to finish. `None` means nothing is in flight
               and the queue is empty, so no new links can appear: we're done.
               */
               let Some(finished) = in_flight.join_next().await else { break };
               let (url, result) = finished.expect("worker task panicked");

               match result {
                    Ok(Some(page)) => {
                         stats.add_words(page.word_count);

                         for link in page.links {
                              // `insert` returns false if the URL was already seen.
                              if is_under(&link, &base) && seen.insert(link.clone()) {
                                   queue.push_back(link);
                              }
                         }
                         
                         stats.add_file(&url);
                    }
                    Ok(None) => stats.add_file(&url),
                    Err(error) => {
                         eprintln!("skipping {url}: {error}");
                         progress.broken += 1;
                    }
               }
               progress.crawled += 1;
          }
          progress.done = true;
          report(&progress);

          stats
    }
}

async fn visit(fetcher: Fetcher, url: Url) -> Visit {
    let result = fetcher.fetch(&url).await.map(|page| match page {
        Page::Html(body) => Some(parser::parse(&body, &url)),
        Page::Other => None,
    });
    (url, result)
}

fn is_under(url: &Url, base: &Url) -> bool {
     url.as_str().starts_with(base.as_str()) // Only URLs that start with the base path are part of the crawl.
}