use raptor_core::models::config::CrawlConfig;
use raptor_core::models::CrawlEvent;
use tokio::sync::mpsc;

/// Integration test: crawl example.com and verify the output schema.
#[tokio::test]
async fn test_crawl_example_com_produces_valid_output() {
    let config = CrawlConfig {
        seed_url: "https://example.com".to_string(),
        max_depth: 2,
        max_pages: 5,
        concurrency: 2,
        delay_ms: 100,
        user_agent: "Raptor/0.1.0 (integration test)".to_string(),
        ignore_robots: false,
        follow_subdomains: false,
        timeout_seconds: 10,
        generate_html: false,
        output_path: None,
        json_compact: false,
        include_body_text: false,
        summary_only: false,
        generate_csv: false,
        backend: "local".to_string(),
        cf_account_id: None,
        cf_api_token: None,
        skip_header_check: false,
    };

    let (event_tx, mut event_rx) = mpsc::channel::<CrawlEvent>(64);

    // Spawn event consumer to prevent channel backup
    let event_handle = tokio::spawn(async move {
        let mut got_started = false;
        let mut got_completed = false;
        while let Some(event) = event_rx.recv().await {
            match event {
                CrawlEvent::Started { .. } => got_started = true,
                CrawlEvent::Completed { .. } => got_completed = true,
                _ => {}
            }
        }
        (got_started, got_completed)
    });

    let result = raptor_core::crawler::crawl(config, event_tx).await;
    assert!(result.is_ok(), "Crawl should succeed: {:?}", result.err());

    let crawl_result = result.unwrap();

    // Verify metadata
    assert_eq!(crawl_result.raptor_version, "0.2.0");
    assert_eq!(crawl_result.crawl_metadata.domain, "example.com");
    assert!(crawl_result.crawl_metadata.duration_ms > 0);
    assert!(crawl_result.crawl_metadata.pages_crawled > 0);

    // Verify pages
    assert!(!crawl_result.pages.is_empty());
    let first_page = &crawl_result.pages[0];
    assert!(!first_page.url.is_empty());
    assert!(first_page.status > 0);

    // Verify summary
    assert!(crawl_result.summary.total_pages > 0);

    // Verify JSON serialization
    let json = raptor_core::report::json::serialize_crawl_result(&crawl_result);
    assert!(json.is_ok(), "JSON serialization should succeed");
    let json_str = json.unwrap();
    assert!(json_str.contains("\"raptor_version\""));
    assert!(json_str.contains("\"crawl_metadata\""));
    assert!(json_str.contains("\"pages\""));
    assert!(json_str.contains("\"issues\""));
    assert!(json_str.contains("\"summary\""));

    // Verify JSON parses back
    let parsed: serde_json::Value = serde_json::from_str(&json_str).expect("JSON should parse");
    assert!(parsed.is_object());
    assert!(parsed["crawl_metadata"]["domain"].as_str() == Some("example.com"));

    // Verify new summary fields
    assert!(!crawl_result.summary.grade.is_empty());
    assert!(!crawl_result.summary.grade_verdict.is_empty());
    // health_score is 0-100, grade is computed
    assert!(crawl_result.summary.health_score <= 100);

    // Verify export_settings is present in JSON
    assert!(json_str.contains("\"export_settings\""));
    assert!(json_str.contains("\"health_score\""));
    assert!(json_str.contains("\"grade\""));
    assert!(json_str.contains("\"response_time_p50_ms\""));
    assert!(json_str.contains("\"response_time_p95_ms\""));

    // Verify CSV generation
    let csv = raptor_core::report::csv::generate_csv(&crawl_result);
    assert!(csv.is_ok(), "CSV generation should succeed");
    let csv_str = csv.unwrap();
    assert!(csv_str.starts_with("url,status,"));

    // Verify HTML report generation
    let html = raptor_core::report::html::render_html_report(&crawl_result);
    assert!(html.is_ok(), "HTML report should render");
    let html_str = html.unwrap();
    assert!(html_str.contains("tab-overview"));
    assert!(html_str.contains("score-breakdown")); // score breakdown section
    assert!(html_str.contains("tab-structure")); // structure tab
    assert!(html_str.contains("structure-stats")); // structure stats bar

    // Check events were received
    let (got_started, got_completed) = event_handle.await.unwrap();
    assert!(got_started, "Should have received Started event");
    assert!(got_completed, "Should have received Completed event");
}
