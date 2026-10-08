use std::collections::HashMap;
use std::time::Duration;
use std::sync::LazyLock;

use redis::aio::MultiplexedConnection;
use redis::{AsyncConnectionConfig, AsyncTypedCommands, Client, RedisResult, Script};
use url::Url;

use crate::progress::Progress;
use crate::stats::{WebStats, extension_of};

// Counter that hands out job IDs: 1, 2, 3, ...
const NEXT_JOB_ID: &str = "crawl:next_job_id";
// Hash from each submitted URL to its job ID.
const JOB_BY_URL: &str = "crawl:job_by_url";
// The set of IDs of jobs that still have work to do.
const ACTIVE_JOBS: &str = "crawl:active_jobs";

// One job's hash: its url plus its counters.
fn job_key(id: u64) -> String {
     format!("job:{id}")
}

// One job's list of URLs waiting to be crawled.
fn frontier_key(id: u64) -> String {
    format!("job:{id}:frontier")
}

// One job's set of every URL ever queued.
fn seen_key(id: u64) -> String {
    format!("job:{id}:seen")
}

// One job's hash from extension to number of files.
fn exts_key(id: u64) -> String {
    format!("job:{id}:exts")
}


// Takes the next URL from a job's frontier and counts it as in flight.
static CLAIM: LazyLock<Script> = LazyLock::new(|| {
Script::new(
     r"
     local url = redis.call('LPOP', KEYS[1])
     if not url then return false end
     redis.call('HINCRBY', KEYS[2], 'in_flight', 1)
     return {url, redis.call('HGET', KEYS[2], 'url')}
     ",
)
});

/*
Marks a claimed URL as finished and, if that was the job's last piece of
work (nothing in flight and nothing queued), marks the job done. All in
one atomic step, so no other node can claim or finish anything in between.
Returns 1 if the job just became done, 0 otherwise.
KEYS[1] = the job's hash, KEYS[2] = its frontier, KEYS[3] = the active 
jobs set; ARGV[1] = the job ID.
*/
static FINISH: LazyLock<Script> = LazyLock::new(|| {
     Script::new(
          r"
          redis.call('HINCRBY', KEYS[1], 'crawled', 1)
          local in_flight = redis.call('HINCRBY', KEYS[1], 'in_flight', -1)
          if in_flight == 0 and redis.call('LLEN', KEYS[2]) == 0 then
               redis.call('HSET', KEYS[1], 'done', 1)
               redis.call('SREM', KEYS[3], ARGV[1])
               return 1
          end
          return 0
          ",
     )
});

// A URL claimed from a job, ready to be crawled.
pub struct Claim {
    pub job: u64,
    /// The job's base URL: only links under it are followed.
    pub base: Url,
    pub url: Url,
}

// Reads a counter from a job's hash. A missing field counts as 0.
fn number(job: &HashMap<String, String>, field: &str) -> usize {
    job.get(field).and_then(|value| value.parse().ok()).unwrap_or(0)
}

// A handle to the shared Redis. Cheap to clone: clones share one connection.
#[derive(Clone)]
pub struct Store {
     conn: MultiplexedConnection,
}

impl Store {
     // Connects to the Redis at address.
     pub async fn connect(address: &str) -> RedisResult<Self> {
          // Give up after 5 seconds instead of hanging on a wrong address.
          let config = AsyncConnectionConfig::new()
          .set_connection_timeout(Some(Duration::from_secs(5)));

          let conn = Client::open(address)?
          .get_multiplexed_async_connection_with_config(&config)
          .await?;
          Ok(Self { conn })
     }

     // How many jobs still have work to do.
     pub async fn active_job_count(&self) -> RedisResult<usize> {
          // Commands need a `&mut` connection, so we use a (cheap) clone.
          self.conn.clone().scard(ACTIVE_JOBS).await
     }

     /*
     Creates a job for `url` and returns its ID. If `url` was submitted
     before, returns that job's ID instead. `true` means a new job.
     */
     pub async fn submit(&self, url: &Url) -> RedisResult<(u64, bool)> {
          let mut conn = self.conn.clone();
          let url = url.as_str();

          // Already submitted? Then just return that job's ID.
          if let Some(id) = conn.hget(JOB_BY_URL, url).await? {
               return Ok((id.parse().expect("job IDs are numbers"), false));
          }

          /*
          Take a new ID and claim the URL. HSETNX only sets the field if it's
          missing, so if two submits of the same URL race, only one wins.
          */
          let id = conn.incr(NEXT_JOB_ID, 1).await? as u64;
          if !conn.hset_nx(JOB_BY_URL, url, id).await? {
               let winner = conn.hget(JOB_BY_URL, url).await?.expect("the URL was just claimed");
               return Ok((winner.parse().expect("job IDs are numbers"), false));
          }

          // Set up the job and make it visible to the nodes, all in one step.
          let fields = [
               ("url", url),
               ("crawled", "0"),
               ("broken", "0"),
               ("in_flight", "0"),
               ("files", "0"),
               ("words", "0"),
               ("done", "0"),
          ];
          redis::pipe()
               .atomic()
               .hset_multiple(job_key(id), &fields)
               .sadd(seen_key(id), url)
               .rpush(frontier_key(id), url)
               .sadd(ACTIVE_JOBS, id)
               .exec_async(&mut conn)
               .await?;

          Ok((id, true))
     }


