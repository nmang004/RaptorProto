use crate::analysis::{AnalysisContext, Analyzer};
use crate::models::issue::{Issue, IssueCategory, IssueUrl, Severity};
use std::collections::{HashMap, HashSet};

pub struct LinksAnalyzer;

impl Analyzer for LinksAnalyzer {
    fn name(&self) -> &str {
        "Links"
    }
    fn category(&self) -> IssueCategory {
        IssueCategory::Links
    }
    fn analyze(&self, ctx: &AnalysisContext) -> Vec<Issue> {
        let mut issues = Vec::new();
        self.check_broken_internal(ctx, &mut issues);
        self.check_localhost_outlinks(ctx, &mut issues);
        self.check_orphan_pages(ctx, &mut issues);
        self.check_no_internal_outlinks(ctx, &mut issues);
        self.check_no_anchor_text(ctx, &mut issues);
        self.check_non_descriptive_anchor(ctx, &mut issues);
        self.check_internal_nofollow(ctx, &mut issues);
        self.check_high_crawl_depth(ctx, &mut issues);
        self.check_high_external_outlinks(ctx, &mut issues);
        issues
    }
}

const NON_DESCRIPTIVE_ANCHORS: &[&str] = &[
    "click here",
    "read more",
    "learn more",
    "here",
    "link",
    "more",
    "continue",
    "click",
    "this",
];

