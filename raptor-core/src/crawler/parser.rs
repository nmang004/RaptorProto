use crate::models::page::{
    CanonicalSource, Heading, HreflangTag, ImageData, LinkData, PageData, PaginationData,
    SecurityHeaders, StructuredDataBlock, StructuredDataFormat,
};
use scraper::{Html, Selector};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use url::Url;

/// Parse an HTML document and extract all SEO-relevant data.
pub fn parse_html(html: &str, page_url: &str) -> PageData {
    let document = Html::parse_document(html);
    let base_url = Url::parse(page_url).ok();
    let base_host = base_url
        .as_ref()
        .and_then(|u| u.host_str().map(String::from));

    let title = extract_title(&document);
    let meta_description = extract_meta(&document, "description");
    let meta_robots = extract_meta(&document, "robots");
    let canonical = extract_canonical(&document);
    let h1 = extract_h1s(&document);
    let headings = extract_headings(&document);
    let (internal_links, external_links) =
        extract_links(&document, base_url.as_ref(), base_host.as_deref());
    let images = extract_images(&document, base_url.as_ref());
    let schema_types = extract_schema_types(&document);
    let og_tags = extract_og_tags(&document);
    let body_text = extract_body_text(&document);
    let word_count = body_text.split_whitespace().count() as u32;
    let content_hash = compute_hash(&body_text);

    // New extraction functions
    let (title_count, title_in_head, title_length, title_pixel_width) =
        extract_title_metadata(&document, title.as_deref());
    let (
        meta_description_count,
        meta_desc_in_head,
        meta_description_length,
        meta_description_pixel_width,
    ) = extract_meta_description_metadata(&document, meta_description.as_deref());
    let (canonical_count, canonical_is_relative, canonical_in_head, has_self_canonical) =
        extract_canonical_metadata(&document, canonical.as_deref(), page_url);
    let canonical_source = if canonical.is_some() && canonical_in_head {
        Some(CanonicalSource::Html)
    } else {
        None
    };
    let hreflang_tags = extract_hreflang_tags(&document, base_url.as_ref());
    let pagination = extract_pagination(&document, base_url.as_ref());
    let meta_robots_directives = extract_meta_robots_directives(meta_robots.as_deref());
    let is_https = page_url.starts_with("https://");
    let mixed_content = if is_https {
        extract_mixed_content(&document)
    } else {
        Vec::new()
    };
    let insecure_forms = extract_insecure_forms(&document);
    let unsafe_cross_origin_links = extract_unsafe_cross_origin_links(&document);
    let structured_data = extract_structured_data(&document);
    let readability_score = crate::utils::readability::flesch_kincaid_reading_ease(&body_text);
    let is_soft_404 = detect_soft_404(&body_text, title.as_deref());

    PageData {
        url: page_url.to_string(),
        status: 0, // Set by caller
        redirect_chain: None,
        response_time_ms: 0, // Set by caller
        content_type: None,  // Set by caller
        depth: 0,            // Set by caller
        title,
        meta_description,
        meta_robots,
        canonical,
        h1,
        headings,
        word_count,
        body_text,
        internal_links,
        external_links,
        images,
        schema_types,
        og_tags,
        content_hash,
        is_https,
        security_headers: SecurityHeaders::default(),
        mixed_content,
        insecure_forms,
        url_length: 0,
        has_parameters: false,
        has_underscores: false,
        has_uppercase: false,
        has_non_ascii: false,
        has_multiple_slashes: false,
        has_repetitive_path: false,
        title_length,
        title_pixel_width,
        meta_description_length,
        meta_description_pixel_width,
        title_count,
        meta_description_count,
        title_in_head,
        meta_desc_in_head,
        canonical_is_relative,
        canonical_count,
        canonical_source,
        has_self_canonical,
        x_robots_tag: None,
        meta_robots_directives,
        hreflang_tags,
        pagination,
        readability_score,
        is_soft_404,
        structured_data,
        unsafe_cross_origin_links,
    }
}

fn extract_title(document: &Html) -> Option<String> {
    let selector = Selector::parse("title").ok()?;
    document
        .select(&selector)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
}

fn extract_meta(document: &Html, name: &str) -> Option<String> {
    let selector = Selector::parse(&format!("meta[name=\"{}\"]", name)).ok()?;
    document
        .select(&selector)
        .next()
        .and_then(|el| el.value().attr("content").map(|s| s.to_string()))
}

