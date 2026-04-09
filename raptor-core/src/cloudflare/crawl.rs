use crate::cloudflare::render::render_page;
use crate::cloudflare::{CloudflareClient, CloudflareError};
use crate::models::config::CrawlConfig;
use crate::models::page::{PageData, SecurityHeaders};
use crate::models::CrawlEvent;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use tokio::sync::{mpsc, Semaphore};
use tracing::{info, warn};
use url::Url;

// ---------------------------------------------------------------------------
// Request types
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
struct CrawlSubmitRequest {
    url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    limit: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    depth: Option<u32>,
    formats: Vec<String>,
    render: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    options: Option<CrawlOptions>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CrawlOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    include_subdomains: Option<bool>,
}

// ---------------------------------------------------------------------------
// Response types
// ---------------------------------------------------------------------------

/// Status of a crawl job as reported by the CF /crawl API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrawlJobStatus {
    Queued,
    Running,
    Completed,
    Errored,
    CancelledDueToTimeout,
    CancelledDueToLimits,
    CancelledByUser,
}

/// Status of an individual crawl record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CrawlRecordStatus {
    Queued,
    Completed,
    Errored,
    Disallowed,
    Skipped,
    Cancelled,
}

/// A single page record returned inside a poll response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrawlRecord {
    pub url: String,
    pub status: CrawlRecordStatus,
    pub html: Option<String>,
    /// HTTP status code from metadata.status, if present.
    #[serde(default)]
    pub metadata_status: Option<u16>,
}

/// The parsed result of polling a crawl job.
#[derive(Debug, Clone)]
pub struct CrawlPollResult {
    pub id: String,
    pub status: CrawlJobStatus,
    pub browser_seconds_used: f64,
    pub total: u32,
    pub finished: u32,
    pub records: Vec<CrawlRecord>,
    pub cursor: Option<String>,
}

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

/// Parse a job status string from the CF API into a `CrawlJobStatus`.
fn parse_job_status(s: &str) -> Result<CrawlJobStatus, CloudflareError> {
    match s {
        "queued" => Ok(CrawlJobStatus::Queued),
        "running" => Ok(CrawlJobStatus::Running),
        "completed" => Ok(CrawlJobStatus::Completed),
        "errored" => Ok(CrawlJobStatus::Errored),
        "cancelled_due_to_timeout" => Ok(CrawlJobStatus::CancelledDueToTimeout),
        "cancelled_due_to_limits" => Ok(CrawlJobStatus::CancelledDueToLimits),
        "cancelled_by_user" => Ok(CrawlJobStatus::CancelledByUser),
        other => Err(CloudflareError::ApiError(format!(
            "unknown job status: {other}"
        ))),
    }
}

