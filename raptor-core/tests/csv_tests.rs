use raptor_core::models::config::CrawlConfig;
use raptor_core::models::crawl_result::{
    CrawlIssues, CrawlMetadata, CrawlResult, CrawlSummary, ExportSettings,
};
use raptor_core::models::page::{ImageData, SecurityHeaders};
use std::collections::HashMap;

fn make_test_result() -> CrawlResult {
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
            by_status: HashMap::new(),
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
fn test_csv_header_row() {
    let result = make_test_result();
    let csv = raptor_core::report::csv::generate_csv(&result).unwrap();
    let lines: Vec<&str> = csv.lines().collect();
    assert!(lines[0].starts_with("url,status,title,"));
}

#[test]
fn test_csv_data_row() {
    let result = make_test_result();
    let csv = raptor_core::report::csv::generate_csv(&result).unwrap();
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 2); // header + 1 data row
    assert!(lines[1].contains("https://test.com/"));
    assert!(lines[1].contains("200"));
}

#[test]
fn test_csv_escapes_commas_in_title() {
    let mut result = make_test_result();
    result.pages[0].title = Some("Hello, World".to_string());
    let csv = raptor_core::report::csv::generate_csv(&result).unwrap();
    assert!(csv.contains("\"Hello, World\""));
}

#[test]
fn test_csv_images_missing_alt_count() {
    let mut result = make_test_result();
    result.pages[0].images = vec![
        ImageData {
            src: "/a.jpg".into(),
            alt: Some("ok".into()),
            width: None,
            height: None,
        },
        ImageData {
            src: "/b.jpg".into(),
            alt: None,
            width: None,
            height: None,
        },
    ];
    let csv = raptor_core::report::csv::generate_csv(&result).unwrap();
    let lines: Vec<&str> = csv.lines().collect();
    // data row should contain image count (2) and missing alt count (1)
    assert!(lines[1].contains(",2,1,"));
}
