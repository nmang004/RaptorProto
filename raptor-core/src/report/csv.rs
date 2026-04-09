use crate::models::crawl_result::CrawlResult;
use anyhow::Result;

pub fn generate_csv(result: &CrawlResult) -> Result<String> {
    let mut csv = String::new();

    // Header (22 columns)
    csv.push_str("url,status,title,title_length,meta_description,meta_description_length,");
    csv.push_str("h1_count,h1_text,word_count,response_time_ms,depth,canonical,");
    csv.push_str("is_https,internal_links,external_links,images,images_missing_alt,");
    csv.push_str("has_schema,schema_types,meta_robots,hreflang_count,readability_score\n");

    for page in &result.pages {
        let h1_text = page.h1.join("; ");
        let schema_types = page.schema_types.join("; ");
        let meta_robots = page.meta_robots.as_deref().unwrap_or("");
        let imgs_missing_alt = page.images.iter().filter(|i| i.alt.is_none()).count();
        let readability = page
            .readability_score
            .map(|s| format!("{:.1}", s))
            .unwrap_or_default();

        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            csv_escape(&page.url),
            page.status,
            csv_escape(page.title.as_deref().unwrap_or("")),
            page.title_length.unwrap_or(0),
            csv_escape(page.meta_description.as_deref().unwrap_or("")),
            page.meta_description_length.unwrap_or(0),
            page.h1.len(),
            csv_escape(&h1_text),
            page.word_count,
            page.response_time_ms,
            page.depth,
            csv_escape(page.canonical.as_deref().unwrap_or("")),
            page.is_https,
            page.internal_links.len(),
            page.external_links.len(),
            page.images.len(),
            imgs_missing_alt,
            !page.schema_types.is_empty(),
            csv_escape(&schema_types),
            csv_escape(meta_robots),
            page.hreflang_tags.len(),
            readability,
        ));
    }

    Ok(csv)
}

fn csv_escape(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}
