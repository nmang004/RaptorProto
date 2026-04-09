use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use tracing::{debug, warn};

use super::fetcher::Fetcher;

/// Maximum recursion depth for sitemap indexes.
const MAX_INDEX_DEPTH: u32 = 2;
/// Maximum total URLs to collect from sitemaps.
const MAX_TOTAL_URLS: usize = 50_000;

/// Aggregated sitemap data from discovery and parsing.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SitemapData {
    pub sitemap_urls: Vec<SitemapEntry>,
    pub sitemap_sources: Vec<SitemapSource>,
    pub errors: Vec<String>,
}

/// A single URL entry discovered from a sitemap.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SitemapEntry {
    pub url: String,
    pub source_sitemap: String,
}

/// Metadata about a sitemap source that was fetched.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SitemapSource {
    pub url: String,
    pub url_count: u32,
    pub size_bytes: u64,
}

/// Fetches and parses XML sitemaps for a domain.
pub struct SitemapFetcher<'a> {
    fetcher: &'a Fetcher,
}

impl<'a> SitemapFetcher<'a> {
    pub fn new(fetcher: &'a Fetcher) -> Self {
        Self { fetcher }
    }

    /// Discover and fetch all sitemaps for a domain.
    ///
    /// Discovery chain:
    /// 1. Try sitemaps from robots.txt first
    /// 2. If none, try /sitemap.xml
    /// 3. If 404, try /sitemap_index.xml
    /// 4. If 404, try /sitemaps.xml, /sitemap-index.xml
    /// 5. Stop at first success
    pub async fn fetch_all(&self, domain: &str, robots_sitemaps: &[String]) -> SitemapData {
        let mut data = SitemapData::default();

        // 1. Try sitemaps from robots.txt
        if !robots_sitemaps.is_empty() {
            debug!(
                "Found {} sitemap(s) in robots.txt for {}",
                robots_sitemaps.len(),
                domain
            );
            for sitemap_url in robots_sitemaps {
                self.fetch_sitemap(sitemap_url, &mut data, 0).await;
                if data.sitemap_urls.len() >= MAX_TOTAL_URLS {
                    break;
                }
            }
            return data;
        }

        // 2-4. Try common sitemap locations in order
        let candidates = [
            format!("https://{}/sitemap.xml", domain),
            format!("https://{}/sitemap_index.xml", domain),
            format!("https://{}/sitemaps.xml", domain),
            format!("https://{}/sitemap-index.xml", domain),
        ];

        for candidate in &candidates {
            debug!("Trying sitemap candidate: {}", candidate);
            match self.fetcher.fetch(candidate).await {
                Ok(result) if result.status == 200 => {
                    debug!("Found sitemap at {}", candidate);
                    self.process_sitemap_response(candidate, &result.body, &mut data, 0)
                        .await;
                    return data;
                }
                Ok(result) => {
                    debug!("Sitemap {} returned status {}", candidate, result.status);
                }
                Err(e) => {
                    debug!("Failed to fetch sitemap {}: {}", candidate, e);
                }
            }
        }

        debug!("No sitemaps found for {}", domain);
        data
    }

    /// Fetch and process a single sitemap URL.
    fn fetch_sitemap<'b>(
        &'b self,
        url: &'b str,
        data: &'b mut SitemapData,
        depth: u32,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'b>> {
        Box::pin(async move {
            if depth > MAX_INDEX_DEPTH {
                warn!(
                    "Sitemap index depth {} exceeds max {}, skipping {}",
                    depth, MAX_INDEX_DEPTH, url
                );
                data.errors
                    .push(format!("Sitemap index depth exceeded for {}", url));
                return;
            }

            if data.sitemap_urls.len() >= MAX_TOTAL_URLS {
                debug!("Reached max URL cap ({}), skipping {}", MAX_TOTAL_URLS, url);
                return;
            }

            match self.fetcher.fetch(url).await {
                Ok(result) => {
                    if result.status != 200 {
                        debug!("Sitemap {} returned status {}", url, result.status);
                        data.errors
                            .push(format!("Sitemap {} returned status {}", url, result.status));
                        return;
                    }

                    self.process_sitemap_response(url, &result.body, data, depth)
                        .await;
                }
                Err(e) => {
                    warn!("Failed to fetch sitemap {}: {}", url, e);
                    data.errors
                        .push(format!("Failed to fetch sitemap {}: {}", url, e));
                }
            }
        })
    }

    /// Process a sitemap response body: detect if it's an index or urlset, parse accordingly.
    async fn process_sitemap_response(
        &self,
        url: &str,
        body: &str,
        data: &mut SitemapData,
        depth: u32,
    ) {
        let size_bytes = body.len() as u64;

        if body.contains("<sitemapindex") {
            // It's a sitemap index — parse child sitemap URLs and fetch them
            let child_urls = parse_sitemap_index(body);
            debug!(
                "Sitemap index {} contains {} child sitemaps",
                url,
                child_urls.len()
            );

            data.sitemap_sources.push(SitemapSource {
                url: url.to_string(),
                url_count: child_urls.len() as u32,
                size_bytes,
            });

            for child_url in child_urls {
                if data.sitemap_urls.len() >= MAX_TOTAL_URLS {
                    break;
                }
                self.fetch_sitemap(&child_url, data, depth + 1).await;
            }
        } else if body.contains("<urlset") {
            // It's a URL set — extract URLs
            let urls = parse_urlset(body);
            debug!("Sitemap {} contains {} URLs", url, urls.len());

            let url_count = urls.len() as u32;

            for entry_url in urls {
                if data.sitemap_urls.len() >= MAX_TOTAL_URLS {
                    break;
                }
                data.sitemap_urls.push(SitemapEntry {
                    url: entry_url,
                    source_sitemap: url.to_string(),
                });
            }

            data.sitemap_sources.push(SitemapSource {
                url: url.to_string(),
                url_count,
                size_bytes,
            });
        } else {
            debug!("Sitemap {} has unrecognized format", url);
            data.errors.push(format!(
                "Sitemap {} has unrecognized format (not sitemapindex or urlset)",
                url
            ));
        }
    }
}