/// Parse the JSON body from a CF /crawl poll response into a `CrawlPollResult`.
pub fn parse_crawl_response(json_str: &str) -> Result<CrawlPollResult, CloudflareError> {
    let val: serde_json::Value =
        serde_json::from_str(json_str).map_err(|e| CloudflareError::ApiError(e.to_string()))?;

    let result = &val["result"];

    let id = result["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();

    let status_str = result["status"]
        .as_str()
        .unwrap_or("queued");
    let status = parse_job_status(status_str)?;

    let browser_seconds_used = result["browserSecondsUsed"].as_f64().unwrap_or(0.0);
    let total = result["total"].as_u64().unwrap_or(0) as u32;
    let finished = result["finished"].as_u64().unwrap_or(0) as u32;
    // Cursor may be a string or a number depending on the CF API version.
    let cursor = result["cursor"]
        .as_str()
        .map(String::from)
        .or_else(|| {
            result["cursor"]
                .as_u64()
                .map(|n| n.to_string())
        });

    // Parse records array
    let records = if let Some(arr) = result["records"].as_array() {
        arr.iter()
            .map(|r| {
                let url = r["url"].as_str().unwrap_or_default().to_string();
                let rec_status: CrawlRecordStatus =
                    serde_json::from_value(r["status"].clone()).unwrap_or(CrawlRecordStatus::Queued);
                let html = r["html"].as_str().map(String::from);
                let metadata_status = r["metadata"]["status"].as_u64().map(|v| v as u16);

                CrawlRecord {
                    url,
                    status: rec_status,
                    html,
                    metadata_status,
                }
            })
            .collect()
    } else {
        Vec::new()
    };

    Ok(CrawlPollResult {
        id,
        status,
        browser_seconds_used,
        total,
        finished,
        records,
        cursor,
    })
}

// ---------------------------------------------------------------------------
// PageData conversion
// ---------------------------------------------------------------------------

/// Convert a completed CF crawl record into a `PageData` by running the HTML
/// through the existing parser. Returns `None` for non-completed records or
/// records without HTML.
pub fn record_to_page_data(record: &CrawlRecord) -> Option<PageData> {
    if record.status != CrawlRecordStatus::Completed {
        return None;
    }
    let html = record.html.as_deref()?;
    let mut page = crate::crawler::parser::parse_html(html, &record.url);
    page.status = record.metadata_status.unwrap_or(200);
    page.content_type = Some("text/html".to_string());
    page.response_time_ms = 0;
    Some(page)
}

// ---------------------------------------------------------------------------
// Job submission
// ---------------------------------------------------------------------------

/// Submit a new crawl job to the CF /crawl endpoint.
/// Returns the job ID on success.
pub async fn submit_crawl(
    client: &CloudflareClient,
    seed_url: &str,
    max_pages: u32,
    max_depth: u32,
    follow_subdomains: bool,
) -> Result<String, CloudflareError> {
    let url = format!("{}/crawl", client.base_url());

    let body = CrawlSubmitRequest {
        url: seed_url.to_string(),
        limit: Some(max_pages),
        depth: Some(max_depth),
        formats: vec!["html".to_string()],
        render: true,
        options: Some(CrawlOptions {
            include_subdomains: Some(follow_subdomains),
        }),
    };

    let resp = client
        .http()
        .post(&url)
        .json(&body)
        .send()
        .await?;

    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(CloudflareError::AuthFailed);
    }
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(CloudflareError::FreeTierExhausted);
    }
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        return Err(CloudflareError::ApiError(format!(
            "submit_crawl failed ({}): {}",
            status, text
        )));
    }

    let text = resp.text().await?;
    let val: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| CloudflareError::ApiError(e.to_string()))?;

    let job_id = val["result"]
        .as_str()
        .ok_or_else(|| CloudflareError::ApiError("missing result (job id) in response".into()))?
        .to_string();

    Ok(job_id)
}

// ---------------------------------------------------------------------------
// Polling
// ---------------------------------------------------------------------------

/// Poll the status of a crawl job. Optionally pass a cursor for pagination
/// and extra query parameters (e.g. `status=completed`, `limit=100`).
pub async fn poll_crawl(
    client: &CloudflareClient,
    job_id: &str,
    cursor: Option<&str>,
    extra_params: &[(&str, &str)],
) -> Result<CrawlPollResult, CloudflareError> {
    let mut poll_url = Url::parse(&format!("{}/crawl/{}", client.base_url(), job_id))
        .map_err(|e| CloudflareError::ApiError(e.to_string()))?;
    if let Some(c) = cursor {
        poll_url.query_pairs_mut().append_pair("cursor", c);
    }
    for (key, value) in extra_params {
        poll_url.query_pairs_mut().append_pair(key, value);
    }

    let resp = client.http().get(poll_url).send().await?;

    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(CloudflareError::AuthFailed);
    }
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        // Will be retried by caller with backoff
        return Err(CloudflareError::RateLimited);
    }
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        return Err(CloudflareError::ApiError(format!(
            "poll_crawl failed ({}): {}",
            status, text
        )));
    }

    let text = resp.text().await?;
    parse_crawl_response(&text)
}

// ---------------------------------------------------------------------------
// Full crawl orchestrator
// ---------------------------------------------------------------------------

