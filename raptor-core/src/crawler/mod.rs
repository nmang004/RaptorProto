pub mod fetcher;
pub mod parser;
pub mod queue;
pub mod robots;
pub mod sitemaps;
pub mod url_utils;

use crate::models::config::CrawlConfig;
use crate::models::crawl_result::{
    CrawlIssues, CrawlMetadata, CrawlResult, CrawlSummary, ExportSettings,
};
use crate::models::page::{PageData, SecurityHeaders};
use crate::models::CrawlEvent;
use anyhow::{Context, Result};
use dashmap::DashMap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use tokio::sync::{mpsc, Semaphore};
use tracing::{debug, info, warn};
use url::Url;

use self::fetcher::Fetcher;
use self::queue::CrawlQueue;
use self::robots::RobotsChecker;
use self::url_utils::{is_crawlable_url, is_same_domain, normalize_url};

pub async fn crawl(config: CrawlConfig, event_tx: mpsc::Sender<CrawlEvent>) -> Result<CrawlResult> {
    let start_time = std::time::Instant::now();

    // Parse and normalize the seed URL
    let seed_url = normalize_url(&config.seed_url)
        .with_context(|| format!("Invalid seed URL: {}", config.seed_url))?;
    let seed_parsed = Url::parse(&seed_url)?;
    let domain = seed_parsed
        .host_str()
        .context("Seed URL has no host")?
        .to_string();

    // Send Started event
    let _ = event_tx
        .send(CrawlEvent::Started {
            domain: domain.clone(),
            settings: config.clone(),
        })
        .await;

    // Fetch robots.txt
    let robots = if !config.ignore_robots {
        match RobotsChecker::fetch(&domain, &config.user_agent).await {
            Ok(checker) => {
                let _ = event_tx
                    .send(CrawlEvent::RobotsFetched {
                        rules_count: checker.rules_count(),
                        crawl_delay: checker.crawl_delay(),
                    })
                    .await;
                Some(Arc::new(checker))
            }
            Err(e) => {
                warn!("Failed to fetch robots.txt: {}", e);
                let _ = event_tx
                    .send(CrawlEvent::RobotsFetched {
                        rules_count: 0,
                        crawl_delay: None,
                    })
                    .await;
                None
            }
        }
    } else {
        let _ = event_tx
            .send(CrawlEvent::RobotsFetched {
                rules_count: 0,
                crawl_delay: None,
            })
            .await;
        None
    };

    // Determine effective delay (respect robots.txt crawl-delay if higher)
    let effective_delay_ms = if let Some(ref r) = robots {
        if let Some(crawl_delay) = r.crawl_delay() {
            std::cmp::max(config.delay_ms, crawl_delay * 1000)
        } else {
            config.delay_ms
        }
    } else {
        config.delay_ms
    };

    // Shared state
    let visited: Arc<DashMap<String, ()>> = Arc::new(DashMap::new());
    let pages: Arc<tokio::sync::Mutex<Vec<PageData>>> =
        Arc::new(tokio::sync::Mutex::new(Vec::new()));
    let crawl_queue = Arc::new(CrawlQueue::new());
    let semaphore = Arc::new(Semaphore::new(config.concurrency as usize));
    let pages_crawled = Arc::new(AtomicU32::new(0));
    let pages_errored = Arc::new(AtomicU32::new(0));
    let pages_skipped_robots = Arc::new(AtomicU32::new(0));

    let fetcher = Arc::new(Fetcher::new(&config.user_agent, config.timeout_seconds));

    // Enqueue seed URL
    visited.insert(seed_url.clone(), ());
    crawl_queue.push(seed_url.clone(), 0).await;

    // Track active tasks
    let active_tasks = Arc::new(AtomicU32::new(0));

    loop {
        // Check if we've hit max pages
        if pages_crawled.load(Ordering::Relaxed) >= config.max_pages {
            debug!("Max pages ({}) reached, stopping", config.max_pages);
            break;
        }

        // Try to get next URL from queue
        if let Some(entry) = crawl_queue.pop().await {
            // Check depth limit
            if entry.depth > config.max_depth {
                debug!(
                    "Skipping {} — exceeds max depth {}",
                    entry.url, config.max_depth
                );
                continue;
            }

            // Check robots.txt
            if let Some(ref robots) = robots {
                let path = Url::parse(&entry.url)
                    .map(|u| u.path().to_string())
                    .unwrap_or_default();
                if !robots.is_allowed(&path) {
                    debug!("Skipping {} — disallowed by robots.txt", entry.url);
                    pages_skipped_robots.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
            }

            // Check max pages again before spawning
            if pages_crawled.load(Ordering::Relaxed) >= config.max_pages {
                break;
            }

            // Acquire semaphore permit
            let permit = semaphore.clone().acquire_owned().await?;
            active_tasks.fetch_add(1, Ordering::Relaxed);

            // Clone all shared state for the task
            let fetcher = fetcher.clone();
            let visited = visited.clone();
            let pages = pages.clone();
            let crawl_queue = crawl_queue.clone();
            let event_tx = event_tx.clone();
            let pages_crawled = pages_crawled.clone();
            let pages_errored = pages_errored.clone();
            let seed_url = seed_url.clone();
            let active_tasks = active_tasks.clone();
            let max_pages = config.max_pages;
            let max_depth = config.max_depth;
            let follow_subdomains = config.follow_subdomains;
            let delay_ms = effective_delay_ms;
            let entry_url = entry.url.clone();
            let entry_depth = entry.depth;

            tokio::spawn(async move {
                // Respect delay
                if delay_ms > 0 {
                    tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
                }

                // Fetch the page with redirect following
                match fetcher.fetch_with_redirects(&entry_url, 5).await {
                    Ok((fetch_result, redirect_chain)) => {
                        let status = fetch_result.status;
                        let response_time_ms = fetch_result.response_time_ms;

                        let _ = event_tx
                            .send(CrawlEvent::PageCrawled {
                                url: entry_url.clone(),
                                status,
                                response_time_ms,
                            })
                            .await;

                        // Only parse HTML content
                        let is_html = fetch_result
                            .content_type
                            .as_ref()
                            .map(|ct| ct.contains("text/html"))
                            .unwrap_or(false);

                        let mut page_data = if is_html && (200..400).contains(&status) {
                            let mut page = parser::parse_html(&fetch_result.body, &entry_url);
                            page.status = status;
                            page.response_time_ms = response_time_ms;
                            page.content_type = fetch_result.content_type.clone();
                            page.depth = entry_depth;
                            page.redirect_chain = if redirect_chain.is_empty() {
                                None
                            } else {
                                Some(redirect_chain)
                            };
                            page
                        } else {
                            // Non-HTML or error page — minimal data
                            PageData {
                                url: entry_url.clone(),
                                status,
                                redirect_chain: if redirect_chain.is_empty() {
                                    None
                                } else {
                                    Some(redirect_chain)
                                },
                                response_time_ms,
                                content_type: fetch_result.content_type.clone(),
                                depth: entry_depth,
                                title: None,
                                meta_description: None,
                                meta_robots: None,
                                canonical: None,
                                h1: Vec::new(),
                                headings: Vec::new(),
                                word_count: 0,
                                body_text: String::new(),
                                internal_links: Vec::new(),
                                external_links: Vec::new(),
                                images: Vec::new(),
                                schema_types: Vec::new(),
                                og_tags: HashMap::new(),
                                content_hash: String::new(),
                                is_https: false,
                                security_headers: SecurityHeaders::default(),
                                mixed_content: Vec::new(),
                                insecure_forms: Vec::new(),
                                url_length: 0,
                                has_parameters: false,
                                has_underscores: false,
                                has_uppercase: false,
                                has_non_ascii: false,
                                has_multiple_slashes: false,
                                has_repetitive_path: false,
                                title_length: None,
                                title_pixel_width: None,
                                meta_description_length: None,
                                meta_description_pixel_width: None,
                                title_count: 0,
                                meta_description_count: 0,
                                title_in_head: false,
                                meta_desc_in_head: false,
                                canonical_is_relative: false,
                                canonical_count: 0,
                                canonical_source: None,
                                has_self_canonical: false,
                                x_robots_tag: None,
                                meta_robots_directives: Vec::new(),
                                hreflang_tags: Vec::new(),
                                pagination: None,
                                readability_score: None,
                                is_soft_404: false,
                                structured_data: Vec::new(),
                                unsafe_cross_origin_links: Vec::new(),
                            }
                        };

                        // Compute URL metadata and security headers for all pages
                        compute_url_metadata(&mut page_data);
                        page_data.security_headers =
                            extract_security_headers(&fetch_result.headers);
                        page_data.x_robots_tag =
                            extract_header_value(&fetch_result.headers, "x-robots-tag");

                        // Check meta robots for nofollow
                        let should_follow = page_data
                            .meta_robots
                            .as_ref()
                            .map(|mr| !mr.to_lowercase().contains("nofollow"))
                            .unwrap_or(true);

                        // Enqueue discovered internal links
                        if should_follow
                            && is_html
                            && entry_depth < max_depth
                            && pages_crawled.load(Ordering::Relaxed) < max_pages
                        {
                            for link in &page_data.internal_links {
                                if !is_crawlable_url(&link.url) {
                                    continue;
                                }

                                // Check same domain (or subdomain if configured)
                                let is_valid = if follow_subdomains {
                                    // For subdomain following, check base domain
                                    is_same_domain(&link.url, &seed_url).unwrap_or(false)
                                        || is_subdomain_of(&link.url, &seed_url)
                                } else {
                                    is_same_domain(&link.url, &seed_url).unwrap_or(false)
                                };

                                if !is_valid {
                                    continue;
                                }

                                if let Ok(normalized) = normalize_url(&link.url) {
                                    if !visited.contains_key(&normalized) {
                                        visited.insert(normalized.clone(), ());
                                        crawl_queue.push(normalized, entry_depth + 1).await;
                                    }
                                }
                            }
                        }

                        pages_crawled.fetch_add(1, Ordering::Relaxed);

                        let crawled = pages_crawled.load(Ordering::Relaxed) as usize;
                        let queued = crawl_queue.len().await;
                        let _ = event_tx
                            .send(CrawlEvent::QueueUpdate {
                                crawled,
                                queued,
                                estimated_total: crawled + queued,
                            })
                            .await;

                        pages.lock().await.push(page_data);
                    }
                    Err(e) => {
                        warn!("Failed to fetch {}: {}", entry_url, e);
                        pages_errored.fetch_add(1, Ordering::Relaxed);
                        let _ = event_tx
                            .send(CrawlEvent::PageError {
                                url: entry_url,
                                error: e.to_string(),
                            })
                            .await;
                    }
                }

                active_tasks.fetch_sub(1, Ordering::Relaxed);
                drop(permit);
            });
        } else {
            // Queue is empty — check if any tasks are still running
            if active_tasks.load(Ordering::Relaxed) == 0 {
                debug!("Queue empty and no active tasks, crawl complete");
                break;
            }
            // Wait a bit for tasks to enqueue new URLs
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    }

    // Wait for all remaining tasks to complete
    // Acquire all semaphore permits to ensure all tasks are done
    let _all_permits = semaphore.acquire_many(config.concurrency).await?;

    let duration_ms = start_time.elapsed().as_millis() as u64;
    let pages_vec = pages.lock().await.clone();
    let pages_discovered = visited.len() as u32;
    let crawled_count = pages_crawled.load(Ordering::Relaxed);
    let errored_count = pages_errored.load(Ordering::Relaxed);
    let skipped_robots_count = pages_skipped_robots.load(Ordering::Relaxed);

    // Fetch sitemaps
    let robots_sitemaps = robots
        .as_ref()
        .map(|r| r.sitemap_urls().to_vec())
        .unwrap_or_default();
    let sitemap_data = {
        let sitemap_fetcher = crate::crawler::sitemaps::SitemapFetcher::new(&fetcher);
        sitemap_fetcher.fetch_all(&domain, &robots_sitemaps).await
    };

    // Build summary
    let mut summary = build_summary(&pages_vec);

    // Run all analyzers
    let registry = crate::analysis::AnalyzerRegistry::default_registry();
    let analysis_ctx = crate::analysis::AnalysisContext {
        seed_url: seed_url.clone(),
        domain: domain.clone(),
        sitemap_data: Some(sitemap_data),
        pages: pages_vec.clone(),
    };
    let issues_list = registry.run_all(&analysis_ctx);
    let issues = CrawlIssues {
        issues: issues_list,
    };

    // Compute health score
    let grade = crate::analysis::scoring::compute_health_score(&issues.issues);
    summary.health_score = grade.score;
    summary.grade = grade.letter;
    summary.grade_verdict = grade.verdict;

    // Compute severity counts
    let (critical, warning, info) = crate::analysis::scoring::count_by_severity(&issues.issues);
    summary.critical_issues = critical;
    summary.warning_issues = warning;
    summary.info_issues = info;
    summary.total_issues = critical + warning + info;

    // Build category summaries
    summary.issues_by_category = crate::analysis::scoring::build_category_summaries(&issues.issues);

    // Compute percentiles
    let mut times: Vec<u64> = pages_vec.iter().map(|p| p.response_time_ms).collect();
    let (p50, p95) = crate::analysis::scoring::compute_percentiles(&mut times);
    summary.response_time_p50_ms = p50;
    summary.response_time_p95_ms = p95;

    let result = CrawlResult {
        raptor_version: "0.2.0".to_string(),
        crawl_metadata: CrawlMetadata {
            domain: domain.clone(),
            seed_url: seed_url.clone(),
            crawl_date: chrono::Utc::now().to_rfc3339(),
            duration_ms,
            pages_discovered,
            pages_crawled: crawled_count,
            pages_skipped_robots: skipped_robots_count,
            pages_errored: errored_count,
            settings: config,
            backend: "local".to_string(),
        },
        export_settings: ExportSettings::default(),
        pages: pages_vec,
        issues,
        summary,
    };

    let _ = event_tx
        .send(CrawlEvent::Completed {
            result: Box::new(result.clone()),
        })
        .await;

    info!(
        "Crawl complete: {} pages in {}ms",
        crawled_count, duration_ms
    );

    Ok(result)
}

pub fn build_summary(pages: &[PageData]) -> CrawlSummary {
    let total_pages = pages.len() as u32;

    let mut by_status: HashMap<String, u32> = HashMap::new();
    let mut total_response_time: u64 = 0;
    let mut total_word_count: u64 = 0;
    let mut total_internal_links: u32 = 0;
    let mut total_external_links: u32 = 0;
    let mut total_images: u32 = 0;
    let mut images_without_alt: u32 = 0;
    let mut pages_with_schema: u32 = 0;

    for page in pages {
        *by_status.entry(page.status.to_string()).or_insert(0) += 1;
        total_response_time += page.response_time_ms;
        total_word_count += page.word_count as u64;
        total_internal_links += page.internal_links.len() as u32;
        total_external_links += page.external_links.len() as u32;
        total_images += page.images.len() as u32;
        images_without_alt += page.images.iter().filter(|img| img.alt.is_none()).count() as u32;
        if !page.schema_types.is_empty() {
            pages_with_schema += 1;
        }
    }

    let avg_response_time_ms = if total_pages > 0 {
        (total_response_time / total_pages as u64) as u32
    } else {
        0
    };

    let avg_word_count = if total_pages > 0 {
        (total_word_count / total_pages as u64) as u32
    } else {
        0
    };

    CrawlSummary {
        total_pages,
        by_status,
        avg_response_time_ms,
        avg_word_count,
        total_internal_links,
        total_external_links,
        total_images,
        images_without_alt,
        pages_with_schema,
        total_issues: 0,
        critical_issues: 0,
        warning_issues: 0,
        info_issues: 0,
        issues_by_category: HashMap::new(),
        health_score: 0,
        grade: String::new(),
        grade_verdict: String::new(),
        response_time_p50_ms: 0,
        response_time_p95_ms: 0,
    }
}

/// Compute URL metadata fields on a PageData.
pub fn compute_url_metadata(page: &mut PageData) {
    page.url_length = page.url.len() as u32;
    page.is_https = page.url.starts_with("https://");
    page.has_parameters = page.url.contains('?');

    if let Ok(parsed) = Url::parse(&page.url) {
        let path = parsed.path();
        page.has_uppercase = path.chars().any(|c| c.is_ascii_uppercase());
        page.has_underscores = path.contains('_');
        page.has_non_ascii = path.chars().any(|c| !c.is_ascii());
        page.has_multiple_slashes = path.contains("//");
        page.has_repetitive_path = has_duplicate_segments(path);
    }
}

/// Check if a URL path has duplicate segments.
fn has_duplicate_segments(path: &str) -> bool {
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let unique: HashSet<&str> = segments.iter().copied().collect();
    segments.len() != unique.len()
}

/// Extract security-related HTTP headers into a SecurityHeaders struct.
pub fn extract_security_headers(headers: &[(String, String)]) -> SecurityHeaders {
    let mut sh = SecurityHeaders::default();

    for (name, value) in headers {
        let lower = name.to_lowercase();
        match lower.as_str() {
            "strict-transport-security" => sh.has_hsts = true,
            "content-security-policy" => sh.has_csp = true,
            "x-content-type-options" => sh.has_x_content_type_options = true,
            "x-frame-options" => sh.has_x_frame_options = true,
            "referrer-policy" => {
                sh.has_referrer_policy = true;
                sh.referrer_policy_value = Some(value.clone());
            }
            _ => {}
        }
    }

    sh
}

/// Extract a specific header value by name (case-insensitive).
pub fn extract_header_value(headers: &[(String, String)], name: &str) -> Option<String> {
    let lower_name = name.to_lowercase();
    headers
        .iter()
        .find(|(k, _)| k.to_lowercase() == lower_name)
        .map(|(_, v)| v.clone())
}

/// Detect pages that appear to be JavaScript-rendered (empty content despite 200 status).
/// Returns (js_page_count, total_page_count) if the threshold is met.
pub fn detect_js_rendering(pages: &[PageData]) -> Option<(usize, usize)> {
    let total = pages.len();
    if total == 0 {
        return None;
    }
    let js_pages = pages
        .iter()
        .filter(|p| p.status == 200 && p.word_count == 0 && p.body_text.is_empty())
        .count();
    if js_pages > 0 && (js_pages * 100 / total) > 25 {
        Some((js_pages, total))
    } else {
        None
    }
}

/// Check if url_a is a subdomain of the domain in url_b.
fn is_subdomain_of(url_a: &str, url_b: &str) -> bool {
    let host_a = Url::parse(url_a)
        .ok()
        .and_then(|u| u.host_str().map(String::from));
    let host_b = Url::parse(url_b)
        .ok()
        .and_then(|u| u.host_str().map(String::from));

    match (host_a, host_b) {
        (Some(a), Some(b)) => {
            a != b && (a.ends_with(&format!(".{}", b)) || b.ends_with(&format!(".{}", a)))
        }
        _ => false,
    }
}
