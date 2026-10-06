use std::fmt;

#[derive(Debug, Default)]
pub struct Progress {
    // URLs fully handled
    pub crawled: usize,
    // URLs waiting in the queue
    pub frontier: usize,
    // URLs being fetched right now
    pub in_flight: usize,
    // URLs that turned out to be broken (also counted in `crawled`)
    pub broken: usize,
    // true once the queue is empty and nothing is in flight
    pub done: bool,
}

impl fmt::Display for Progress {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let state = if self.done { "done" } else { "running" };
        write!(
            f,
            "crawled {}   frontier {}   in flight {}   broken {}   {state}",
            self.crawled, self.frontier, self.in_flight, self.broken
        )
    }
}
