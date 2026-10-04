use scraper::{Html, Selector};
use url::Url;

pub fn extract_links(html: &str, page_url: &Url) -> Vec<Url> {
    let document = Html::parse_document(html);
    let selector = Selector::parse("a[href]").unwrap();

     document.select(&selector)
     .filter_map(|element| element.value().attr("href"))
     .filter_map(|href| page_url.join(href).ok())
     .map(|mut url| {
          url.set_fragment(None);
          url
     }).collect()
}