fn extract_canonical(document: &Html) -> Option<String> {
    let selector = Selector::parse("link[rel=\"canonical\"]").ok()?;
    document
        .select(&selector)
        .next()
        .and_then(|el| el.value().attr("href").map(|s| s.to_string()))
}

fn extract_h1s(document: &Html) -> Vec<String> {
    let selector = match Selector::parse("h1") {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    document
        .select(&selector)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .collect()
}

fn extract_headings(document: &Html) -> Vec<Heading> {
    let mut headings = Vec::new();
    for level in 2..=6u8 {
        let selector = match Selector::parse(&format!("h{}", level)) {
            Ok(s) => s,
            Err(_) => continue,
        };
        for el in document.select(&selector) {
            headings.push(Heading {
                level,
                text: el.text().collect::<String>().trim().to_string(),
            });
        }
    }
    headings
}

fn extract_links(
    document: &Html,
    base_url: Option<&Url>,
    base_host: Option<&str>,
) -> (Vec<LinkData>, Vec<LinkData>) {
    let selector = match Selector::parse("a[href]") {
        Ok(s) => s,
        Err(_) => return (Vec::new(), Vec::new()),
    };

    let mut internal = Vec::new();
    let mut external = Vec::new();

    for el in document.select(&selector) {
        let href = match el.value().attr("href") {
            Some(h) => h,
            None => continue,
        };

        // Skip non-HTTP links
        if href.starts_with("mailto:")
            || href.starts_with("tel:")
            || href.starts_with("javascript:")
            || href.starts_with('#')
        {
            continue;
        }

        let resolved = if let Some(base) = base_url {
            match base.join(href) {
                Ok(u) => u.to_string(),
                Err(_) => continue,
            }
        } else {
            href.to_string()
        };

        let anchor = el.text().collect::<String>().trim().to_string();
        let nofollow = el
            .value()
            .attr("rel")
            .map(|r| r.contains("nofollow"))
            .unwrap_or(false);

        let link = LinkData {
            url: resolved.clone(),
            anchor,
            nofollow,
        };

        // Determine internal vs external
        let link_host = Url::parse(&resolved)
            .ok()
            .and_then(|u| u.host_str().map(String::from));

        if let (Some(bh), Some(lh)) = (base_host, link_host.as_deref()) {
            if bh == lh {
                internal.push(link);
            } else {
                external.push(link);
            }
        } else {
            internal.push(link); // relative URLs are internal
        }
    }

    (internal, external)
}

fn extract_images(document: &Html, base_url: Option<&Url>) -> Vec<ImageData> {
    let selector = match Selector::parse("img") {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };

    document
        .select(&selector)
        .filter_map(|el| {
            let src = el.value().attr("src")?;
            let resolved_src = if let Some(base) = base_url {
                base.join(src).ok()?.to_string()
            } else {
                src.to_string()
            };

            let alt = el.value().attr("alt").map(|s| s.to_string());
            // Treat empty alt as missing
            let alt = alt.filter(|a| !a.is_empty());

            let width = el.value().attr("width").and_then(|w| w.parse::<u32>().ok());
            let height = el
                .value()
                .attr("height")
                .and_then(|h| h.parse::<u32>().ok());

            Some(ImageData {
                src: resolved_src,
                alt,
                width,
                height,
            })
        })
        .collect()
}

fn extract_schema_types(document: &Html) -> Vec<String> {
    let selector = match Selector::parse("script[type=\"application/ld+json\"]") {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };

    let mut types = Vec::new();
    for el in document.select(&selector) {
        let json_text = el.text().collect::<String>();
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&json_text) {
            if let Some(t) = value.get("@type").and_then(|v| v.as_str()) {
                types.push(t.to_string());
            }
        }
    }
    types
}

fn extract_og_tags(document: &Html) -> HashMap<String, String> {
    let selector = match Selector::parse("meta[property^=\"og:\"]") {
        Ok(s) => s,
        Err(_) => return HashMap::new(),
    };

    let mut tags = HashMap::new();
    for el in document.select(&selector) {
        if let (Some(prop), Some(content)) =
            (el.value().attr("property"), el.value().attr("content"))
        {
            tags.insert(prop.to_string(), content.to_string());
        }
    }
    tags
}

