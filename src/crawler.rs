use std::collections::{HashSet, VecDeque};
use std::time::Duration;
use url::Url;
use redis::RedisResult;
use tokio::task::JoinSet; // For tokio operations

use crate::fetcher::{Fetcher, Page};
use crate::parser::{self, ParsedPage};
use crate::store::{Claim, Store};

// Limit concurrent
const MAX_IN_FLIGHT: usize = 10;

// How long a node with nothing to do waits before looking for work again.
const IDLE_WAIT: Duration = Duration::from_millis(500);

enum Found {
    Html(ParsedPage),
    Other,
    Redirect(Url),
}

pub struct Crawler {
    fetcher: Fetcher,
    store: Store,
}

// What a worker hands back: the claim it worked on and what it found.
type Visit = (Claim, Result<Found, reqwest::Error>);

impl Crawler {
     pub fn new(fetcher: Fetcher, store: Store) -> Self {
          Self { fetcher, store }
     }

     /* 
     Crawls forever: claims URLs from every active job, crawls them, and
     records the results. Only returns if Redis fails.
     */
     pub async fn run(&self) -> RedisResult<()> {
          let mut in_flight = JoinSet::new();
          let mut turn = 0; // whose turn it is to get the next free slot

          loop {
               self.fill(&mut in_flight, &mut turn).await?;

               // Nothing running and nothing to claim: wait, then look again.
               let Some(finished) = in_flight.join_next().await else {
                    tokio::time::sleep(IDLE_WAIT).await;
                    continue;
               };
               let (claim, result) = finished.expect("worker task panicked");
               self.record(claim, result).await?;
          }
     }

     /*
     Starts workers until we hit the limit or no job has work left.
     Jobs take turns, so a big job can't keep the others waiting.
     */
     async fn fill(&self, in_flight: &mut JoinSet<Visit>, turn: &mut usize) -> RedisResult<()> {
          let jobs = self.store.active_jobs().await?;
          let mut empty_in_a_row = 0; // jobs in a row that had nothing to claim

          while in_flight.len() < MAX_IN_FLIGHT && empty_in_a_row < jobs.len() {
               let job = jobs[*turn % jobs.len()];
               *turn += 1;

               match self.store.claim(job).await? {
                    Some(claim) => {
                    in_flight.spawn(visit(self.fetcher.clone(), claim));
                    empty_in_a_row = 0;
                    }
                    None => empty_in_a_row += 1,
               }
          }
          Ok(())
     }

     // Writes what a worker found back to Redis.
     async fn record(&self, claim: Claim, result: Result<Found, reqwest::Error>) -> RedisResult<()> {
          let Claim { job, base, url } = claim;

          match result {
               Ok(Found::Html(page)) => {
                    for link in page.links {
                         if let Some(link) = in_job(link, &base) {
                              self.store.push_link(job, &link).await?;
                         }
                    }
                    self.store.record_file(job, &url, page.word_count).await?;
               }
               Ok(Found::Other) => self.store.record_file(job, &url, 0).await?,
               Ok(Found::Redirect(target)) => {
                    // Not a file itself: follow it like a link, and don't count it.
                    if let Some(target) = in_job(target, &base) {
                         self.store.push_link(job, &target).await?;
                    }
               }
               Err(error) => {
                    eprintln!("skipping {url}: {error}");
                    self.store.record_broken(job).await?;
               }
          }

          // Only now, with its links and counts saved, is the URL finished.
          if self.store.finish(job).await? {
               println!("job {job} done");
          }
          Ok(())
     }
}

/*
A worker: fetches one URL and, if it's HTML, parses it. 
It owns everything it uses, so it can run as its own task.
*/
async fn visit(fetcher: Fetcher, claim: Claim) -> Visit {
    let result = fetcher.fetch(&claim.url).await.map(|page| match page {
        Page::Html(body) => Found::Html(parser::parse(&body, &claim.url)),
        Page::Other => Found::Other,
        Page::Redirect(target) => Found::Redirect(target),
    });
    (claim, result)
}

/*
Returns url if it's part of the job (it starts with the base URL), or
None if it isn't. On the same host, http and https serve the same
pages, so the URL is first switched to the job's scheme.
*/
fn in_job(mut url: Url, base: &Url) -> Option<Url> {
    if url.host_str() == base.host_str() {
        let _ = url.set_scheme(base.scheme()); // fails only for odd schemes
    }
    url.as_str().starts_with(base.as_str()).then_some(url)
}

/*
// Only URLs that start with the job's base URL are part of the crawl.
fn is_under(url: &Url, base: &Url) -> bool {
    url.as_str().starts_with(base.as_str())
}
*/

// Pre-ReDis implementation
/*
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
*/

/*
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
*/