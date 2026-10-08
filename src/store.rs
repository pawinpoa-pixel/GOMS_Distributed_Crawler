use std::time::Duration;

use redis::aio::MultiplexedConnection;
use redis::{AsyncConnectionConfig, AsyncTypedCommands, Client, RedisResult};
use url::Url;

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
}