fn extract_body_text(document: &Html) -> String {
    let body_selector = match Selector::parse("body") {
        Ok(s) => s,
        Err(_) => return String::new(),
    };

    let body = match document.select(&body_selector).next() {
        Some(b) => b,
        None => return String::new(),
    };

    let script_selector = Selector::parse("script").ok();
    let style_selector = Selector::parse("style").ok();

    // Collect element IDs to skip (scripts and styles)
    let mut skip_ids = std::collections::HashSet::new();
    if let Some(ref sel) = script_selector {
        for el in document.select(sel) {
            skip_ids.insert(el.id());
        }
    }
    if let Some(ref sel) = style_selector {
        for el in document.select(sel) {
            skip_ids.insert(el.id());
        }
    }

    // Walk the body's descendants, skipping script/style subtrees
    let mut text_parts = Vec::new();
    for node in body.descendants() {
        // Check if any ancestor is a script/style
        if let Some(text) = node.value().as_text() {
            let mut is_in_skip = false;
            let mut parent = node.parent();
            while let Some(p) = parent {
                if skip_ids.contains(&p.id()) {
                    is_in_skip = true;
                    break;
                }
                parent = p.parent();
            }
            if !is_in_skip {
                let t = text.trim();
                if !t.is_empty() {
                    text_parts.push(t.to_string());
                }
            }
        }
    }

    text_parts.join(" ")
}

fn compute_hash(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    format!("{:x}", hasher.finalize())
}

// ============================================================
// New extraction functions
// ============================================================

/// Extract title metadata: count, whether in <head>, length, pixel width.
fn extract_title_metadata(
    document: &Html,
    title: Option<&str>,
) -> (u32, bool, Option<u32>, Option<u32>) {
    let selector = match Selector::parse("title") {
        Ok(s) => s,
        Err(_) => return (0, false, None, None),
    };

    let title_count = document.select(&selector).count() as u32;

    let head_selector = Selector::parse("head title").ok();
    let title_in_head = head_selector
        .map(|sel| document.select(&sel).next().is_some())
        .unwrap_or(false);

    let title_length = title.map(|t| t.len() as u32);
    let title_pixel_width = title.map(|t| crate::utils::pixel_width::estimate_title_pixel_width(t));

    (title_count, title_in_head, title_length, title_pixel_width)
}

/// Extract meta description metadata: count, whether in <head>, length, pixel width.
fn extract_meta_description_metadata(
    document: &Html,
    desc: Option<&str>,
) -> (u32, bool, Option<u32>, Option<u32>) {
    let selector = match Selector::parse("meta[name=\"description\"]") {
        Ok(s) => s,
        Err(_) => return (0, false, None, None),
    };

    let count = document.select(&selector).count() as u32;

    let head_selector = Selector::parse("head meta[name=\"description\"]").ok();
    let in_head = head_selector
        .map(|sel| document.select(&sel).next().is_some())
        .unwrap_or(false);

    let length = desc.map(|d| d.len() as u32);
    let pixel_width = desc.map(|d| crate::utils::pixel_width::estimate_description_pixel_width(d));

    (count, in_head, length, pixel_width)
}

/// Extract canonical metadata: count, is_relative, is_in_head, is_self_referencing.
fn extract_canonical_metadata(
    document: &Html,
    canonical: Option<&str>,
    page_url: &str,
) -> (u32, bool, bool, bool) {
    let selector = match Selector::parse("link[rel=\"canonical\"]") {
        Ok(s) => s,
        Err(_) => return (0, false, false, false),
    };

    let count = document.select(&selector).count() as u32;

    let head_selector = Selector::parse("head link[rel=\"canonical\"]").ok();
    let in_head = head_selector
        .map(|sel| document.select(&sel).next().is_some())
        .unwrap_or(false);

    let is_relative = canonical
        .map(|c| !c.starts_with("http://") && !c.starts_with("https://"))
        .unwrap_or(false);

    let has_self_canonical = canonical
        .map(|c| {
            // Normalize both for comparison
            let canon_normalized = c.trim_end_matches('/');
            let page_normalized = page_url.trim_end_matches('/');
            canon_normalized.eq_ignore_ascii_case(page_normalized)
        })
        .unwrap_or(false);

    (count, is_relative, in_head, has_self_canonical)
}

