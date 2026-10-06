use reqwest::Client;
use reqwest::header::CONTENT_TYPE;
use url::Url;

pub enum Page {
     // An HTML page, with its body so we can look for links.
     Html(String),
     // Anything else (image, zip, PDF, ...). We only need to know it exists.
     Other,
}

#[derive(Clone)]
pub struct Fetcher {
     client: Client,
}

impl Fetcher {
     pub fn new() -> Self {
          Self {
               client: Client::new(),
          }
     }

     // Fetches `url`. Broken links (4xx/5xx) and network failures are errors.
     pub async fn fetch(&self, url: &Url) -> Result<Page, reqwest::Error> {
          let response = self
          .client
          .get(url.clone())
          .send()
          .await?
          .error_for_status()?;

          let is_html = response
          .headers()
          .get(CONTENT_TYPE)
          .and_then(|value| value.to_str().ok())
          .is_some_and(|value| value.starts_with("text/html"));

          if is_html {
               Ok(Page::Html(response.text().await?))
          } else {
               // Don't read the body: we don't need to download a whole zip.
               Ok(Page::Other)
          }
     }
}
