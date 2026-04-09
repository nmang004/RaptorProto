use anyhow::{Context, Result};
use url::Url;

/// Normalize a URL for deduplication:
/// - Lowercase the host
/// - Remove default ports (80 for http, 443 for https)
/// - Remove fragments
/// - Sort query parameters
/// - Remove trailing slash (except for root path)
pub fn normalize_url(raw: &str) -> Result<String> {
    let mut parsed = Url::parse(raw).with_context(|| format!("Invalid URL: {}", raw))?;

    // Remove fragment
    parsed.set_fragment(None);

    // Remove default ports
    if let Some(port) = parsed.port() {
        let is_default = (parsed.scheme() == "https" && port == 443)
            || (parsed.scheme() == "http" && port == 80);
        if is_default {
            parsed.set_port(None).ok();
        }
    }

    // Sort query parameters
    let query_pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();

    if !query_pairs.is_empty() {
        let mut sorted = query_pairs;
        sorted.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let query_string: String = sorted
            .iter()
            .map(|(k, v)| format!("{}={}", k, v))
            .collect::<Vec<_>>()
            .join("&");
        parsed.set_query(Some(&query_string));
    }

    let mut result = parsed.to_string();

    // Remove trailing slash (but not for root path like "https://example.com/")
    if result.ends_with('/') && parsed.path() != "/" {
        result.pop();
    }

    Ok(result)
}

/// Check if two URLs belong to the same domain (exact host match).
pub fn is_same_domain(url_a: &str, url_b: &str) -> Result<bool> {
    let a = Url::parse(url_a).with_context(|| format!("Invalid URL: {}", url_a))?;
    let b = Url::parse(url_b).with_context(|| format!("Invalid URL: {}", url_b))?;
    Ok(a.host_str() == b.host_str())
}

/// Check if a URL is crawlable (http or https scheme).
pub fn is_crawlable_url(url: &str) -> bool {
    if url.starts_with('#')
        || url.starts_with("mailto:")
        || url.starts_with("tel:")
        || url.starts_with("javascript:")
        || url.starts_with("data:")
        || url.starts_with("ftp:")
    {
        return false;
    }

    match Url::parse(url) {
        Ok(parsed) => matches!(parsed.scheme(), "http" | "https"),
        Err(_) => false,
    }
}

/// Resolve a potentially relative URL against a base URL.
pub fn resolve_url(base: &str, relative: &str) -> Result<String> {
    let base_url = Url::parse(base).with_context(|| format!("Invalid base URL: {}", base))?;
    let resolved = base_url
        .join(relative)
        .with_context(|| format!("Failed to resolve '{}' against '{}'", relative, base))?;
    Ok(resolved.to_string())
}
