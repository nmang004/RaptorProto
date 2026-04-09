#[cfg(feature = "cloudflare")]
mod cloudflare_tests {
    use raptor_core::cloudflare::CloudflareClient;

    #[test]
    fn test_from_explicit_credentials() {
        let client = CloudflareClient::new(
            Some("test-account-id".to_string()),
            Some("test-api-token".to_string()),
        );
        assert!(client.is_some());
        let client = client.unwrap();
        assert_eq!(client.account_id(), "test-account-id");
    }

    #[test]
    #[serial_test::serial]
    fn test_missing_credentials_returns_none() {
        let account_backup = std::env::var("CLOUDFLARE_ACCOUNT_ID").ok();
        let token_backup = std::env::var("CLOUDFLARE_API_TOKEN").ok();
        std::env::remove_var("CLOUDFLARE_ACCOUNT_ID");
        std::env::remove_var("CLOUDFLARE_API_TOKEN");

        let client = CloudflareClient::new(None, None);
        assert!(client.is_none());

        if let Some(v) = account_backup { std::env::set_var("CLOUDFLARE_ACCOUNT_ID", v); }
        if let Some(v) = token_backup { std::env::set_var("CLOUDFLARE_API_TOKEN", v); }
    }

    #[test]
    #[serial_test::serial]
    fn test_partial_credentials_returns_none() {
        let token_backup = std::env::var("CLOUDFLARE_API_TOKEN").ok();
        std::env::remove_var("CLOUDFLARE_API_TOKEN");

        let client = CloudflareClient::new(
            Some("test-account-id".to_string()),
            None,
        );
        assert!(client.is_none());

        if let Some(v) = token_backup { std::env::set_var("CLOUDFLARE_API_TOKEN", v); }
    }

    #[test]
    fn test_base_url_format() {
        let client = CloudflareClient::new(
            Some("abc123".to_string()),
            Some("token456".to_string()),
        ).unwrap();
        assert_eq!(
            client.base_url(),
            "https://api.cloudflare.com/client/v4/accounts/abc123/browser-rendering"
        );
    }

    #[test]
    fn test_not_configured_message() {
        let msg = CloudflareClient::not_configured_message();
        assert!(msg.contains("raptor setup cloudflare"));
        assert!(msg.contains("free tier"));
    }
}

#[cfg(feature = "cloudflare")]
mod cf_crawl_tests {
    use raptor_core::cloudflare::crawl::{CrawlJobStatus, CrawlRecord, CrawlRecordStatus, parse_crawl_response, record_to_page_data};

    #[test]
    fn test_parse_job_submission_response() {
        let json = r#"{"success": true, "result": "job-id-123"}"#;
        let parsed: serde_json::Value = serde_json::from_str(json).unwrap();
        let job_id = parsed["result"].as_str().unwrap();
        assert_eq!(job_id, "job-id-123");
    }

