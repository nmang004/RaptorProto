use raptor_core::analysis::{AnalysisContext, AnalyzerRegistry};
use raptor_core::models::issue::{IssueCategory, Severity};
use raptor_core::models::page::{Heading, LinkData, PageData, SecurityHeaders};
use std::collections::HashMap;

fn make_page(url: &str) -> PageData {
    PageData {
        url: url.to_string(),
        status: 200,
        redirect_chain: None,
        response_time_ms: 100,
        content_type: Some("text/html".to_string()),
        depth: 1,
        title: Some("Test Page Title That Is Long Enough".to_string()),
        meta_description: Some(
            "A test page description that is long enough to pass the minimum length check easily"
                .to_string(),
        ),
        meta_robots: None,
        canonical: Some(url.to_string()),
        h1: vec!["Test Heading".to_string()],
        headings: vec![
            Heading {
                level: 1,
                text: "Test Heading".to_string(),
            },
            Heading {
                level: 2,
                text: "Sub Heading".to_string(),
            },
        ],
        word_count: 500,
        body_text: "This is test body text with enough words to avoid low content warnings. \
            The quick brown fox jumps over the lazy dog. "
            .repeat(10),
        internal_links: Vec::new(),
        external_links: Vec::new(),
        images: Vec::new(),
        schema_types: Vec::new(),
        og_tags: HashMap::new(),
        content_hash: "unique_hash_1".to_string(),
        is_https: true,
        security_headers: SecurityHeaders {
            has_hsts: true,
            has_csp: true,
            has_x_content_type_options: true,
            has_x_frame_options: true,
            has_referrer_policy: true,
            referrer_policy_value: Some("strict-origin-when-cross-origin".to_string()),
        },
        mixed_content: Vec::new(),
        insecure_forms: Vec::new(),
        url_length: url.len() as u32,
        has_parameters: false,
        has_underscores: false,
        has_uppercase: false,
        has_non_ascii: false,
        has_multiple_slashes: false,
        has_repetitive_path: false,
        title_length: Some(35),
        title_pixel_width: None,
        meta_description_length: Some(82),
        meta_description_pixel_width: None,
        title_count: 1,
        meta_description_count: 1,
        title_in_head: true,
        meta_desc_in_head: true,
        canonical_is_relative: false,
        canonical_count: 1,
        canonical_source: None,
        has_self_canonical: true,
        x_robots_tag: None,
        meta_robots_directives: Vec::new(),
        hreflang_tags: Vec::new(),
        pagination: None,
        readability_score: Some(65.0),
        is_soft_404: false,
        structured_data: Vec::new(),
        unsafe_cross_origin_links: Vec::new(),
    }
}

fn make_context(pages: Vec<PageData>) -> AnalysisContext {
    AnalysisContext {
        seed_url: "https://example.com".to_string(),
        domain: "example.com".to_string(),
        sitemap_data: None,
        pages,
    }
}

#[test]
fn test_default_registry_has_14_analyzers() {
    let registry = AnalyzerRegistry::default_registry();
    assert_eq!(registry.analyzer_count(), 14);
}

#[test]
fn test_registry_handles_empty_input() {
    let registry = AnalyzerRegistry::default_registry();
    let ctx = make_context(vec![]);
    let issues = registry.run_all(&ctx);
    // With no pages, only sitemap-level issues can fire (no sitemap found)
    for issue in &issues {
        assert_eq!(
            issue.category,
            IssueCategory::Sitemaps,
            "Only sitemap issues expected with no pages, got: {} ({:?})",
            issue.check,
            issue.category
        );
    }
}

