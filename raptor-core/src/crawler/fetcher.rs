use anyhow::{Context, Result};
use reqwest::header::{HeaderMap, HeaderValue, USER_AGENT};
use reqwest::redirect::Policy;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tracing::{debug, warn};

#[derive(Debug, Clone)]
pub struct Fetcher {
    client: reqwest::Client,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchResult {
    pub url: String,
    pub status: u16,
    pub body: String,
    pub content_type: Option<String>,
    pub response_time_ms: u64,
    pub redirect_location: Option<String>,
    pub headers: Vec<(String, String)>,
}

impl Fetcher {
    pub fn new(user_agent: &str, timeout_seconds: u64) -> Self {
        let client = reqwest::Client::builder()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(timeout_seconds))
            .default_headers({
                let mut headers = HeaderMap::new();
                if let Ok(val) = HeaderValue::from_str(user_agent) {
                    headers.insert(USER_AGENT, val);
                }
                headers
            })
            .build()
            .expect("Failed to build HTTP client");

        Self { client }
    }

    pub async fn fetch(&self, url: &str) -> Result<FetchResult> {
        let start = Instant::now();

        let response = self
            .client
            .get(url)
            .send()
            .await
            .with_context(|| format!("Failed to fetch {}", url))?;

        let elapsed = start.elapsed().as_millis() as u64;
        let status = response.status().as_u16();

        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .map(String::from);

        let redirect_location = response
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .map(String::from);

        let headers: Vec<(String, String)> = response
            .headers()
            .iter()
            .filter_map(|(k, v)| v.to_str().ok().map(|val| (k.to_string(), val.to_string())))
            .collect();

        let body = response
            .text()
            .await
            .with_context(|| format!("Failed to read body from {}", url))?;

        debug!("Fetched {} — {} in {}ms", url, status, elapsed);

        Ok(FetchResult {
            url: url.to_string(),
            status,
            body,
            content_type,
            response_time_ms: elapsed,
            redirect_location,
            headers,
        })
    }

    /// Fetch with exponential backoff retry for 429 and 503 responses.
    pub async fn fetch_with_retry(&self, url: &str, max_retries: u32) -> Result<FetchResult> {
        let mut delay_ms = 1000u64;

        for attempt in 0..=max_retries {
            let result = self.fetch(url).await?;

            if (result.status == 429 || result.status == 503) && attempt < max_retries {
                warn!(
                    "Got {} for {}, retrying in {}ms (attempt {}/{})",
                    result.status,
                    url,
                    delay_ms,
                    attempt + 1,
                    max_retries
                );
                tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
                delay_ms *= 2;
                continue;
            }

            return Ok(result);
        }

        self.fetch(url).await
    }

    /// Fetch a URL following redirects manually, recording the full chain.
    /// Caps at max_hops to prevent infinite loops.
    pub async fn fetch_with_redirects(
        &self,
        url: &str,
        max_hops: u32,
    ) -> Result<(FetchResult, Vec<crate::models::page::RedirectHop>)> {
        let mut chain = Vec::new();
        let mut current_url = url.to_string();

        for _ in 0..max_hops {
            let result = self.fetch_with_retry(&current_url, 2).await?;

            if result.status >= 300 && result.status < 400 {
                if let Some(ref location) = result.redirect_location {
                    chain.push(crate::models::page::RedirectHop {
                        status: result.status,
                        url: current_url.clone(),
                    });

                    // Resolve relative redirect URLs
                    let base = url::Url::parse(&current_url)
                        .with_context(|| format!("Invalid URL: {}", current_url))?;
                    current_url = base
                        .join(location)
                        .with_context(|| format!("Invalid redirect location: {}", location))?
                        .to_string();

                    debug!("Following redirect {} -> {}", result.url, current_url);
                    continue;
                }
            }

            return Ok((result, if chain.is_empty() { Vec::new() } else { chain }));
        }

        warn!("Max redirect hops ({}) reached for {}", max_hops, url);
        let final_result = self.fetch_with_retry(&current_url, 2).await?;
        Ok((final_result, chain))
    }
}
