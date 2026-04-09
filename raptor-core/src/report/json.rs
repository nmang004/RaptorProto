use crate::models::crawl_result::CrawlResult;
use anyhow::{Context, Result};

/// Serialize a CrawlResult to JSON, respecting export settings.
pub fn serialize_crawl_result(result: &CrawlResult) -> Result<String> {
    let mut output = result.clone();

    // Exclude body_text unless explicitly included
    if !output.export_settings.include_body_text {
        for page in &mut output.pages {
            page.body_text = String::new();
        }
    }

    // Summary-only mode: clear pages array
    if output.export_settings.summary_only {
        output.pages = Vec::new();
    }

    let json = if output.export_settings.format == "compact" {
        serde_json::to_string(&output)
    } else {
        serde_json::to_string_pretty(&output)
    };

    json.context("Failed to serialize crawl result to JSON")
}
