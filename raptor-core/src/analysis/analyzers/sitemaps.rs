use crate::analysis::{AnalysisContext, Analyzer};
use crate::models::issue::{Issue, IssueCategory, IssueUrl, Severity};
use std::collections::{HashMap, HashSet};

pub struct SitemapsAnalyzer;

impl Analyzer for SitemapsAnalyzer {
    fn name(&self) -> &str {
        "Sitemaps"
    }
    fn category(&self) -> IssueCategory {
        IssueCategory::Sitemaps
    }
    fn analyze(&self, ctx: &AnalysisContext) -> Vec<Issue> {
        let mut issues = Vec::new();
        match &ctx.sitemap_data {
            None => {
                self.check_no_sitemap_found(&mut issues);
            }
            Some(data) => {
                if data.sitemap_sources.is_empty() {
                    self.check_no_sitemap_found(&mut issues);
                } else {
                    self.check_non_indexable_in_sitemap(ctx, data, &mut issues);
                    self.check_over_50k_urls(data, &mut issues);
                    self.check_over_50mb(data, &mut issues);
                    self.check_urls_not_in_sitemap(ctx, data, &mut issues);
                    self.check_url_in_multiple_sitemaps(data, &mut issues);
                }
            }
        }
        issues
    }
}

impl SitemapsAnalyzer {
    fn check_no_sitemap_found(&self, issues: &mut Vec<Issue>) {
        issues.push(Issue {
            category: IssueCategory::Sitemaps,
            check: "no_sitemap_found".to_string(),
            display_name: "No Sitemap Found".to_string(),
            severity: Severity::Warning,
            description: "No XML sitemap found".to_string(),
            guidance: "An XML sitemap helps search engines discover and crawl your pages efficiently. Create a sitemap.xml and submit it via Google Search Console and Bing Webmaster Tools.".to_string(),
            urls: Vec::new(),
        });
    }

    fn check_non_indexable_in_sitemap(
        &self,
        ctx: &AnalysisContext,
        data: &crate::crawler::sitemaps::SitemapData,
        issues: &mut Vec<Issue>,
    ) {
        let page_map: HashMap<&str, &crate::models::page::PageData> =
            ctx.pages.iter().map(|p| (p.url.as_str(), p)).collect();

        let affected: Vec<IssueUrl> = data
            .sitemap_urls
            .iter()
            .filter_map(|entry| {
                if let Some(page) = page_map.get(entry.url.as_str()) {
                    let has_noindex = page
                        .meta_robots_directives
                        .iter()
                        .any(|d| d.to_lowercase() == "noindex");
                    let is_error = page.status >= 400;
                    if has_noindex || is_error {
                        let reason = if is_error {
                            format!("status {}", page.status)
                        } else {
                            "noindex".to_string()
                        };
                        Some(IssueUrl {
                            url: entry.url.clone(),
                            detail: Some(format!(
                                "Non-indexable ({}) in {}",
                                reason, entry.source_sitemap
                            )),
                        })
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Sitemaps,
                check: "non_indexable_in_sitemap".to_string(),
                display_name: "Non-Indexable in Sitemap".to_string(),
                severity: Severity::Warning,
                description: "Non-indexable URLs found in sitemap".to_string(),
                guidance: "Sitemaps should only contain indexable, 200-status URLs. Remove noindexed pages and error pages from the sitemap to avoid wasting crawl budget.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_over_50k_urls(
        &self,
        data: &crate::crawler::sitemaps::SitemapData,
        issues: &mut Vec<Issue>,
    ) {
        let affected: Vec<IssueUrl> = data
            .sitemap_sources
            .iter()
            .filter(|s| s.url_count > 50_000)
            .map(|s| IssueUrl {
                url: s.url.clone(),
                detail: Some(format!("{} URLs (limit 50,000)", s.url_count)),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Sitemaps,
                check: "over_50k_urls".to_string(),
                display_name: "Sitemap Over 50k URLs".to_string(),
                severity: Severity::Warning,
                description: "Sitemaps exceeding the 50,000 URL limit".to_string(),
                guidance: "The sitemap protocol limits each sitemap file to 50,000 URLs. Split large sitemaps into multiple files and reference them from a sitemap index.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_over_50mb(
        &self,
        data: &crate::crawler::sitemaps::SitemapData,
        issues: &mut Vec<Issue>,
    ) {
        let affected: Vec<IssueUrl> = data
            .sitemap_sources
            .iter()
            .filter(|s| s.size_bytes > 50_000_000)
            .map(|s| IssueUrl {
                url: s.url.clone(),
                detail: Some(format!(
                    "{:.1} MB (limit 50 MB)",
                    s.size_bytes as f64 / 1_000_000.0
                )),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Sitemaps,
                check: "over_50mb".to_string(),
                display_name: "Sitemap Over 50 MB".to_string(),
                severity: Severity::Warning,
                description: "Sitemaps exceeding the 50 MB size limit".to_string(),
                guidance: "The sitemap protocol limits each sitemap file to 50 MB uncompressed. Split large sitemaps into smaller files and reference them from a sitemap index.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_urls_not_in_sitemap(
        &self,
        ctx: &AnalysisContext,
        data: &crate::crawler::sitemaps::SitemapData,
        issues: &mut Vec<Issue>,
    ) {
        let sitemap_urls: HashSet<&str> =
            data.sitemap_urls.iter().map(|e| e.url.as_str()).collect();

        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| (200..300).contains(&p.status) && !sitemap_urls.contains(p.url.as_str()))
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: None,
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Sitemaps,
                check: "urls_not_in_sitemap".to_string(),
                display_name: "Pages Not in Sitemap".to_string(),
                severity: Severity::Info,
                description: "Crawled pages not found in any sitemap".to_string(),
                guidance: "All indexable pages should be included in the XML sitemap. Add these URLs to your sitemap to help search engines discover and crawl them.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_url_in_multiple_sitemaps(
        &self,
        data: &crate::crawler::sitemaps::SitemapData,
        issues: &mut Vec<Issue>,
    ) {
        // Group sitemap entries by URL and find those appearing in multiple sources
        let mut url_sources: HashMap<&str, HashSet<&str>> = HashMap::new();
        for entry in &data.sitemap_urls {
            url_sources
                .entry(entry.url.as_str())
                .or_default()
                .insert(entry.source_sitemap.as_str());
        }

        let affected: Vec<IssueUrl> = url_sources
            .iter()
            .filter(|(_, sources)| sources.len() > 1)
            .map(|(url, sources)| {
                let source_list: Vec<&str> = sources.iter().copied().collect();
                IssueUrl {
                    url: url.to_string(),
                    detail: Some(format!("Found in: {}", source_list.join(", "))),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Sitemaps,
                check: "url_in_multiple_sitemaps".to_string(),
                display_name: "URLs in Multiple Sitemaps".to_string(),
                severity: Severity::Info,
                description: "URLs appearing in multiple sitemaps".to_string(),
                guidance: "While not strictly an error, having the same URL in multiple sitemaps can be redundant. Consider organizing sitemaps so each URL appears in only one file.".to_string(),
                urls: affected,
            });
        }
    }
}