/// Extract hreflang tags from <link rel="alternate" hreflang="..."> elements.
fn extract_hreflang_tags(document: &Html, base_url: Option<&Url>) -> Vec<HreflangTag> {
    let selector = match Selector::parse("link[rel=\"alternate\"][hreflang]") {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };

    document
        .select(&selector)
        .filter_map(|el| {
            let lang = el.value().attr("hreflang")?.to_string();
            let href = el.value().attr("href")?;
            let url = if let Some(base) = base_url {
                base.join(href).ok()?.to_string()
            } else {
                href.to_string()
            };
            Some(HreflangTag { lang, url })
        })
        .collect()
}

/// Extract pagination links (rel="prev" and rel="next").
fn extract_pagination(document: &Html, base_url: Option<&Url>) -> Option<PaginationData> {
    let prev_selector = Selector::parse("link[rel=\"prev\"]").ok();
    let next_selector = Selector::parse("link[rel=\"next\"]").ok();

    let prev = prev_selector.and_then(|sel| {
        document.select(&sel).next().and_then(|el| {
            let href = el.value().attr("href")?;
            if let Some(base) = base_url {
                Some(base.join(href).ok()?.to_string())
            } else {
                Some(href.to_string())
            }
        })
    });

    let next = next_selector.and_then(|sel| {
        document.select(&sel).next().and_then(|el| {
            let href = el.value().attr("href")?;
            if let Some(base) = base_url {
                Some(base.join(href).ok()?.to_string())
            } else {
                Some(href.to_string())
            }
        })
    });

    if prev.is_some() || next.is_some() {
        Some(PaginationData { prev, next })
    } else {
        None
    }
}

/// Split the meta robots content string into individual directives.
fn extract_meta_robots_directives(meta_robots: Option<&str>) -> Vec<String> {
    match meta_robots {
        Some(mr) => mr
            .split(',')
            .map(|d| d.trim().to_lowercase())
            .filter(|d| !d.is_empty())
            .collect(),
        None => Vec::new(),
    }
}

/// On HTTPS pages, find resources loaded over HTTP (mixed content).
fn extract_mixed_content(document: &Html) -> Vec<String> {
    let mut mixed = Vec::new();

    let selectors = [
        "img[src]",
        "script[src]",
        "iframe[src]",
        "video[src]",
        "audio[src]",
        "source[src]",
        "link[rel=\"stylesheet\"][href]",
    ];

    for sel_str in &selectors {
        let selector = match Selector::parse(sel_str) {
            Ok(s) => s,
            Err(_) => continue,
        };

        for el in document.select(&selector) {
            // For link[stylesheet], check href; for others, check src
            let url = if sel_str.contains("[href]") {
                el.value().attr("href")
            } else {
                el.value().attr("src")
            };

            if let Some(url) = url {
                if url.starts_with("http://") {
                    mixed.push(url.to_string());
                }
            }
        }
    }

    mixed
}

/// Find <form> tags with action starting with "http://".
fn extract_insecure_forms(document: &Html) -> Vec<String> {
    let selector = match Selector::parse("form[action]") {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };

    document
        .select(&selector)
        .filter_map(|el| {
            let action = el.value().attr("action")?;
            if action.starts_with("http://") {
                Some(action.to_string())
            } else {
                None
            }
        })
        .collect()
}

/// Find <a target="_blank"> tags missing rel="noopener" or rel="noreferrer".
fn extract_unsafe_cross_origin_links(document: &Html) -> Vec<String> {
    let selector = match Selector::parse("a[target=\"_blank\"]") {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };

    document
        .select(&selector)
        .filter_map(|el| {
            let rel = el.value().attr("rel").unwrap_or("").to_lowercase();
            let has_noopener = rel.contains("noopener");
            let has_noreferrer = rel.contains("noreferrer");
            if !has_noopener && !has_noreferrer {
                let href = el.value().attr("href").unwrap_or("").to_string();
                Some(href)
            } else {
                None
            }
        })
        .collect()
}