     // The live progress of job `id`, or `None` if there is no such job.
     pub async fn progress(&self, id: u64) -> RedisResult<Option<Progress>> {
          let mut conn = self.conn.clone();
          let job = conn.hgetall(job_key(id)).await?;
          if job.is_empty() {
               return Ok(None);
          }

          Ok(Some(Progress {
               crawled: number(&job, "crawled"),
               files: number(&job, "files"),
               frontier: conn.llen(frontier_key(id)).await?,
               in_flight: number(&job, "in_flight"),
               broken: number(&job, "broken"),
               done: number(&job, "done") == 1,
          }))
     }

     // The statistics of job `id`, as counted so far.
     pub async fn stats(&self, id: u64) -> RedisResult<WebStats> {
          let mut conn = self.conn.clone();
          let job = conn.hgetall(job_key(id)).await?;

          let ext_counts: HashMap<String, usize> = conn
          .hgetall(exts_key(id))
          .await?
          .into_iter()
          .map(|(ext, count)| (ext, count.parse().unwrap_or(0)))
          .collect();

          Ok(WebStats {
               num_files: number(&job, "files"),
               num_extensions: ext_counts.len(),
               extension_counts: ext_counts,
               total_word_count: number(&job, "words") as u64,
          })
     }


     // The IDs of all jobs that still have work to do, smallest first.
     pub async fn active_jobs(&self) -> RedisResult<Vec<u64>> {
          let ids = self.conn.clone().smembers(ACTIVE_JOBS).await?;
          let mut ids: Vec<u64> = ids.iter().filter_map(|id| id.parse().ok()).collect();
          ids.sort();
          Ok(ids)
     }

     // Claims the next URL of job `id`, or `None` if its frontier is empty.
     pub async fn claim(&self, id: u64) -> RedisResult<Option<Claim>> {
          let mut conn = self.conn.clone();
          let reply: Option<(String, String)> = CLAIM
          .key(frontier_key(id))
          .key(job_key(id))
          .invoke_async(&mut conn)
          .await?;

          Ok(reply.map(|(url, base)| Claim {
               job: id,
               base: Url::parse(&base).expect("jobs hold valid URLs"),
               url: Url::parse(&url).expect("frontiers hold valid URLs"),
          }))
     }

     /*
     Queues `url` in job `id`, unless it was queued before. SADD replies 1 
     only for a new member, so two nodes can never both queue a URL.
     */
     pub async fn push_link(&self, id: u64, url: &Url) -> RedisResult<()> {
          let mut conn = self.conn.clone();
          if conn.sadd(seen_key(id), url.as_str()).await? == 1 {
               conn.rpush(frontier_key(id), url.as_str()).await?;
          }
          Ok(())
     }

     // Counts a file that exists, with its words (0 for non-HTML files).
     pub async fn record_file(&self, id: u64, url: &Url, words: u64) -> RedisResult<()> {
          redis::pipe()
          .atomic()
          .hincr(job_key(id), "files", 1)
          .hincr(job_key(id), "words", words)
          .hincr(job_key(id), "crawled", 1)
          .hincr(exts_key(id), extension_of(url), 1)
          .exec_async(&mut self.conn.clone())
          .await
     }

     // Counts a broken link.
     pub async fn record_broken(&self, id: u64) -> RedisResult<()> {
        self.conn.clone().hincr(job_key(id), "broken", 1).await?;
        Ok(())
    }

     /// Marks a claimed URL of job `id` as no longer in flight.
     pub async fn finish(&self, id: u64) -> RedisResult<bool> {
          FINISH
          .key(job_key(id))
          .key(frontier_key(id))
          .key(ACTIVE_JOBS)
          .arg(id)
          .invoke_async(&mut self.conn.clone())
          .await
     }

     /*
     // Counts a broken link.
     pub async fn record_broken(&self, id: u64) -> RedisResult<()> {
          redis::pipe()
          .atomic()
          .hincr(job_key(id), "broken", 1)
          .hincr(job_key(id), "crawled", 1)
          .exec_async(&mut self.conn.clone())
          .await
     }
     */
}