/// Run a hybrid CF crawl: use the local crawler for URL discovery, then render
/// each discovered page individually via the CF `/content` endpoint.
///
/// Returns `(pages, browser_seconds, pages_crawled, pages_errored,
/// pages_skipped_robots)`.
///
/// Two-phase approach:
/// - Phase 1 (discover): Run the local `crawl()` to discover all reachable URLs.
///   Forward `QueueUpdate` events so the CLI can show discovery progress.
/// - Phase 2 (render): For each discovered URL whose host matches the seed,
///   call `render_page()` to get JS-rendered HTML, then parse into `PageData`.
pub async fn run_cf_crawl(
    client: &CloudflareClient,
    seed_url: &str,
    max_pages: u32,
    max_depth: u32,
    follow_subdomains: bool,
    event_tx: Option<mpsc::UnboundedSender<CrawlEvent>>,
) -> Result<(Vec<PageData>, f64, u32, u32, u32), CloudflareError> {
    info!("Starting hybrid CF crawl: local discovery + CF rendering");

    // Phase 1: Local crawl for URL discovery
    let config = CrawlConfig {
        seed_url: seed_url.to_string(),
        max_pages,
        max_depth,
        follow_subdomains,
        concurrency: 3,
        delay_ms: 250,
        ..CrawlConfig::default()
    };

    let (local_tx, mut local_rx) = tokio::sync::mpsc::channel::<CrawlEvent>(256);

    // Forward discovery progress to caller
    let event_tx_clone = event_tx.clone();
    let forward_handle = tokio::spawn(async move {
        while let Some(event) = local_rx.recv().await {
            if let Some(tx) = &event_tx_clone {
                // Forward QueueUpdate events during discovery phase
                if matches!(&event, CrawlEvent::QueueUpdate { .. }) {
                    let _ = tx.send(event);
                }
            }
        }
    });

    let crawl_handle = tokio::spawn(async move {
        crate::crawler::crawl(config, local_tx).await
    });

    let local_result = crawl_handle.await
        .map_err(|e| CloudflareError::ApiError(format!("Local crawl failed: {}", e)))?
        .map_err(|e| CloudflareError::ApiError(format!("Local crawl failed: {}", e)))?;

    // Wait for event forwarding to finish
    let _ = forward_handle.await;

    // Extract URLs, filter to same host as seed
    let seed_host = Url::parse(seed_url)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_default();

    let urls: Vec<String> = local_result.pages
        .iter()
        .filter(|p| p.status >= 200 && p.status < 400)
        .filter(|p| {
            // Only keep URLs matching the seed host exactly
            Url::parse(&p.url)
                .ok()
                .and_then(|u| u.host_str().map(String::from))
                .map(|h| h == seed_host)
                .unwrap_or(false)
        })
        .map(|p| p.url.clone())
        .collect();

    let total_urls = urls.len() as u32;
    info!("Local discovery found {} URLs, rendering via CF", total_urls);

    // Phase 2: Render each URL via CF /content
    let semaphore = Arc::new(Semaphore::new(3));
    let pages: Arc<tokio::sync::Mutex<Vec<PageData>>> = Arc::new(tokio::sync::Mutex::new(Vec::new()));
    let rendered_count = Arc::new(AtomicU32::new(0));
    let errored_count = Arc::new(AtomicU32::new(0));

    // Emit a QueueUpdate so the CLI knows the total for phase 2
    if let Some(tx) = &event_tx {
        let _ = tx.send(CrawlEvent::QueueUpdate {
            crawled: 0,
            queued: total_urls as usize,
            estimated_total: total_urls as usize,
        });
    }

    let mut handles = Vec::new();

    for url in urls {
        let client = client.clone();
        let semaphore = semaphore.clone();
        let pages = pages.clone();
        let rendered_count = rendered_count.clone();
        let errored_count = errored_count.clone();
        let event_tx = event_tx.clone();

        let handle = tokio::spawn(async move {
            let _permit = semaphore.acquire().await.unwrap();

            match render_page(&client, &url, None, Some(30000)).await {
                Ok(html) => {
                    let mut page = crate::crawler::parser::parse_html(&html, &url);
                    page.status = 200;
                    page.content_type = Some("text/html".to_string());
                    crate::crawler::compute_url_metadata(&mut page);
                    page.is_https = url.starts_with("https://");

                    rendered_count.fetch_add(1, Ordering::Relaxed);

                    if let Some(tx) = &event_tx {
                        let _ = tx.send(CrawlEvent::PageCrawled {
                            url: page.url.clone(),
                            status: page.status,
                            response_time_ms: 0,
                        });
                    }

                    pages.lock().await.push(page);
                }
                Err(e) => {
                    warn!("Failed to render {}: {}", url, e);
                    errored_count.fetch_add(1, Ordering::Relaxed);
                    if let Some(tx) = &event_tx {
                        let _ = tx.send(CrawlEvent::PageError {
                            url,
                            error: e.to_string(),
                        });
                    }
                }
            }
        });
        handles.push(handle);
    }

    // Wait for all rendering to complete
    for handle in handles {
        let _ = handle.await;
    }

    let final_pages = Arc::try_unwrap(pages)
        .expect("all tasks finished")
        .into_inner();
    let pages_crawled = rendered_count.load(Ordering::Relaxed);
    let pages_errored = errored_count.load(Ordering::Relaxed);

    info!("Hybrid CF crawl complete: {} rendered, {} errored", pages_crawled, pages_errored);

    Ok((final_pages, 0.0, pages_crawled, pages_errored, 0))
}