/// Extract full structured data: JSON-LD blocks and Microdata.
fn extract_structured_data(document: &Html) -> Vec<StructuredDataBlock> {
    let mut blocks = Vec::new();

    // JSON-LD
    if let Ok(selector) = Selector::parse("script[type=\"application/ld+json\"]") {
        for el in document.select(&selector) {
            let raw = el.text().collect::<String>();
            let (schema_type, parse_error, missing_required) =
                match serde_json::from_str::<serde_json::Value>(&raw) {
                    Ok(value) => {
                        let schema_type = value
                            .get("@type")
                            .and_then(|v| v.as_str())
                            .map(String::from);
                        let missing = if let Some(ref st) = schema_type {
                            check_required_fields(st, &value)
                        } else {
                            Vec::new()
                        };
                        (schema_type, None, missing)
                    }
                    Err(e) => (None, Some(e.to_string()), Vec::new()),
                };

            blocks.push(StructuredDataBlock {
                format: StructuredDataFormat::JsonLd,
                schema_type,
                raw,
                parse_error,
                missing_required,
            });
        }
    }

    // Microdata
    if let Ok(selector) = Selector::parse("[itemscope][itemtype]") {
        for el in document.select(&selector) {
            if let Some(itemtype) = el.value().attr("itemtype") {
                // Extract the type name from the URL (e.g., "https://schema.org/Product" -> "Product")
                let schema_type = itemtype.rsplit('/').next().map(String::from);

                // Collect the outer HTML as raw
                let raw = itemtype.to_string();

                blocks.push(StructuredDataBlock {
                    format: StructuredDataFormat::Microdata,
                    schema_type,
                    raw,
                    parse_error: None,
                    missing_required: Vec::new(),
                });
            }
        }
    }

    blocks
}

/// Check for required fields based on schema type.
fn check_required_fields(schema_type: &str, value: &serde_json::Value) -> Vec<String> {
    let required: &[&str] = match schema_type {
        "Article" | "NewsArticle" | "BlogPosting" => &["headline", "author", "datePublished"],
        "Product" => &["name", "image"],
        "LocalBusiness" | "Organization" => &["name", "address"],
        "BreadcrumbList" => &["itemListElement"],
        "FAQPage" => &["mainEntity"],
        "Recipe" => &["name", "image"],
        "Event" => &["name", "startDate", "location"],
        "VideoObject" => &["name", "uploadDate", "thumbnailUrl"],
        _ => return Vec::new(),
    };

    required
        .iter()
        .filter(|field| value.get(**field).is_none())
        .map(|field| field.to_string())
        .collect()
}

