use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageData {
    pub url: String,
    pub status: u16,
    pub redirect_chain: Option<Vec<RedirectHop>>,
    pub response_time_ms: u64,
    pub content_type: Option<String>,
    pub depth: u32,
    pub title: Option<String>,
    pub meta_description: Option<String>,
    pub meta_robots: Option<String>,
    pub canonical: Option<String>,
    pub h1: Vec<String>,
    pub headings: Vec<Heading>,
    pub word_count: u32,
    pub body_text: String,
    pub internal_links: Vec<LinkData>,
    pub external_links: Vec<LinkData>,
    pub images: Vec<ImageData>,
    pub schema_types: Vec<String>,
    pub og_tags: HashMap<String, String>,
    pub content_hash: String,

    // Security
    #[serde(default)]
    pub is_https: bool,
    #[serde(default)]
    pub security_headers: SecurityHeaders,
    #[serde(default)]
    pub mixed_content: Vec<String>,
    #[serde(default)]
    pub insecure_forms: Vec<String>,

    // URL metadata
    #[serde(default)]
    pub url_length: u32,
    #[serde(default)]
    pub has_parameters: bool,
    #[serde(default)]
    pub has_underscores: bool,
    #[serde(default)]
    pub has_uppercase: bool,
    #[serde(default)]
    pub has_non_ascii: bool,
    #[serde(default)]
    pub has_multiple_slashes: bool,
    #[serde(default)]
    pub has_repetitive_path: bool,

    // Expanded title/meta
    #[serde(default)]
    pub title_length: Option<u32>,
    #[serde(default)]
    pub title_pixel_width: Option<u32>,
    #[serde(default)]
    pub meta_description_length: Option<u32>,
    #[serde(default)]
    pub meta_description_pixel_width: Option<u32>,
    #[serde(default)]
    pub title_count: u32,
    #[serde(default)]
    pub meta_description_count: u32,
    #[serde(default)]
    pub title_in_head: bool,
    #[serde(default)]
    pub meta_desc_in_head: bool,

    // Canonicals expanded
    #[serde(default)]
    pub canonical_is_relative: bool,
    #[serde(default)]
    pub canonical_count: u32,
    #[serde(default)]
    pub canonical_source: Option<CanonicalSource>,
    #[serde(default)]
    pub has_self_canonical: bool,

    // Directives
    #[serde(default)]
    pub x_robots_tag: Option<String>,
    #[serde(default)]
    pub meta_robots_directives: Vec<String>,

    // Hreflang
    #[serde(default)]
    pub hreflang_tags: Vec<HreflangTag>,

    // Pagination
    #[serde(default)]
    pub pagination: Option<PaginationData>,

    // Content analysis
    #[serde(default)]
    pub readability_score: Option<f32>,
    #[serde(default)]
    pub is_soft_404: bool,

    // Structured data expanded
    #[serde(default)]
    pub structured_data: Vec<StructuredDataBlock>,

    // Link metadata
    #[serde(default)]
    pub unsafe_cross_origin_links: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedirectHop {
    pub status: u16,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Heading {
    pub level: u8,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkData {
    pub url: String,
    pub anchor: String,
    pub nofollow: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageData {
    pub src: String,
    pub alt: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SecurityHeaders {
    pub has_hsts: bool,
    pub has_csp: bool,
    pub has_x_content_type_options: bool,
    pub has_x_frame_options: bool,
    pub has_referrer_policy: bool,
    pub referrer_policy_value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HreflangTag {
    pub lang: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaginationData {
    pub prev: Option<String>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredDataBlock {
    pub format: StructuredDataFormat,
    pub schema_type: Option<String>,
    pub raw: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parse_error: Option<String>,
    #[serde(default)]
    pub missing_required: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StructuredDataFormat {
    JsonLd,
    Microdata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanonicalSource {
    Html,
    HttpHeader,
    Both,
}