// ---------------------------------------------------------------------------
// Header request helpers — fetch security headers for CF-crawled pages
// ---------------------------------------------------------------------------

/// Merge response headers (from a HEAD/GET fetch) into an existing `PageData`.
///
/// Sets `response_time_ms` and parses security-related headers into
/// `page.security_headers`. Also extracts `x-robots-tag`.
pub fn merge_head_response(page: &mut PageData, headers: &[(String, String)], response_time_ms: u64) {
    page.response_time_ms = response_time_ms;

    let mut sh = SecurityHeaders::default();

    for (name, value) in headers {
        match name.to_ascii_lowercase().as_str() {
            "strict-transport-security" => sh.has_hsts = true,
            "content-security-policy" => sh.has_csp = true,
            "x-content-type-options" => sh.has_x_content_type_options = true,
            "x-frame-options" => sh.has_x_frame_options = true,
            "referrer-policy" => {
                sh.has_referrer_policy = true;
                sh.referrer_policy_value = Some(value.clone());
            }
            "x-robots-tag" => {
                page.x_robots_tag = Some(value.clone());
            }
            _ => {}
        }
    }

    page.security_headers = sh;
}

/// Fetch security headers for all pages using GET requests.
/// We use GET instead of HEAD because some servers return different/fewer
/// headers for HEAD requests. The response body is discarded.
pub async fn run_header_requests(
    pages: &mut [PageData],
    user_agent: &str,
    timeout_seconds: u64,
    concurrency: u32,
) {
    use crate::crawler::fetcher::Fetcher;

    let fetcher = Arc::new(Fetcher::new(user_agent, timeout_seconds));
    let semaphore = Arc::new(Semaphore::new(concurrency as usize));

    // Collect URLs so we can spawn tasks without borrowing `pages`.
    let urls: Vec<String> = pages.iter().map(|p| p.url.clone()).collect();

    let mut handles = Vec::with_capacity(urls.len());

    for url in urls {
        let fetcher = Arc::clone(&fetcher);
        let sem = Arc::clone(&semaphore);
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire().await.expect("semaphore closed");
            match fetcher.fetch(&url).await {
                Ok(result) => Some((url, result.headers, result.response_time_ms)),
                Err(e) => {
                    warn!("Header request failed for {}: {}", url, e);
                    None
                }
            }
        }));
    }

    // Collect results and merge back.
    let mut results: Vec<Option<(String, Vec<(String, String)>, u64)>> =
        Vec::with_capacity(handles.len());
    for handle in handles {
        results.push(handle.await.ok().flatten());
    }

    for (page, result) in pages.iter_mut().zip(results.into_iter()) {
        if let Some((_url, headers, response_time_ms)) = result {
            merge_head_response(page, &headers, response_time_ms);
        }
    }
}
