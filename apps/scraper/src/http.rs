use anyhow::{bail, Context};
use reqwest::header::{HeaderMap, HeaderValue, USER_AGENT};
use reqwest::StatusCode;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const USER_AGENT_STR: &str = "gunpla-platform-crawler/0.1 (personal project)";
const MAX_ATTEMPTS: usize = 4;
const BACKOFFS: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
];

pub struct Fetcher {
    client: reqwest::Client,
    min_interval: Duration,
    last_request: Mutex<Option<Instant>>,
}

impl Fetcher {
    pub fn new(min_interval: Duration) -> Self {
        let mut headers = HeaderMap::new();
        headers.insert(
            USER_AGENT,
            HeaderValue::from_static(USER_AGENT_STR),
        );
        let client = reqwest::Client::builder()
            .default_headers(headers)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(60))
            .build()
            .expect("build http client");

        Self {
            client,
            min_interval,
            last_request: Mutex::new(None),
        }
    }

    async fn throttle(&self) {
        let mut guard = self.last_request.lock().await;
        if let Some(last) = *guard {
            let elapsed = last.elapsed();
            if elapsed < self.min_interval {
                tokio::time::sleep(self.min_interval - elapsed).await;
            }
        }
        *guard = Some(Instant::now());
    }

    fn should_retry_status(status: StatusCode) -> bool {
        status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
    }

    async fn send_get(&self, url: &str) -> anyhow::Result<reqwest::Response> {
        let mut last_err = None;
        for attempt in 0..MAX_ATTEMPTS {
            if attempt > 0 {
                tokio::time::sleep(BACKOFFS[attempt - 1]).await;
            }
            self.throttle().await;
            let resp = match self.client.get(url).send().await {
                Ok(r) => r,
                Err(e) => {
                    last_err = Some(anyhow::Error::from(e));
                    continue;
                }
            };

            if resp.status().is_redirection() {
                bail!("redirect not followed for GET {url}: {}", resp.status());
            }

            if Self::should_retry_status(resp.status()) && attempt + 1 < MAX_ATTEMPTS {
                continue;
            }

            return Ok(resp);
        }
        Err(last_err.unwrap_or_else(|| anyhow::anyhow!("http request failed")))
            .context("http request failed after retries")
    }

    pub async fn get_text(&self, url: &str) -> anyhow::Result<String> {
        let resp = self.send_get(url).await?;
        let resp = resp
            .error_for_status()
            .context(format!("GET {url}"))?;
        resp.text().await.context("read response body")
    }

    pub async fn get_bytes(&self, url: &str) -> anyhow::Result<Option<Vec<u8>>> {
        let resp = self.send_get(url).await?;
        if resp.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let resp = resp
            .error_for_status()
            .context(format!("GET {url}"))?;
        let bytes = resp.bytes().await.context("read response bytes")?;
        Ok(Some(bytes.to_vec()))
    }
}

impl crate::crawl::PageSource for Fetcher {
    async fn index(&self, page: u32) -> anyhow::Result<String> {
        let url = format!("https://manual.bandai-hobby.net/?page={page}");
        self.get_text(&url).await
    }

    async fn detail(&self, id: i64) -> anyhow::Result<String> {
        let url = format!("https://manual.bandai-hobby.net/menus/detail/{id}");
        self.get_text(&url).await
    }
}