    #[test]
    fn test_parse_poll_response_running() {
        let json = r#"{
            "success": true,
            "result": {
                "id": "job-id-123",
                "status": "running",
                "browserSecondsUsed": 34.7,
                "total": 50,
                "finished": 20,
                "records": []
            }
        }"#;
        let status = parse_crawl_response(json).unwrap();
        assert_eq!(status.status, CrawlJobStatus::Running);
        assert_eq!(status.total, 50);
        assert_eq!(status.finished, 20);
        assert!((status.browser_seconds_used - 34.7).abs() < 0.01);
    }

    #[test]
    fn test_parse_poll_response_completed_with_records() {
        let json = r#"{
            "success": true,
            "result": {
                "id": "job-id-123",
                "status": "completed",
                "browserSecondsUsed": 134.7,
                "total": 2,
                "finished": 2,
                "records": [
                    {
                        "url": "https://example.com/",
                        "status": "completed",
                        "html": "<html><head><title>Test</title></head><body><h1>Hello</h1></body></html>",
                        "metadata": {"status": 200, "title": "Test", "url": "https://example.com/"}
                    },
                    {
                        "url": "https://example.com/about",
                        "status": "disallowed",
                        "html": null,
                        "metadata": null
                    }
                ]
            }
        }"#;
        let status = parse_crawl_response(json).unwrap();
        assert_eq!(status.status, CrawlJobStatus::Completed);
        assert_eq!(status.records.len(), 2);
        assert_eq!(status.records[0].status, CrawlRecordStatus::Completed);
        assert_eq!(status.records[0].url, "https://example.com/");
        assert!(status.records[0].html.is_some());
        assert_eq!(status.records[1].status, CrawlRecordStatus::Disallowed);
        assert!(status.records[1].html.is_none());
    }

    #[test]
    fn test_parse_poll_response_errored() {
        let json = r#"{
            "success": true,
            "result": {
                "id": "job-id-456",
                "status": "errored",
                "browserSecondsUsed": 10.0,
                "total": 5,
                "finished": 3,
                "records": []
            }
        }"#;
        let status = parse_crawl_response(json).unwrap();
        assert_eq!(status.status, CrawlJobStatus::Errored);
    }

    #[test]
    fn test_parse_poll_response_cancelled_due_to_timeout() {
        let json = r#"{
            "success": true,
            "result": {
                "id": "job-id-789",
                "status": "cancelled_due_to_timeout",
                "browserSecondsUsed": 600.0,
                "total": 100,
                "finished": 50,
                "records": []
            }
        }"#;
        let status = parse_crawl_response(json).unwrap();
        assert_eq!(status.status, CrawlJobStatus::CancelledDueToTimeout);
    }

    #[test]
    fn test_parse_poll_response_cancelled_due_to_limits() {
        let json = r#"{
            "success": true,
            "result": {
                "id": "job-id-abc",
                "status": "cancelled_due_to_limits",
                "browserSecondsUsed": 300.0,
                "total": 200,
                "finished": 150,
                "records": []
            }
        }"#;
        let status = parse_crawl_response(json).unwrap();
        assert_eq!(status.status, CrawlJobStatus::CancelledDueToLimits);
    }

    #[test]
    fn test_completed_record_to_page_data() {
        let record = CrawlRecord {
            url: "https://example.com/".to_string(),
            status: CrawlRecordStatus::Completed,
            html: Some("<html><head><title>Test Page</title><meta name=\"description\" content=\"A test.\"></head><body><h1>Hello</h1><p>World of testing with enough words.</p></body></html>".to_string()),
            metadata_status: Some(200),
        };

        let page = record_to_page_data(&record).unwrap();
        assert_eq!(page.url, "https://example.com/");
        assert_eq!(page.status, 200);
        assert_eq!(page.title.as_deref(), Some("Test Page"));
        assert_eq!(page.content_type, Some("text/html".to_string()));
    }

    #[test]
    fn test_errored_record_returns_none() {
        let record = CrawlRecord {
            url: "https://example.com/bad".to_string(),
            status: CrawlRecordStatus::Errored,
            html: Some("<html></html>".to_string()),
            metadata_status: Some(500),
        };
        assert!(record_to_page_data(&record).is_none());
    }

    #[test]
    fn test_queued_record_returns_none() {
        let record = CrawlRecord {
            url: "https://example.com/queued".to_string(),
            status: CrawlRecordStatus::Queued,
            html: None,
            metadata_status: None,
        };
        assert!(record_to_page_data(&record).is_none());
    }

    #[test]
    fn test_parse_cursor_as_string() {
        let json = r#"{
            "success": true,
            "result": {
                "id": "job-cursor-str",
                "status": "completed",
                "browserSecondsUsed": 10.0,
                "total": 50,
                "finished": 50,
                "cursor": "abc123next",
                "records": []
            }
        }"#;
        let result = parse_crawl_response(json).unwrap();
        assert_eq!(result.cursor, Some("abc123next".to_string()));
    }

    #[test]
    fn test_parse_cursor_as_number() {
        let json = r#"{
            "success": true,
            "result": {
                "id": "job-cursor-num",
                "status": "completed",
                "browserSecondsUsed": 10.0,
                "total": 50,
                "finished": 50,
                "cursor": 42,
                "records": []
            }
        }"#;
        let result = parse_crawl_response(json).unwrap();
        assert_eq!(result.cursor, Some("42".to_string()));
    }

    #[test]
    fn test_parse_cursor_absent() {
        let json = r#"{
            "success": true,
            "result": {
                "id": "job-no-cursor",
                "status": "completed",
                "browserSecondsUsed": 10.0,
                "total": 5,
                "finished": 5,
                "records": []
            }
        }"#;
        let result = parse_crawl_response(json).unwrap();
        assert_eq!(result.cursor, None);
    }

    #[test]
    fn test_parse_cursor_null() {
        let json = r#"{
            "success": true,
            "result": {
                "id": "job-null-cursor",
                "status": "completed",
                "browserSecondsUsed": 10.0,
                "total": 5,
                "finished": 5,
                "cursor": null,
                "records": []
            }
        }"#;
        let result = parse_crawl_response(json).unwrap();
        assert_eq!(result.cursor, None);
    }
}