impl LinksAnalyzer {
    fn check_broken_internal(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let status_map: HashMap<&str, u16> = ctx
            .pages
            .iter()
            .map(|p| (p.url.as_str(), p.status))
            .collect();

        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| (200..300).contains(&p.status))
            .filter(|p| {
                p.internal_links.iter().any(|link| {
                    status_map
                        .get(link.url.as_str())
                        .map_or(false, |&s| s >= 400)
                })
            })
            .map(|p| {
                let broken: Vec<String> = p
                    .internal_links
                    .iter()
                    .filter_map(|link| {
                        status_map.get(link.url.as_str()).and_then(|&s| {
                            if s >= 400 {
                                Some(format!("{} (status {})", link.url, s))
                            } else {
                                None
                            }
                        })
                    })
                    .collect();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("Broken links: {}", broken.join(", "))),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Links,
                check: "broken_internal".to_string(),
                display_name: "Broken Internal Links".to_string(),
                severity: Severity::Critical,
                description: "Pages with broken internal links".to_string(),
                guidance: "Broken internal links hurt user experience and waste crawl budget. Update or remove links pointing to 4xx/5xx pages, or restore the missing target pages.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_localhost_outlinks(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                let mut all_links = p.internal_links.iter().chain(p.external_links.iter());
                all_links
                    .any(|link| link.url.contains("localhost") || link.url.contains("127.0.0.1"))
            })
            .map(|p| {
                let localhost_links: Vec<String> = p
                    .internal_links
                    .iter()
                    .chain(p.external_links.iter())
                    .filter(|link| link.url.contains("localhost") || link.url.contains("127.0.0.1"))
                    .map(|link| link.url.clone())
                    .collect();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("Localhost links: {}", localhost_links.join(", "))),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Links,
                check: "localhost_outlinks".to_string(),
                display_name: "Localhost Links".to_string(),
                severity: Severity::Warning,
                description: "Pages linking to localhost or 127.0.0.1".to_string(),
                guidance: "Links to localhost or 127.0.0.1 are development artifacts that should not appear on production sites. Replace these with the correct production URLs.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_orphan_pages(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        // Build set of all URLs that receive at least one internal link
        let mut linked_urls: HashSet<&str> = HashSet::new();
        for page in &ctx.pages {
            for link in &page.internal_links {
                linked_urls.insert(link.url.as_str());
            }
        }

        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                (200..300).contains(&p.status)
                    && p.depth > 0 // not the seed URL
                    && !linked_urls.contains(p.url.as_str())
            })
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: Some(format!("Depth {}, no incoming internal links", p.depth)),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Links,
                check: "orphan_pages".to_string(),
                display_name: "Orphan Pages".to_string(),
                severity: Severity::Warning,
                description: "Orphan pages with no internal links pointing to them".to_string(),
                guidance: "Orphan pages are difficult for search engines and users to discover. Add internal links from relevant pages to ensure these pages are accessible through site navigation.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_no_internal_outlinks(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| (200..300).contains(&p.status) && p.internal_links.is_empty())
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: None,
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Links,
                check: "no_internal_outlinks".to_string(),
                display_name: "No Internal Outlinks".to_string(),
                severity: Severity::Warning,
                description: "Pages with no internal outgoing links".to_string(),
                guidance: "Pages without internal links are dead ends that prevent users and crawlers from navigating to other parts of the site. Add relevant internal links to improve site structure.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_no_anchor_text(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                (200..300).contains(&p.status)
                    && p.internal_links
                        .iter()
                        .any(|link| link.anchor.trim().is_empty())
            })
            .map(|p| {
                let empty_count = p
                    .internal_links
                    .iter()
                    .filter(|link| link.anchor.trim().is_empty())
                    .count();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("{} link(s) with empty anchor text", empty_count)),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Links,
                check: "no_anchor_text".to_string(),
                display_name: "Empty Anchor Text".to_string(),
                severity: Severity::Info,
                description: "Internal links with empty anchor text".to_string(),
                guidance: "Anchor text helps search engines understand the context of the linked page. Add descriptive anchor text to internal links instead of leaving them empty.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_non_descriptive_anchor(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                (200..300).contains(&p.status)
                    && p.internal_links.iter().any(|link| {
                        let lower = link.anchor.trim().to_lowercase();
                        NON_DESCRIPTIVE_ANCHORS.contains(&lower.as_str())
                    })
            })
            .map(|p| {
                let bad: Vec<String> = p
                    .internal_links
                    .iter()
                    .filter(|link| {
                        let lower = link.anchor.trim().to_lowercase();
                        NON_DESCRIPTIVE_ANCHORS.contains(&lower.as_str())
                    })
                    .map(|link| format!("\"{}\" -> {}", link.anchor, link.url))
                    .collect();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("Non-descriptive anchors: {}", bad.join(", "))),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Links,
                check: "non_descriptive_anchor".to_string(),
                display_name: "Non-Descriptive Anchors".to_string(),
                severity: Severity::Info,
                description: "Internal links with non-descriptive anchor text".to_string(),
                guidance: "Generic anchor text like 'click here' or 'read more' provides no context to search engines. Use descriptive anchor text that indicates the topic of the destination page.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_internal_nofollow(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                (200..300).contains(&p.status) && p.internal_links.iter().any(|link| link.nofollow)
            })
            .map(|p| {
                let nofollow_links: Vec<String> = p
                    .internal_links
                    .iter()
                    .filter(|link| link.nofollow)
                    .map(|link| link.url.clone())
                    .collect();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!(
                        "{} nofollow link(s): {}",
                        nofollow_links.len(),
                        nofollow_links.join(", ")
                    )),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Links,
                check: "internal_nofollow".to_string(),
                display_name: "Internal Nofollow Links".to_string(),
                severity: Severity::Info,
                description: "Internal links with nofollow attribute".to_string(),
                guidance: "Using nofollow on internal links prevents link equity from flowing to those pages. Remove nofollow from internal links unless there is a specific reason to restrict crawling.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_high_crawl_depth(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| p.depth > 4)
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: Some(format!("Depth {}", p.depth)),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Links,
                check: "high_crawl_depth".to_string(),
                display_name: "High Crawl Depth (4+)".to_string(),
                severity: Severity::Info,
                description: "Pages with a crawl depth greater than 4".to_string(),
                guidance: "Pages buried deep in the site structure are harder for search engines to discover and may receive less crawl priority. Improve internal linking to bring important pages closer to the homepage.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_high_external_outlinks(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| p.external_links.len() > 100)
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: Some(format!("{} external links", p.external_links.len())),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Links,
                check: "high_external_outlinks".to_string(),
                display_name: "Excessive External Links".to_string(),
                severity: Severity::Info,
                description: "Pages with more than 100 external outgoing links".to_string(),
                guidance: "Excessive external links may dilute page authority and can appear spammy. Review and reduce the number of external links, keeping only those relevant to the content.".to_string(),
                urls: affected,
            });
        }
    }
}
