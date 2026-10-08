use std::collections::HashMap;
use std::fmt;

use colored::Colorize;
use url::Url;

#[derive(Debug, Default)]
pub struct WebStats {
     pub num_files: usize,
     pub num_extensions: usize,
     pub extension_counts: HashMap<String, usize>,
     pub total_word_count: u64,
}

/*
impl WebStats {
     // Counts one file that exists. Call this once per unique URL.
     pub fn add_file(&mut self, url: &Url) {
          self.num_files += 1;
          *self.extension_counts.entry(extension_of(url)).or_insert(0) += 1;
          self.num_extensions = self.extension_counts.len();
     }

     // Adds the words found on one HTML page.
     pub fn add_words(&mut self, count: u64) {
          self.total_word_count += count;
     }
}
*/

/*
The lowercased extension of the last part of the path, e.g. `/img/Photo.JPG` -> `jpg`.
A URL without one (`/api/`, `/docs/intro`) counts as `html`.
*/
pub fn extension_of(url: &Url) -> String {
     let last_segment = url.path().rsplit('/').next().unwrap_or("");

     match last_segment.rsplit_once('.') {
          Some((_, ext)) if !ext.is_empty() => ext.to_lowercase(),
          _ => "html".to_string(),
     }
}

impl fmt::Display for WebStats {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        writeln!(
            f,
            "{} {}   {} {}   {} {}",
            "files:".dimmed(),
            self.num_files.to_string().bold(),
            "extensions:".dimmed(),
            self.num_extensions.to_string().bold(),
            "words:".dimmed(),
            self.total_word_count.to_string().bold(),
        )?;

        // Most common extensions first; ties in alphabetical order.
        let mut exts: Vec<(&String, &usize)> = self.extension_counts.iter().collect();
        exts.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));

        for (ext, count) in exts {
            write!(f, "  {} {}", ext.cyan(), count.to_string().bold())?;
        }
        Ok(())
    }
}
