use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrawlConfig {
    pub seed_url: String,
    pub max_depth: u32,
    pub max_pages: u32,
    pub concurrency: u32,
    pub delay_ms: u64,
    pub user_agent: String,
    pub ignore_robots: bool,
    pub follow_subdomains: bool,
    pub timeout_seconds: u64,
    pub generate_html: bool,
    pub output_path: Option<String>,
    pub json_compact: bool,
    pub include_body_text: bool,
    pub summary_only: bool,
    pub generate_csv: bool,
    pub backend: String,
    #[serde(skip_serializing)]
    pub cf_account_id: Option<String>,
    #[serde(skip_serializing)]
    pub cf_api_token: Option<String>,
    pub skip_header_check: bool,
}

impl Default for CrawlConfig {
    fn default() -> Self {
        Self {
            seed_url: String::new(),
            max_depth: 10,
            max_pages: 500,
            concurrency: 3,
            delay_ms: 250,
            user_agent: "Raptor/0.1.0 (SEO audit tool)".to_string(),
            ignore_robots: false,
            follow_subdomains: false,
            timeout_seconds: 15,
            generate_html: true,
            output_path: None,
            json_compact: false,
            include_body_text: false,
            summary_only: false,
            generate_csv: false,
            backend: "local".to_string(),
            cf_account_id: None,
            cf_api_token: None,
            skip_header_check: false,
        }
    }
}