#[cfg(feature = "cloudflare")]
mod cf_render_tests {
    use raptor_core::cloudflare::render::parse_render_response;

    #[test]
    fn test_parse_render_response() {
        let json = r#"{"success": true, "result": "<html><body><h1>Rendered</h1></body></html>"}"#;
        let html = parse_render_response(json).unwrap();
        assert!(html.contains("<h1>Rendered</h1>"));
    }
}

#[cfg(feature = "cloudflare")]
mod cf_extract_tests {
    use raptor_core::cloudflare::extract::{seo_preset_schema, parse_extract_response, format_seo_result};

    #[test]
    fn test_seo_preset_schema_has_required_fields() {
        let schema = seo_preset_schema();
        let val: serde_json::Value = serde_json::from_str(&schema).unwrap();
        let props = &val["schema"]["properties"];
        assert!(props["business_name"].is_object());
        assert!(props["phone"].is_object());
        assert!(props["services"].is_object());
        assert!(props["service_areas"].is_object());
    }

    #[test]
    fn test_parse_extract_response() {
        let json = r#"{"success": true, "result": {"business_name": "Joe's Plumbing", "phone": "(713) 555-0147"}}"#;
        let result = parse_extract_response(json).unwrap();
        assert_eq!(result["business_name"], "Joe's Plumbing");
        assert_eq!(result["phone"], "(713) 555-0147");
    }

    #[test]
    fn test_format_seo_result() {
        let json = serde_json::json!({
            "business_name": "Joe's Plumbing",
            "business_type": "Plumber",
            "phone": "(713) 555-0147",
            "services": ["Drain Cleaning", "Water Heater Repair"],
            "service_areas": ["Houston", "Katy"]
        });
        let formatted = format_seo_result(&json);
        assert!(formatted.contains("Joe's Plumbing"));
        assert!(formatted.contains("Plumber"));
        assert!(formatted.contains("(713) 555-0147"));
        assert!(formatted.contains("Drain Cleaning"));
        assert!(formatted.contains("Houston"));
    }
}

#[test]
fn test_crawl_config_default_backend_is_local() {
    let config = raptor_core::CrawlConfig::default();
    assert_eq!(config.backend, "local");
    assert!(config.cf_account_id.is_none());
    assert!(config.cf_api_token.is_none());
    assert!(!config.skip_header_check);
}

#[cfg(feature = "cloudflare")]
mod cf_head_tests {
    use raptor_core::cloudflare::crawl::merge_head_response;

    #[test]
    fn test_merge_head_response_fills_security_headers() {
        let mut page = raptor_core::crawler::parser::parse_html(
            "<html><head><title>Test</title></head><body></body></html>",
            "https://example.com/",
        );
        page.status = 200;
        page.response_time_ms = 0;

        let headers = vec![
            ("strict-transport-security".to_string(), "max-age=31536000".to_string()),
            ("content-security-policy".to_string(), "default-src 'self'".to_string()),
            ("x-frame-options".to_string(), "DENY".to_string()),
        ];

        merge_head_response(&mut page, &headers, 42);

        assert!(page.security_headers.has_hsts);
        assert!(page.security_headers.has_csp);
        assert!(page.security_headers.has_x_frame_options);
        assert_eq!(page.response_time_ms, 42);
    }

    #[test]
    fn test_merge_head_response_with_empty_headers() {
        let mut page = raptor_core::crawler::parser::parse_html(
            "<html><head><title>Test</title></head><body></body></html>",
            "https://example.com/",
        );
        page.status = 200;
        page.response_time_ms = 0;

        merge_head_response(&mut page, &[], 15);

        assert!(!page.security_headers.has_hsts);
        assert!(!page.security_headers.has_csp);
        assert_eq!(page.response_time_ms, 15);
    }
}
