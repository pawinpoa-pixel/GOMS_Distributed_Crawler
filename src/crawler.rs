use std::collections::{HashSet, VecDeque};

use url::Url;

use tokio::task::JoinSet; // For tokio operations

use crate::fetcher::{Fetcher, Page};
use crate::parser::{self, ParsedPage};
use crate::stats::WebStats;

// Limit concurrent
const MAX_CONCUR: usize = 10;

type Visit = (Url, Result<Option<ParsedPage>, reqwest::Error>);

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
          let mut in_flight = JoinSet::new();

          loop {
               // Start workers until we hit the limit or run out of URLs.
               while in_flight.len() < MAX_CONCUR {
                    let Some(url) = queue.pop_front() else { break };
                    in_flight.spawn(visit(self.fetcher.clone(), url));
               }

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
                    Err(error) => eprintln!("skipping {url}: {error}"),
               }
          }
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