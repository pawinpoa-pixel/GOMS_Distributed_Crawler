use std::sync::LazyLock;

use scraper::{Html, Selector};
use url::Url;

// Selects any element with an href or src attribute, used to extract links from the page.
static LINKS: LazyLock<Selector> = LazyLock::new(|| Selector::parse("[href], [src]").unwrap());

pub struct ParsedPage {
    pub links: Vec<Url>,
    pub word_count: u64,
}

const NOT_WORDS: [&str; 3] = ["script", "style", "noscript"];

// Parses the page once and pulls out both the links and the word count.
pub fn parse(html: &str, page_url: &Url) -> ParsedPage {
     let document = Html::parse_document(html);

     ParsedPage {
          links: extract_links(&document, page_url),
          word_count: count_words(&document),
     }
}

// Returns every link (`<a href="...">`) on the page, as vector of URLs
fn extract_links(document: &Html, page_url: &Url) -> Vec<Url> {
    document
        .select(&LINKS)
        .filter_map(|element| element.value().attr("href").or(element.value().attr("src")))
        .filter_map(|href| page_url.join(href).ok())
        .map(|mut url| {
            url.set_fragment(None);
            url
        })
        .collect()
}

fn count_words(document: &Html) -> u64 {
     document
     .tree
     .nodes()
     .filter(|node| {
          let parent = node.parent().and_then(|parent| parent.value().as_element());
          !parent.is_some_and(|element| NOT_WORDS.contains(&element.name()))
     })
     .filter_map(|node| node.value().as_text())
     .flat_map(|text| text.split_whitespace())
     .filter(|word| is_word(word))
     .count() as u64
}

fn is_word(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic())
}
