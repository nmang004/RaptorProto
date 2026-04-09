pub mod analyzers;
pub mod scoring;

use crate::crawler::sitemaps::SitemapData;
use crate::models::issue::Issue;
use crate::models::page::PageData;

/// Context available to all analyzers.
pub struct AnalysisContext {
    pub seed_url: String,
    pub domain: String,
    pub sitemap_data: Option<SitemapData>,
    pub pages: Vec<PageData>,
}

/// Trait implemented by each SEO check category.
pub trait Analyzer {
    fn name(&self) -> &str;
    fn category(&self) -> crate::models::issue::IssueCategory;
    fn analyze(&self, ctx: &AnalysisContext) -> Vec<Issue>;
}

/// Registry that collects and runs all analyzers.
pub struct AnalyzerRegistry {
    analyzers: Vec<Box<dyn Analyzer + Send + Sync>>,
}

impl AnalyzerRegistry {
    pub fn new() -> Self {
        Self {
            analyzers: Vec::new(),
        }
    }

    pub fn register(&mut self, analyzer: Box<dyn Analyzer + Send + Sync>) {
        self.analyzers.push(analyzer);
    }

    pub fn default_registry() -> Self {
        use analyzers::*;
        let mut reg = Self::new();
        reg.register(Box::new(response_codes::ResponseCodesAnalyzer));
        reg.register(Box::new(security::SecurityAnalyzer));
        reg.register(Box::new(url_checks::UrlAnalyzer));
        reg.register(Box::new(page_titles::PageTitlesAnalyzer));
        reg.register(Box::new(meta_description::MetaDescriptionAnalyzer));
        reg.register(Box::new(headings::HeadingsAnalyzer));
        reg.register(Box::new(content::ContentAnalyzer));
        reg.register(Box::new(images::ImagesAnalyzer));
        reg.register(Box::new(canonicals::CanonicalsAnalyzer));
        reg.register(Box::new(directives::DirectivesAnalyzer));
        reg.register(Box::new(hreflang::HreflangAnalyzer));
        reg.register(Box::new(links::LinksAnalyzer));
        reg.register(Box::new(structured_data::StructuredDataAnalyzer));
        reg.register(Box::new(sitemaps::SitemapsAnalyzer));
        reg
    }

    pub fn run_all(&self, ctx: &AnalysisContext) -> Vec<Issue> {
        self.analyzers.iter().flat_map(|a| a.analyze(ctx)).collect()
    }

    pub fn analyzer_count(&self) -> usize {
        self.analyzers.len()
    }
}
