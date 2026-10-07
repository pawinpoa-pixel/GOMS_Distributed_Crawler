use std::collections::{HashSet, VecDeque};

use url::Url;

use tokio::task::JoinSet; // For tokio operations

use crate::fetcher::{Fetcher, Page};
use crate::parser::{self, ParsedPage};
use crate::progress::Progress;
use crate::stats::WebStats;

// Limit concurrent
const MAX_IN_FLIGHT: usize = 10;

enum Found {
    Html(ParsedPage),
    Other,
    Redirect(Url),
}

pub struct Crawler {
    fetcher: Fetcher,
}

type Visit = (Url, Result<Found, reqwest::Error>);

impl Crawler {
     pub fn new(fetcher: Fetcher) -> Self {
          Self { fetcher }
     }

     /*
     Crawls every page reachable from `start` that lies under `start`,
     and returns statistics about the files that exist.
     */
     pub async fn crawl(&self, start: Url, mut report: impl FnMut(&Progress)) -> WebStats {
          let mut frontier = Frontier::new(start);
          let mut stats = WebStats::default();
          let mut progress = Progress::default();
          let mut in_flight = JoinSet::new();

          loop {
               // Start workers until we hit the limit or run out of URLs.
               while in_flight.len() < MAX_IN_FLIGHT {
                    let Some(url) = frontier.pop() else { break };
                    in_flight.spawn(visit(self.fetcher.clone(), url));
               }

               progress.frontier = frontier.len();
               progress.in_flight = in_flight.len();
               report(&progress);

               // Wait for any worker to finish. `None` means nothing is in flight
               // and the frontier is empty, so no new links can appear: we're done.
               let Some(finished) = in_flight.join_next().await else { break };
               let (url, result) = finished.expect("worker task panicked");

               match result {
                    Ok(Found::Html(page)) => {
                    stats.add_file(&url);
                    stats.add_words(page.word_count);
                    for link in page.links {
                         frontier.push(link);
                    }
                    }
                    Ok(Found::Other) => stats.add_file(&url),
                    Ok(Found::Redirect(target)) => {
                    // Not a file itself: follow it like a link, and don't count it.
                    frontier.push(target);
                    continue;
                    }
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

/*
A worker: fetches one URL and, if it's HTML, parses it. 
It owns everything it uses, so it can run as its own task.
*/
async fn visit(fetcher: Fetcher, url: Url) -> Visit {
    let result = fetcher.fetch(&url).await.map(|page| match page {
        Page::Html(body) => Found::Html(parser::parse(&body, &url)),
        Page::Other => Found::Other,
        Page::Redirect(target) => Found::Redirect(target),
    });
    (url, result)
}

struct Frontier {
    base: Url,
    queue: VecDeque<Url>,
    seen: HashSet<Url>,
}

impl Frontier {
     fn new(start: Url) -> Self {
          Self {
               base: start.clone(),
               queue: VecDeque::from([start.clone()]),
               seen: HashSet::from([start]),
          }
     }

     // Queues `url` if it's under the base path and hasn't been seen before.
     fn push(&mut self, url: Url) {
          // `insert` returns false if the URL was already seen.
          if url.as_str().starts_with(self.base.as_str()) && self.seen.insert(url.clone()) {
               self.queue.push_back(url);
          }
     }

     fn pop(&mut self) -> Option<Url> {
          self.queue.pop_front()
     }

     fn len(&self) -> usize {
          self.queue.len()
     }
}