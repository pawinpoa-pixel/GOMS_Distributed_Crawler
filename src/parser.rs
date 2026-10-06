use scraper::{Html, Selector};
use url::Url;

pub struct ParsedPage {
    pub links: Vec<Url>,
    pub word_count: u64,
}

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
     let selector = Selector::parse("a[href]").unwrap();

     document.select(&selector)
     .filter_map(|element| element.value().attr("href"))
     .filter_map(|href| page_url.join(href).ok())
     .map(|mut url| {
          url.set_fragment(None);
          url
     })
     .collect()
}

fn count_words(document: &Html) -> u64 {
     document
     .root_element()
     .text()
     .flat_map(|text| text.split_whitespace())
     .filter(|word| is_word(word))
     .count() as u64
}

fn is_word(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic())
}
