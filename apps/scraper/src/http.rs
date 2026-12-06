use anyhow::Context;
use reqwest::header::{HeaderMap, HeaderValue, USER_AGENT};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const USER_AGENT_STR: &str = "gunpla-platform-crawler/0.1 (personal project)";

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

    async fn execute<F, Fut>(&self, f: F) -> anyhow::Result<reqwest::Response>
    where
        F: Fn() -> Fut,
        Fut: std::future::Future<Output = Result<reqwest::Response, reqwest::Error>>,
    {
        const BACKOFFS: [Duration; 3] = [
            Duration::from_secs(1),
            Duration::from_secs(2),
            Duration::from_secs(4),
        ];

        let mut last_err = None;
        for (attempt, backoff) in BACKOFFS.iter().enumerate() {
            self.throttle().await;
            match f().await {
                Ok(resp) => return Ok(resp),
                Err(e) => {
                    last_err = Some(e);
                    if attempt + 1 < BACKOFFS.len() {
                        tokio::time::sleep(*backoff).await;
                    }
                }
            }
        }
        Err(last_err.unwrap()).context("http request failed after retries")
    }

    pub async fn get_text(&self, url: &str) -> anyhow::Result<String> {
        let resp = self
            .execute(|| self.client.get(url).send())
            .await?
            .error_for_status()
            .context(format!("GET {url}"))?;
        resp.text().await.context("read response body")
    }

    pub async fn get_bytes(&self, url: &str) -> anyhow::Result<Option<Vec<u8>>> {
        let resp = self.execute(|| self.client.get(url).send()).await?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let resp = resp.error_for_status().context(format!("GET {url}"))?;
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