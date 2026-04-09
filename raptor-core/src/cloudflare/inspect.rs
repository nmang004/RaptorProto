use crate::analysis::{AnalysisContext, AnalyzerRegistry};
use crate::cloudflare::render::render_page;
use crate::cloudflare::CloudflareClient;
use crate::crawler::fetcher::Fetcher;
use crate::crawler::{compute_url_metadata, extract_security_headers};
use crate::crawler::parser::parse_html;
use crate::models::issue::Issue;
use crate::models::page::PageData;
use anyhow::Result;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Data types
// ---------------------------------------------------------------------------

/// Determines what kind of inspection to perform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InspectMode {
    /// Fetch raw HTML only (no JS rendering).
    Static,
    /// Render via Cloudflare Browser Rendering.
    Rendered,
    /// Fetch both static and rendered, then compare.
    Compare,
}

/// The result of an inspect operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InspectResult {
    pub url: String,
    pub mode: String,
    pub page: PageData,
    pub issues: Vec<Issue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub static_page: Option<PageData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub static_issues: Option<Vec<Issue>>,
}

// ---------------------------------------------------------------------------
// Formatting helpers
// ---------------------------------------------------------------------------

/// Format a human-readable single-page inspection report for terminal output.
pub fn format_inspect_output(url: &str, page: &PageData, issues: &[Issue]) -> String {
    let mut out = String::new();

    // Header
    out.push_str(&format!("\n  raptor inspect  {}\n", url));
    out.push_str(&format!("  {}\n\n", "-".repeat(60)));

    // --- Page Data ---
    out.push_str("  Page Data\n");
    out.push_str(&format!(
        "    Title              {}\n",
        page.title.as_deref().unwrap_or("(none)")
    ));
    out.push_str(&format!(
        "    Title length       {} chars / {} px\n",
        page.title_length.unwrap_or(0),
        page.title_pixel_width.unwrap_or(0)
    ));
    out.push_str(&format!(
        "    Meta description   {}\n",
        truncate(page.meta_description.as_deref().unwrap_or("(none)"), 60)
    ));
    out.push_str(&format!(
        "    Desc length        {} chars / {} px\n",
        page.meta_description_length.unwrap_or(0),
        page.meta_description_pixel_width.unwrap_or(0)
    ));
    out.push_str(&format!(
        "    Canonical          {}\n",
        page.canonical.as_deref().unwrap_or("(none)")
    ));
    out.push_str(&format!("    Status             {}\n", page.status));
    out.push_str(&format!(
        "    Response time      {} ms\n",
        page.response_time_ms
    ));
    out.push_str(&format!("    Word count         {}\n", page.word_count));
    out.push_str(&format!(
        "    Readability        {}\n",
        page.readability_score
            .map(|s| format!("{:.1}", s))
            .unwrap_or_else(|| "n/a".to_string())
    ));
    out.push('\n');

    // --- Links & Media ---
    let images_with_alt = page.images.iter().filter(|i| i.alt.is_some()).count();
    out.push_str("  Links & Media\n");
    out.push_str(&format!(
        "    Internal links     {}\n",
        page.internal_links.len()
    ));
    out.push_str(&format!(
        "    External links     {}\n",
        page.external_links.len()
    ));
    out.push_str(&format!(
        "    Images             {} ({} with alt)\n",
        page.images.len(),
        images_with_alt
    ));
    out.push_str(&format!(
        "    Schema types       {}\n",
        if page.schema_types.is_empty() {
            "none".to_string()
        } else {
            page.schema_types.join(", ")
        }
    ));
    out.push('\n');

    // --- Security ---
    out.push_str("  Security\n");
    out.push_str(&format!(
        "    HTTPS              {}\n",
        yes_no(page.is_https)
    ));
    out.push_str(&format!(
        "    HSTS               {}\n",
        yes_no(page.security_headers.has_hsts)
    ));
    out.push_str(&format!(
        "    CSP                {}\n",
        yes_no(page.security_headers.has_csp)
    ));
    out.push_str(&format!(
        "    X-Frame-Options    {}\n",
        yes_no(page.security_headers.has_x_frame_options)
    ));
    out.push('\n');

    // --- Issues ---
    out.push_str(&format!("  Issues ({})\n", issues.len()));
    if issues.is_empty() {
        out.push_str("    None found\n");
    } else {
        for issue in issues {
            let icon = severity_icon(issue.severity);
            out.push_str(&format!("    {} {}\n", icon, issue.display_name));
        }
    }
    out.push('\n');

    out
}