/// Parse a sitemap index XML and extract child `<sitemap><loc>` URLs.
pub fn parse_sitemap_index(xml: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut reader = Reader::from_str(xml);
    let mut in_sitemap = false;
    let mut in_loc = false;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let local_name = e.local_name();
                match local_name.as_ref() {
                    b"sitemap" => in_sitemap = true,
                    b"loc" if in_sitemap => in_loc = true,
                    _ => {}
                }
            }
            Ok(Event::End(ref e)) => {
                let local_name = e.local_name();
                match local_name.as_ref() {
                    b"sitemap" => {
                        in_sitemap = false;
                        in_loc = false;
                    }
                    b"loc" => in_loc = false,
                    _ => {}
                }
            }
            Ok(Event::Text(ref e)) if in_loc => {
                if let Ok(text) = e.unescape() {
                    let trimmed = text.trim().to_string();
                    if !trimmed.is_empty() {
                        urls.push(trimmed);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                warn!("Error parsing sitemap index XML: {}", e);
                break;
            }
            _ => {}
        }
        buf.clear();
    }

    urls
}

/// Parse a sitemap urlset XML and extract `<url><loc>` URLs.
pub fn parse_urlset(xml: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut reader = Reader::from_str(xml);
    let mut in_url = false;
    let mut in_loc = false;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let local_name = e.local_name();
                match local_name.as_ref() {
                    b"url" => in_url = true,
                    b"loc" if in_url => in_loc = true,
                    _ => {}
                }
            }
            Ok(Event::End(ref e)) => {
                let local_name = e.local_name();
                match local_name.as_ref() {
                    b"url" => {
                        in_url = false;
                        in_loc = false;
                    }
                    b"loc" => in_loc = false,
                    _ => {}
                }
            }
            Ok(Event::Text(ref e)) if in_loc => {
                if let Ok(text) = e.unescape() {
                    let trimmed = text.trim().to_string();
                    if !trimmed.is_empty() {
                        urls.push(trimmed);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                warn!("Error parsing urlset XML: {}", e);
                break;
            }
            _ => {}
        }
        buf.clear();
    }

    urls
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_urlset() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
  <url>
    <loc>https://example.com/page1</loc>
    <lastmod>2024-01-01</lastmod>
  </url>
  <url>
    <loc>https://example.com/page2</loc>
  </url>
  <url>
    <loc>https://example.com/page3</loc>
    <priority>0.8</priority>
  </url>
</urlset>"#;

        let urls = parse_urlset(xml);
        assert_eq!(urls.len(), 3);
        assert_eq!(urls[0], "https://example.com/page1");
        assert_eq!(urls[1], "https://example.com/page2");
        assert_eq!(urls[2], "https://example.com/page3");
    }

    #[test]
    fn test_parse_sitemap_index() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
  <sitemap>
    <loc>https://example.com/sitemap-posts.xml</loc>
    <lastmod>2024-01-01</lastmod>
  </sitemap>
  <sitemap>
    <loc>https://example.com/sitemap-pages.xml</loc>
  </sitemap>
</sitemapindex>"#;

        let urls = parse_sitemap_index(xml);
        assert_eq!(urls.len(), 2);
        assert_eq!(urls[0], "https://example.com/sitemap-posts.xml");
        assert_eq!(urls[1], "https://example.com/sitemap-pages.xml");
    }

    #[test]
    fn test_parse_empty_urlset() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
</urlset>"#;

        let urls = parse_urlset(xml);
        assert!(urls.is_empty());
    }

    #[test]
    fn test_parse_empty_sitemap_index() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
</sitemapindex>"#;

        let urls = parse_sitemap_index(xml);
        assert!(urls.is_empty());
    }

    #[test]
    fn test_parse_urlset_with_whitespace() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
  <url>
    <loc>
      https://example.com/page1
    </loc>
  </url>
</urlset>"#;

        let urls = parse_urlset(xml);
        assert_eq!(urls.len(), 1);
        assert_eq!(urls[0], "https://example.com/page1");
    }

    #[test]
    fn test_parse_invalid_xml() {
        let xml = "this is not xml at all";
        let urls = parse_urlset(xml);
        assert!(urls.is_empty());

        let urls = parse_sitemap_index(xml);
        assert!(urls.is_empty());
    }

    #[test]
    fn test_sitemap_data_default() {
        let data = SitemapData::default();
        assert!(data.sitemap_urls.is_empty());
        assert!(data.sitemap_sources.is_empty());
        assert!(data.errors.is_empty());
    }
}
