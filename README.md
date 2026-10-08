# crawl — a distributed web crawler

A web crawler written in async Rust (on `tokio`). Given a base URL, it crawls
every page reachable from it that lies under that URL and reports statistics
about what it found: the number of files, the files per extension, and the
total number of words.

## Quick start

```bash
# 1. Start Redis in Docker (first time only; afterwards: docker start crawl-redis)
docker run -d --name crawl-redis -p 6379:6379 redis:7

# 2. Build and install the `crawl` binary
cargo install --path .

# 3. Start N crawler nodes, each in its own terminal (Ctrl+C to stop)
crawl node

# 4. Submit a job, follow it, and print its statistics
crawl submit https://quotes.toscrape.com/
crawl status -f 1
crawl stats 1
```

```text
$ crawl submit https://quotes.toscrape.com/
job 1  https://quotes.toscrape.com/
$ crawl status -f 1
crawled 0      files 0      frontier 1      in flight 0    broken 0    running
...
crawled 266    files 216    frontier 0      in flight 0    broken 0    done
```

## Commands

```bash
crawl node                 # start a crawler node that joins the cluster
crawl submit <url>...      # submit jobs; prints a job ID for each and returns
crawl status <job>         # show a job's progress
crawl status -f <job>      # follow a job's progress until it's done
crawl stats <job>          # print a finished job's statistics
cargo test                 # run the unit tests
```

Every command accepts `--redis <address>` (default `redis://127.0.0.1:6379`).
To run a node on another machine, point it at the Redis machine's IP:
`crawl node --redis redis://192.168.1.20:6379`.

## Docker commands

```bash
docker run -d --name crawl-redis -p 6379:6379 redis:7   # create and start Redis
docker start crawl-redis                                 # start it again later
docker exec crawl-redis redis-cli ping                   # check it's up (PONG)
docker exec crawl-redis redis-cli hgetall job:1          # show job 1's counters
docker exec crawl-redis redis-cli FLUSHALL               # delete all jobs and results
docker stop crawl-redis                                  # stop Redis
docker rm -v crawl-redis                                 # delete the container and its data
```

Colors are turned off automatically when the output isn't a terminal, or
when `NO_COLOR` is set.

## How it works

### Code layout

| File | Job |
|---|---|
| `main.rs` | Parses the command line and calls the matching command. |
| `cli.rs` | Describes the commands and their arguments (`clap`). |
| `commands.rs` | One function per command. |
| `crawler.rs` | The crawl loop and the frontier (queue + seen set). |
| `fetcher.rs` | HTTP: fetches a URL and reports HTML, other file, or redirect. |
| `parser.rs` | Pulls the links and the word count out of an HTML page. |
| `stats.rs` | `WebStats`: the final statistics of a crawl. |
| `progress.rs` | `Progress`: live counters shown while a crawl runs. |

### The crawl loop

The crawl is a breadth-first search. One loop owns the **frontier** (a queue of
URLs to visit plus a set of every URL ever queued) and the statistics. It
starts up to **10 worker tasks** at a time; each worker fetches one URL,
parses it if it's HTML, and hands the result back. Only the loop updates the
frontier and the statistics, so no locks are needed.

A URL is queued only if it starts with the base URL **and** it isn't in the
seen set yet. Because URLs are marked as seen when they are *queued*, not
when they are visited, no URL is ever fetched twice.

The crawl is finished when the queue is empty **and** no worker is still
running. An empty queue alone is not enough: a page still being fetched may
add new links.

### What lives in Redis

| Key | Type | Holds |
|---|---|---|
| `crawl:next_job_id` | counter | the last job ID handed out |
| `crawl:job_by_url` | hash | each submitted URL → its job ID |
| `crawl:active_jobs` | set | the IDs of jobs that still have work |
| `job:<id>` | hash | `url` (the base path), `crawled`, `broken`, `in_flight`, `files`, `words`, `done` |
| `job:<id>:frontier` | list | URLs waiting to be crawled |
| `job:<id>:seen` | set | every URL ever queued for this job |
| `job:<id>:exts` | hash | extension → number of files |

### Submitting a job

`submit` looks the URL up in `crawl:job_by_url`. If it's there, it prints that
job's ID. Otherwise it takes a new ID with `INCR`, and claims the URL with
`HSETNX`, which only succeeds if the URL isn't claimed yet; if two submits of
the same URL race, only one creates a job and the other prints its ID. The new
job's keys are then created in one atomic transaction: the start URL goes into
both the frontier and the seen set, and the ID goes into `crawl:active_jobs`.

### How the nodes coordinate

Each node runs one loop that does all of its Redis work, plus up to
**10 worker tasks** (tokio tasks) that only fetch and parse pages:

1. **Claim work.** While fewer than 10 workers are running, the node claims a
   URL from the active jobs, taking the jobs in turn so that a large job can't
   keep the others waiting. Each claimed URL goes to a new worker.
2. **Crawl.** The worker fetches the URL and, if it's HTML, extracts its links
   and counts its words. It never touches Redis.
3. **Record.** When a worker finishes, the node queues the new links, adds the
   page to the job's counters, and then marks the URL as finished.

When there is no work anywhere, the node checks again every half second.

### How progress is tracked

All counters live in the job's hash, so any node can update them and any CLI
can read them:

- `crawled` goes up by one for every URL that is fully handled: a file that
  exists, or a broken link. Redirects are followed but not counted.
- `broken` counts broken links.
- `in_flight` is the number of URLs being crawled right now, across all nodes.
- `files`, `words` and `job:<id>:exts` are the statistics.
- The frontier size is the length of `job:<id>:frontier`.

`crawl status` reads these into a `Progress`, and `status -f` repeats this
every second until `done` is set. `crawl stats` reads them into a `WebStats`,
but only once `done` is set.