/// Format a side-by-side comparison table of static vs rendered page data.
pub fn format_compare_table(
    url: &str,
    static_page: &PageData,
    rendered_page: &PageData,
    static_issues: &[Issue],
    rendered_issues: &[Issue],
) -> String {
    let mut out = String::new();

    // Header
    out.push_str(&format!("\n  raptor inspect compare  {}\n", url));
    out.push_str(&format!("  {}\n\n", "-".repeat(60)));

    // Table header
    let col_metric = 22;
    let col_val = 16;

    out.push_str(&format!(
        "  {:width_m$} {:width_v$} {:width_v$} {}\n",
        "Metric", "Static", "Rendered", "Delta",
        width_m = col_metric,
        width_v = col_val,
    ));
    out.push_str(&format!(
        "  {}\n",
        "\u{2500}".repeat(col_metric + col_val * 2 + 12)
    ));

    // Rows
    let rows: Vec<(&str, String, String, String)> = vec![
        (
            "Title",
            present_check(static_page.title.is_some()),
            present_check(rendered_page.title.is_some()),
            delta_check(static_page.title.is_some(), rendered_page.title.is_some()),
        ),
        (
            "Meta description",
            present_check(static_page.meta_description.is_some()),
            present_check(rendered_page.meta_description.is_some()),
            delta_check(
                static_page.meta_description.is_some(),
                rendered_page.meta_description.is_some(),
            ),
        ),
        (
            "Word count",
            static_page.word_count.to_string(),
            rendered_page.word_count.to_string(),
            delta_i64(
                static_page.word_count as i64,
                rendered_page.word_count as i64,
            ),
        ),
        (
            "Internal links",
            static_page.internal_links.len().to_string(),
            rendered_page.internal_links.len().to_string(),
            delta_i64(
                static_page.internal_links.len() as i64,
                rendered_page.internal_links.len() as i64,
            ),
        ),
        (
            "External links",
            static_page.external_links.len().to_string(),
            rendered_page.external_links.len().to_string(),
            delta_i64(
                static_page.external_links.len() as i64,
                rendered_page.external_links.len() as i64,
            ),
        ),
        (
            "Images",
            static_page.images.len().to_string(),
            rendered_page.images.len().to_string(),
            delta_i64(
                static_page.images.len() as i64,
                rendered_page.images.len() as i64,
            ),
        ),
        (
            "Schema types",
            static_page.schema_types.len().to_string(),
            rendered_page.schema_types.len().to_string(),
            delta_i64(
                static_page.schema_types.len() as i64,
                rendered_page.schema_types.len() as i64,
            ),
        ),
        (
            "H1 tags",
            static_page.h1.len().to_string(),
            rendered_page.h1.len().to_string(),
            delta_i64(
                static_page.h1.len() as i64,
                rendered_page.h1.len() as i64,
            ),
        ),
        (
            "Issues",
            static_issues.len().to_string(),
            rendered_issues.len().to_string(),
            delta_i64(
                static_issues.len() as i64,
                rendered_issues.len() as i64,
            ),
        ),
    ];

    for (metric, static_val, rendered_val, delta) in &rows {
        out.push_str(&format!(
            "  {:width_m$} {:width_v$} {:width_v$} {}\n",
            metric,
            static_val,
            rendered_val,
            delta,
            width_m = col_metric,
            width_v = col_val,
        ));
    }

    out.push('\n');
    out
}

// ---------------------------------------------------------------------------
// Orchestration
// ---------------------------------------------------------------------------

