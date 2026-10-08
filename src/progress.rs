use std::fmt;

use colored::Colorize;

#[derive(Debug, Default)]
pub struct Progress {
    // URLs fully handled
    pub crawled: usize,
    // URLs waiting in the queue
    pub frontier: usize,
    // URLs that turned out to be files (pages, images, ...)
    pub files: usize,
    // URLs being fetched right now
    pub in_flight: usize,
    // URLs that turned out to be broken (also counted in `crawled`)
    pub broken: usize,
    // true once the queue is empty and nothing is in flight
    pub done: bool,
}

// Improved display so it has colors and dividers now.
impl fmt::Display for Progress {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let broken = self.broken.to_string();
        let broken = if self.broken > 0 { broken.red().bold() } else { broken.bold() };
        let state = if self.done { "done".green().bold() } else { "running".yellow() };

        // Labels are dimmed, numbers bold; `{:<6}` pads so the columns line up.
        write!(
            f,
            "{} {:<6} {} {:<6} {} {:<6} {} {:<4} {} {:<4} {state}",
            "crawled".dimmed(),
            self.crawled.to_string().bold(),
            "files".dimmed(),
            self.files.to_string().bold(),
            "frontier".dimmed(),
            self.frontier.to_string().bold(),
            "in flight".dimmed(),
            self.in_flight.to_string().bold(),
            "broken".dimmed(),
            broken,
        )
    }
}