#[test]
fn test_clean_page_has_only_info_issues() {
    let page = make_page("https://example.com/clean");
    let registry = AnalyzerRegistry::default_registry();
    let ctx = make_context(vec![page]);
    let issues = registry.run_all(&ctx);

    // A well-formed page should have no critical or warning issues
    // (only Info-level things like missing security headers, missing structured data)
    let critical = issues
        .iter()
        .filter(|i| i.severity == Severity::Critical)
        .collect::<Vec<_>>();
    let warnings = issues
        .iter()
        .filter(|i| i.severity == Severity::Warning)
        .collect::<Vec<_>>();

    assert!(
        critical.is_empty(),
        "Clean page should have no critical issues, got: {:?}",
        critical
            .iter()
            .map(|i| i.check.as_str())
            .collect::<Vec<_>>()
    );

    // Filter out expected warnings from limited test context:
    // - Sitemaps: no sitemap data in unit test
    // - Links: single-page test naturally has no inbound links (orphan_pages)
    //   and no internal outlinks (no_internal_outlinks)
    let unexpected_warnings: Vec<_> = warnings
        .iter()
        .filter(|i| i.category != IssueCategory::Sitemaps)
        .filter(|i| i.category != IssueCategory::Links)
        .collect();

    assert!(
        unexpected_warnings.is_empty(),
        "Clean page should have no unexpected warnings, got: {:?}",
        unexpected_warnings
            .iter()
            .map(|i| format!("{:?}: {}", i.category, i.check))
            .collect::<Vec<_>>()
    );
}

#[test]
fn test_missing_title_detected() {
    let mut page = make_page("https://example.com/no-title");
    page.title = None;
    page.title_length = None;
    page.title_count = 0;
    page.content_hash = "unique_no_title".to_string();

    let registry = AnalyzerRegistry::default_registry();
    let ctx = make_context(vec![page]);
    let issues = registry.run_all(&ctx);

    let title_issues: Vec<_> = issues
        .iter()
        .filter(|i| i.category == IssueCategory::PageTitles && i.check == "missing")
        .collect();
    assert_eq!(title_issues.len(), 1, "Should detect missing title");
    assert_eq!(title_issues[0].severity, Severity::Warning);
}

#[test]
fn test_broken_internal_link_detected() {
    let mut page = make_page("https://example.com/page");
    page.internal_links = vec![LinkData {
        url: "https://example.com/broken".to_string(),
        anchor: "Broken link".to_string(),
        nofollow: false,
    }];
    page.content_hash = "unique_broken_link".to_string();

    let mut broken = make_page("https://example.com/broken");
    broken.status = 404;
    broken.content_hash = "unique_404_page".to_string();

    let registry = AnalyzerRegistry::default_registry();
    let ctx = make_context(vec![page, broken]);
    let issues = registry.run_all(&ctx);

    let link_issues: Vec<_> = issues
        .iter()
        .filter(|i| i.category == IssueCategory::Links && i.check == "broken_internal")
        .collect();
    assert!(
        !link_issues.is_empty(),
        "Should detect broken internal links"
    );
}

#[test]
fn test_5xx_server_error_detected() {
    let mut page = make_page("https://example.com/error");
    page.status = 500;
    page.content_hash = "unique_500".to_string();

    let registry = AnalyzerRegistry::default_registry();
    let ctx = make_context(vec![page]);
    let issues = registry.run_all(&ctx);

    let error_issues: Vec<_> = issues
        .iter()
        .filter(|i| {
            i.category == IssueCategory::ResponseCodes && i.check == "internal_server_error"
        })
        .collect();
    assert_eq!(error_issues.len(), 1, "Should detect 5xx server error");
    assert_eq!(error_issues[0].severity, Severity::Critical);
}

#[test]
fn test_multiple_pages_with_duplicate_titles() {
    let page_a = make_page("https://example.com/a");
    let mut page_b = make_page("https://example.com/b");
    page_b.content_hash = "unique_hash_2".to_string();
    // Both pages have the same title: "Test Page Title That Is Long Enough"

    let registry = AnalyzerRegistry::default_registry();
    let ctx = make_context(vec![page_a, page_b]);
    let issues = registry.run_all(&ctx);

    let dup_titles: Vec<_> = issues
        .iter()
        .filter(|i| i.category == IssueCategory::PageTitles && i.check == "duplicate")
        .collect();
    assert_eq!(dup_titles.len(), 1, "Should detect duplicate titles");
}
