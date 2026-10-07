use std::time::Duration;

use reqwest::header::{CONTENT_TYPE, LOCATION};
use reqwest::redirect::Policy;
use reqwest::{Client, Response};
use url::Url;

pub enum Page {
     // An HTML page, with its body so we can look for links.
     Html(String),
     /* 
     The URL redirects elsewhere. It isn't a file itself; 
     the crawler treats the target like any other link it found.
     */
     Redirect(Url),
     // Anything else (image, zip, PDF, ...). We only need to know it exists.
     Other,

}

const NOT_HTML: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "svg", "ico", "webp", "css", "js", "pdf", "zip", "gz", "tar",
    "jar", "mp3", "mp4", "woff", "woff2", "ttf",
];

#[derive(Clone)]
pub struct Fetcher {
     client: Client,
}

impl Fetcher {
     pub fn new() -> Self {
          let client = Client::builder()
          .user_agent("goms-crawler") // some servers refuse requests without one
          .timeout(Duration::from_secs(30)) // a stuck server must not stall the crawl
          .redirect(Policy::none()) // we hand redirects back as `Page::Redirect`
          .build()
          .expect("failed to build the HTTP client");

          Self { client }
     }

     // Fetches `url`. Broken links (4xx/5xx) and network failures are errors.
     pub async fn fetch(&self, url: &Url) -> Result<Page, reqwest::Error> {
          /* 
          For a likely image, zip, ... a HEAD request tells us it exists
          without downloading it. If HEAD gives no clear answer (an error,
          or it's HTML after all), we fall back to a normal GET.
          */
          if looks_like_a_file(url) {
               let response = self.client.head(url.clone()).send().await?;
               if let Some(target) = redirect_target(url, &response) {
                    return Ok(Page::Redirect(target));
               }
               if response.status().is_success() && !is_html(&response) {
                    return Ok(Page::Other);
               }
          }

          let response = self.client.get(url.clone()).send().await?;
          if let Some(target) = redirect_target(url, &response) {
               return Ok(Page::Redirect(target));
          }
          let response = response.error_for_status()?;

          if is_html(&response) {
               Ok(Page::Html(response.text().await?))
          } else {
               // Don't read the body: we don't need to download a whole zip.
               Ok(Page::Other)
          }
     }
}

fn is_html(response: &Response) -> bool {
     response
     .headers()
     .get(CONTENT_TYPE)
     .and_then(|value| value.to_str().ok())
     .map(|value| value.to_ascii_lowercase())
     .is_some_and(|value| {
          value.starts_with("text/html") || value.starts_with("application/xhtml+xml")
     })
}

// Where a 3xx response points to (without its #fragment), if it is one.
fn redirect_target(url: &Url, response: &Response) -> Option<Url> {
     if !response.status().is_redirection() {
          return None;
     }

     let location = response.headers().get(LOCATION)?.to_str().ok()?;
     let mut target = url.join(location).ok()?;
     target.set_fragment(None);
     Some(target)
}

fn looks_like_a_file(url: &Url) -> bool {
     url.path()
     .rsplit_once('.')
     .is_some_and(|(_, ext)| NOT_HTML.contains(&ext.to_ascii_lowercase().as_str()))
}
