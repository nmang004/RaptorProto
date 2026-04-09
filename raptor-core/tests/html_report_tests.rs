use raptor_core::models::config::CrawlConfig;
use raptor_core::models::crawl_result::{
    CrawlIssues, CrawlMetadata, CrawlResult, CrawlSummary, ExportSettings,
};
use raptor_core::models::page::SecurityHeaders;
use std::collections::HashMap;

fn make_test_result() -> CrawlResult {
    let mut by_status = HashMap::new();
    by_status.insert("200".to_string(), 1);

    CrawlResult {
        raptor_version: "0.1.0".to_string(),
        crawl_metadata: CrawlMetadata {
            domain: "test.com".to_string(),
            seed_url: "https://test.com".to_string(),
            crawl_date: "2026-03-01T00:00:00Z".to_string(),
            duration_ms: 1000,
            pages_discovered: 1,
            pages_crawled: 1,
            pages_skipped_robots: 0,
            pages_errored: 0,
            settings: CrawlConfig::default(),
            backend: "local".to_string(),
        },
        export_settings: ExportSettings::default(),
        pages: vec![raptor_core::PageData {
            url: "https://test.com/".to_string(),
            status: 200,
            body_text: String::new(),
            word_count: 100,
            redirect_chain: None,
            response_time_ms: 150,
            content_type: Some("text/html".to_string()),
            depth: 0,
            title: Some("Test Page".to_string()),
            meta_description: Some("A test page".to_string()),
            meta_robots: None,
            canonical: None,
            h1: vec!["Hello".to_string()],
            headings: vec![],
            internal_links: vec![],
            external_links: vec![],
            images: vec![],
            schema_types: vec![],
            og_tags: HashMap::new(),
            content_hash: "abc".to_string(),
            is_https: true,
            security_headers: SecurityHeaders::default(),
            mixed_content: Vec::new(),
            insecure_forms: Vec::new(),
            url_length: 18,
            has_parameters: false,
            has_underscores: false,
            has_uppercase: false,
            has_non_ascii: false,
            has_multiple_slashes: false,
            has_repetitive_path: false,
            title_length: Some(9),
            title_pixel_width: None,
            meta_description_length: Some(11),
            meta_description_pixel_width: None,
            title_count: 1,
            meta_description_count: 1,
            title_in_head: true,
            meta_desc_in_head: true,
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
        }],
        issues: CrawlIssues { issues: vec![] },
        summary: CrawlSummary {
            total_pages: 1,
            by_status,
            avg_response_time_ms: 150,
            avg_word_count: 100,
            total_internal_links: 0,
            total_external_links: 0,
            total_images: 0,
            images_without_alt: 0,
            pages_with_schema: 0,
            total_issues: 0,
            critical_issues: 0,
            warning_issues: 0,
            info_issues: 0,
            issues_by_category: HashMap::new(),
            health_score: 100,
            grade: "A".to_string(),
            grade_verdict: "Excellent".to_string(),
            response_time_p50_ms: 150,
            response_time_p95_ms: 150,
        },
    }
}

#[test]
fn test_html_report_contains_tabs() {
    let result = make_test_result();
    let html = raptor_core::report::html::render_html_report(&result).unwrap();
    assert!(html.contains("tab-overview"));
    assert!(html.contains("tab-issues"));
    assert!(html.contains("tab-pages"));
    assert!(html.contains("tab-structure"));
}

#[test]
fn test_html_report_contains_health_score() {
    let result = make_test_result();
    let html = raptor_core::report::html::render_html_report(&result).unwrap();
    assert!(html.contains("Health Score"));
    assert!(html.contains("<svg")); // SVG gauge
}

#[test]
fn test_html_report_self_contained() {
    let result = make_test_result();
    let html = raptor_core::report::html::render_html_report(&result).unwrap();
    // No external resource references
    assert!(!html.contains("href=\"http"));
    assert!(!html.contains("src=\"http"));
    assert!(html.contains("<style>")); // CSS is inline
}

#[test]
fn test_html_report_contains_page_data() {
    let result = make_test_result();
    let html = raptor_core::report::html::render_html_report(&result).unwrap();
    assert!(html.contains("https://test.com/"));
    assert!(html.contains("Test Page"));
}

#[test]
fn test_html_report_contains_overview_charts() {
    let result = make_test_result();
    let html = raptor_core::report::html::render_html_report(&result).unwrap();
    // Should contain donut chart and bar chart SVGs
    let svg_count = html.matches("<svg").count();
    assert!(
        svg_count >= 3,
        "Expected at least 3 SVGs (gauge + donut + bar), got {}",
        svg_count
    );
}

#[test]
fn test_html_report_score_breakdown() {
    let result = make_test_result();
    let html = raptor_core::report::html::render_html_report(&result).unwrap();
    // Score breakdown section should be present in overview tab
    assert!(html.contains("score-breakdown"));
    assert!(html.contains("toggleScoreBreakdown"));
}

#[test]
fn test_html_report_structure_tab() {
    let result = make_test_result();
    let html = raptor_core::report::html::render_html_report(&result).unwrap();
    // Structure tab should contain explorer and stats
    assert!(html.contains("structure-stats"));
    assert!(html.contains("structure-explorer"));
    assert!(html.contains("explorer-tree"));
    // Structure tab navigation should exist
    assert!(html.contains("Structure"));
}

#[test]
fn test_html_report_light_theme() {
    let result = make_test_result();
    let html = raptor_core::report::html::render_html_report(&result).unwrap();
    // Light theme colors should be present
    assert!(html.contains("#f8fafc")); // --bg
    assert!(html.contains("#5BB4D4") || html.contains("#5bb4d4")); // mascot/accent
    // Sidebar layout
    assert!(html.contains("sidebar"));
    assert!(html.contains("app-layout"));
    // Fun messages
    assert!(
        html.contains("peak hunting form")
            || html.contains("just a few scratches")
            || html.contains("prehistoric problem")
            || html.contains("sharpen those claws")
            || html.contains("needs some TLC")
    );
}

#[test]
fn test_html_report_has_sidebar_nav() {
    let result = make_test_result();
    let html = raptor_core::report::html::render_html_report(&result).unwrap();
    assert!(html.contains("nav-overview"));
    assert!(html.contains("nav-issues"));
    assert!(html.contains("nav-pages"));
    assert!(html.contains("nav-structure"));
}

#[test]
fn test_html_report_hero_card() {
    let result = make_test_result();
    let html = raptor_core::report::html::render_html_report(&result).unwrap();
    assert!(html.contains("hero-card"));
    assert!(html.contains("hero-score"));
    assert!(html.contains("hero-info"));
    assert!(html.contains("hero-grade"));
    assert!(html.contains("hero-message"));
}

#[test]
fn test_html_report_gauge_animation() {
    let result = make_test_result();
    let html = raptor_core::report::html::render_html_report(&result).unwrap();
    assert!(html.contains("@keyframes gaugeArc"));
    assert!(html.contains("animation: gaugeArc"));
}
