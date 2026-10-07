# crawl — a distributed web crawler

A web crawler written in async Rust (on `tokio`). Given a base URL, it crawls
every page reachable from it that lies under that URL and reports statistics
about what it found: the number of files, the files per extension, and the
total number of words.

## Building

```bash
cargo build --release
```

The binary is `target/release/crawl`.

## Usage

```bash
crawl node                      # start a crawler node (TODO: needs Redis)
crawl submit <url>...           # submit one or more crawl jobs
crawl status <job>              # show a job's progress
crawl status -f <job>           # follow a job's progress until it's done
crawl stats <job>               # print a finished job's statistics
```

For now, `submit` runs the crawl itself in one process and prints its
progress and statistics:

```text
$ crawl submit https://quotes.toscrape.com/
https://quotes.toscrape.com/
crawled 53     frontier 76     in flight 10   broken 0    running
crawled 166    frontier 0      in flight 0    broken 0    done
────────────────────────────────────────────────────────────────
files: 166   extensions: 2   words: 18262
  html 164  css 2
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