/// Run an inspect operation against a single URL.
pub async fn run_inspect(
    url: &str,
    mode: InspectMode,
    wait_for: Option<&str>,
    cf_client: Option<&CloudflareClient>,
) -> Result<InspectResult> {
    match mode {
        InspectMode::Static => {
            let (page, issues) = fetch_and_analyze(url).await?;
            Ok(InspectResult {
                url: url.to_string(),
                mode: "static".to_string(),
                page,
                issues,
                static_page: None,
                static_issues: None,
            })
        }
        InspectMode::Rendered => {
            let client = cf_client.ok_or_else(|| {
                anyhow::anyhow!("Cloudflare client required for rendered mode")
            })?;
            let (page, issues) = render_and_analyze(client, url, wait_for).await?;
            Ok(InspectResult {
                url: url.to_string(),
                mode: "rendered".to_string(),
                page,
                issues,
                static_page: None,
                static_issues: None,
            })
        }
        InspectMode::Compare => {
            let client = cf_client.ok_or_else(|| {
                anyhow::anyhow!("Cloudflare client required for compare mode")
            })?;
            let (static_result, rendered_result) = tokio::join!(
                fetch_and_analyze(url),
                render_and_analyze(client, url, wait_for),
            );
            let (static_page, static_issues) = static_result?;
            let (rendered_page, rendered_issues) = rendered_result?;

            Ok(InspectResult {
                url: url.to_string(),
                mode: "compare".to_string(),
                page: rendered_page,
                issues: rendered_issues,
                static_page: Some(static_page),
                static_issues: Some(static_issues),
            })
        }
    }
}

/// Fetch a URL with the local HTTP fetcher, parse, and analyze.
pub async fn fetch_and_analyze(url: &str) -> Result<(PageData, Vec<Issue>)> {
    let fetcher = Fetcher::new("raptor-inspect/0.2", 15);
    let (fetch_result, _redirect_chain) = fetcher.fetch_with_redirects(url, 5).await?;

    let mut page = parse_html(&fetch_result.body, url);
    page.status = fetch_result.status;
    page.response_time_ms = fetch_result.response_time_ms;
    page.content_type = fetch_result.content_type.clone();

    compute_url_metadata(&mut page);
    page.security_headers = extract_security_headers(&fetch_result.headers);

    let issues = analyze_single_page(&page, url);
    Ok((page, issues))
}

/// Render a URL via Cloudflare, parse the result, and analyze.
pub async fn render_and_analyze(
    client: &CloudflareClient,
    url: &str,
    wait_for: Option<&str>,
) -> Result<(PageData, Vec<Issue>)> {
    let html = render_page(client, url, wait_for, None).await?;
    let mut page = parse_html(&html, url);
    page.status = 200;

    compute_url_metadata(&mut page);

    let issues = analyze_single_page(&page, url);
    Ok((page, issues))
}

/// Run all analyzers on a single page and return only issues that reference the given URL.
pub fn analyze_single_page(page: &PageData, url: &str) -> Vec<Issue> {
    let registry = AnalyzerRegistry::default_registry();
    let ctx = AnalysisContext {
        seed_url: url.to_string(),
        domain: extract_domain(url).unwrap_or_default(),
        sitemap_data: None,
        pages: vec![page.clone()],
    };
    let all_issues = registry.run_all(&ctx);

    // Filter to issues that reference this URL (or have no URL filter).
    all_issues
        .into_iter()
        .filter(|issue| {
            issue.urls.is_empty() || issue.urls.iter().any(|u| u.url == url)
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Private helpers
// ---------------------------------------------------------------------------

fn extract_domain(url: &str) -> Option<String> {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}...", &s[..max.saturating_sub(3)])
    }
}

fn yes_no(val: bool) -> &'static str {
    if val {
        "yes"
    } else {
        "no"
    }
}

fn severity_icon(severity: crate::models::issue::Severity) -> &'static str {
    use crate::models::issue::Severity;
    match severity {
        Severity::Critical => "\u{2717}",  // ✗
        Severity::Warning => "\u{26A0}",   // ⚠
        Severity::Info => "\u{2139}",      // ℹ
    }
}

fn present_check(present: bool) -> String {
    if present {
        "\u{2713}".to_string() // ✓
    } else {
        "\u{2717}".to_string() // ✗
    }
}

fn delta_check(static_val: bool, rendered_val: bool) -> String {
    if static_val == rendered_val {
        "-".to_string()
    } else if rendered_val {
        "+".to_string()
    } else {
        "-".to_string()
    }
}

fn delta_i64(static_val: i64, rendered_val: i64) -> String {
    let diff = rendered_val - static_val;
    if diff == 0 {
        "-".to_string()
    } else if diff > 0 {
        format!("+{}", diff)
    } else {
        format!("{}", diff)
    }
}