/// Detect soft 404 pages: pages that return 200 but contain error patterns.
fn detect_soft_404(body_text: &str, title: Option<&str>) -> bool {
    let patterns = [
        "page not found",
        "404",
        "not found",
        "page doesn't exist",
        "no longer available",
        "we can't find",
        "does not exist",
    ];

    let body_lower = body_text.to_lowercase();
    let title_lower = title.map(|t| t.to_lowercase());

    for pattern in &patterns {
        if body_lower.contains(pattern) {
            return true;
        }
        if let Some(ref t) = title_lower {
            if t.contains(pattern) {
                return true;
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_basic_html() {
        let html = r#"
        <html>
        <head>
            <title>Test Page</title>
            <meta name="description" content="A test description">
            <meta name="robots" content="index, follow">
            <link rel="canonical" href="https://example.com/test">
        </head>
        <body>
            <h1>Hello World</h1>
            <p>Some body text here.</p>
            <a href="/about">About</a>
        </body>
        </html>"#;

        let page = parse_html(html, "https://example.com/test");
        assert_eq!(page.title.as_deref(), Some("Test Page"));
        assert_eq!(page.meta_description.as_deref(), Some("A test description"));
        assert_eq!(page.canonical.as_deref(), Some("https://example.com/test"));
        assert_eq!(page.h1, vec!["Hello World"]);
        assert!(page.word_count > 0);
    }

    #[test]
    fn test_title_metadata() {
        let html = r#"
        <html>
        <head><title>Hello World</title></head>
        <body></body>
        </html>"#;
        let page = parse_html(html, "https://example.com/");
        assert_eq!(page.title_count, 1);
        assert!(page.title_in_head);
        assert_eq!(page.title_length, Some(11));
        assert!(page.title_pixel_width.is_some());
    }

    #[test]
    fn test_multiple_titles() {
        let html = r#"
        <html>
        <head><title>First</title></head>
        <body><title>Second</title></body>
        </html>"#;
        let page = parse_html(html, "https://example.com/");
        assert_eq!(page.title_count, 2);
    }

    #[test]
    fn test_meta_description_metadata() {
        let html = r#"
        <html>
        <head><meta name="description" content="Hello test"></head>
        <body></body>
        </html>"#;
        let page = parse_html(html, "https://example.com/");
        assert_eq!(page.meta_description_count, 1);
        assert!(page.meta_desc_in_head);
        assert_eq!(page.meta_description_length, Some(10));
        assert!(page.meta_description_pixel_width.is_some());
    }

    #[test]
    fn test_canonical_metadata_self_referencing() {
        let html = r#"
        <html>
        <head><link rel="canonical" href="https://example.com/page"></head>
        <body></body>
        </html>"#;
        let page = parse_html(html, "https://example.com/page");
        assert_eq!(page.canonical_count, 1);
        assert!(page.has_self_canonical);
        assert!(!page.canonical_is_relative);
    }

    #[test]
    fn test_canonical_relative() {
        let html = r#"
        <html>
        <head><link rel="canonical" href="/page"></head>
        <body></body>
        </html>"#;
        let page = parse_html(html, "https://example.com/page");
        assert!(page.canonical_is_relative);
    }

    #[test]
    fn test_hreflang_tags() {
        let html = r#"
        <html>
        <head>
            <link rel="alternate" hreflang="en" href="https://example.com/en/">
            <link rel="alternate" hreflang="es" href="https://example.com/es/">
        </head>
        <body></body>
        </html>"#;
        let page = parse_html(html, "https://example.com/en/");
        assert_eq!(page.hreflang_tags.len(), 2);
        assert_eq!(page.hreflang_tags[0].lang, "en");
        assert_eq!(page.hreflang_tags[1].lang, "es");
    }

    #[test]
    fn test_pagination() {
        let html = r#"
        <html>
        <head>
            <link rel="prev" href="https://example.com/page/1">
            <link rel="next" href="https://example.com/page/3">
        </head>
        <body></body>
        </html>"#;
        let page = parse_html(html, "https://example.com/page/2");
        assert!(page.pagination.is_some());
        let pag = page.pagination.unwrap();
        assert_eq!(pag.prev.as_deref(), Some("https://example.com/page/1"));
        assert_eq!(pag.next.as_deref(), Some("https://example.com/page/3"));
    }

    #[test]
    fn test_no_pagination() {
        let html = r#"<html><head></head><body></body></html>"#;
        let page = parse_html(html, "https://example.com/");
        assert!(page.pagination.is_none());
    }

    #[test]
    fn test_meta_robots_directives() {
        let html = r#"
        <html>
        <head><meta name="robots" content="noindex, nofollow, noarchive"></head>
        <body></body>
        </html>"#;
        let page = parse_html(html, "https://example.com/");
        assert_eq!(page.meta_robots_directives.len(), 3);
        assert!(page.meta_robots_directives.contains(&"noindex".to_string()));
        assert!(page
            .meta_robots_directives
            .contains(&"nofollow".to_string()));
        assert!(page
            .meta_robots_directives
            .contains(&"noarchive".to_string()));
    }

    #[test]
    fn test_mixed_content_detection() {
        let html = r#"
        <html>
        <head></head>
        <body>
            <img src="http://example.com/image.jpg">
            <img src="https://example.com/safe.jpg">
            <script src="http://cdn.example.com/script.js"></script>
        </body>
        </html>"#;
        let page = parse_html(html, "https://example.com/");
        assert_eq!(page.mixed_content.len(), 2);
    }

    #[test]
    fn test_no_mixed_content_on_http() {
        let html = r#"
        <html>
        <head></head>
        <body>
            <img src="http://example.com/image.jpg">
        </body>
        </html>"#;
        let page = parse_html(html, "http://example.com/");
        assert!(page.mixed_content.is_empty());
    }

    #[test]
    fn test_insecure_forms() {
        let html = r#"
        <html>
        <head></head>
        <body>
            <form action="http://example.com/submit">
                <input type="text">
            </form>
            <form action="https://example.com/safe">
                <input type="text">
            </form>
        </body>
        </html>"#;
        let page = parse_html(html, "https://example.com/");
        assert_eq!(page.insecure_forms.len(), 1);
        assert_eq!(page.insecure_forms[0], "http://example.com/submit");
    }

    #[test]
    fn test_unsafe_cross_origin_links() {
        let html = r#"
        <html>
        <head></head>
        <body>
            <a href="https://other.com" target="_blank">Unsafe</a>
            <a href="https://safe.com" target="_blank" rel="noopener">Safe</a>
            <a href="https://also-safe.com" target="_blank" rel="noreferrer">Also Safe</a>
        </body>
        </html>"#;
        let page = parse_html(html, "https://example.com/");
        assert_eq!(page.unsafe_cross_origin_links.len(), 1);
        assert_eq!(page.unsafe_cross_origin_links[0], "https://other.com");
    }

    #[test]
    fn test_structured_data_json_ld() {
        let html = r#"
        <html>
        <head>
            <script type="application/ld+json">
            {
                "@type": "Article",
                "headline": "Test Article",
                "author": "John",
                "datePublished": "2024-01-01"
            }
            </script>
        </head>
        <body></body>
        </html>"#;
        let page = parse_html(html, "https://example.com/");
        assert_eq!(page.structured_data.len(), 1);
        assert!(matches!(
            page.structured_data[0].format,
            StructuredDataFormat::JsonLd
        ));
        assert_eq!(
            page.structured_data[0].schema_type.as_deref(),
            Some("Article")
        );
        assert!(page.structured_data[0].missing_required.is_empty());
    }

    #[test]
    fn test_structured_data_missing_required() {
        let html = r#"
        <html>
        <head>
            <script type="application/ld+json">
            {
                "@type": "Product"
            }
            </script>
        </head>
        <body></body>
        </html>"#;
        let page = parse_html(html, "https://example.com/");
        assert_eq!(page.structured_data.len(), 1);
        assert!(page.structured_data[0]
            .missing_required
            .contains(&"name".to_string()));
        assert!(page.structured_data[0]
            .missing_required
            .contains(&"image".to_string()));
    }

    #[test]
    fn test_structured_data_parse_error() {
        let html = r#"
        <html>
        <head>
            <script type="application/ld+json">
            {invalid json}
            </script>
        </head>
        <body></body>
        </html>"#;
        let page = parse_html(html, "https://example.com/");
        assert_eq!(page.structured_data.len(), 1);
        assert!(page.structured_data[0].parse_error.is_some());
    }

    #[test]
    fn test_microdata_extraction() {
        let html = r#"
        <html>
        <head></head>
        <body>
            <div itemscope itemtype="https://schema.org/Product">
                <span itemprop="name">Widget</span>
            </div>
        </body>
        </html>"#;
        let page = parse_html(html, "https://example.com/");
        let microdata_blocks: Vec<_> = page
            .structured_data
            .iter()
            .filter(|b| matches!(b.format, StructuredDataFormat::Microdata))
            .collect();
        assert!(!microdata_blocks.is_empty());
        assert_eq!(microdata_blocks[0].schema_type.as_deref(), Some("Product"));
    }

    #[test]
    fn test_readability_score() {
        let html = r#"
        <html>
        <head></head>
        <body>
            <p>The cat sat on the mat. The dog ran in the park. The sun was warm today.</p>
        </body>
        </html>"#;
        let page = parse_html(html, "https://example.com/");
        assert!(page.readability_score.is_some());
    }

    #[test]
    fn test_soft_404_detection() {
        let html = r#"
        <html>
        <head><title>Page Not Found</title></head>
        <body>
            <p>Sorry, we couldn't find this page.</p>
        </body>
        </html>"#;
        let page = parse_html(html, "https://example.com/missing");
        assert!(page.is_soft_404);
    }

    #[test]
    fn test_not_soft_404() {
        let html = r#"
        <html>
        <head><title>About Us</title></head>
        <body>
            <p>Welcome to our company page.</p>
        </body>
        </html>"#;
        let page = parse_html(html, "https://example.com/about");
        assert!(!page.is_soft_404);
    }

    #[test]
    fn test_is_https() {
        let html = r#"<html><head></head><body></body></html>"#;
        let page_https = parse_html(html, "https://example.com/");
        assert!(page_https.is_https);

        let page_http = parse_html(html, "http://example.com/");
        assert!(!page_http.is_https);
    }
}
