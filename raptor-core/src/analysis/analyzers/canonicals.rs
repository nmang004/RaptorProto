use crate::analysis::{AnalysisContext, Analyzer};
use crate::models::issue::{Issue, IssueCategory, IssueUrl, Severity};
use crate::models::page::CanonicalSource;
use std::collections::HashMap;

pub struct CanonicalsAnalyzer;

impl Analyzer for CanonicalsAnalyzer {
    fn name(&self) -> &str {
        "Canonicals"
    }
    fn category(&self) -> IssueCategory {
        IssueCategory::Canonicals
    }
    fn analyze(&self, ctx: &AnalysisContext) -> Vec<Issue> {
        let mut issues = Vec::new();
        self.check_non_indexable_target(ctx, &mut issues);
        self.check_multiple_conflicting(ctx, &mut issues);
        self.check_canonical_relative(ctx, &mut issues);
        self.check_canonical_mismatch(ctx, &mut issues);
        self.check_missing(ctx, &mut issues);
        self.check_canonicalised(ctx, &mut issues);
        self.check_self_referencing(ctx, &mut issues);
        issues
    }
}

impl CanonicalsAnalyzer {
    fn check_non_indexable_target(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let page_map: HashMap<&str, &crate::models::page::PageData> =
            ctx.pages.iter().map(|p| (p.url.as_str(), p)).collect();

        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| (200..300).contains(&p.status))
            .filter(|p| {
                if let Some(canonical) = &p.canonical {
                    if canonical == &p.url {
                        return false;
                    }
                    if let Some(target) = page_map.get(canonical.as_str()) {
                        let is_error = target.status >= 400;
                        let has_noindex = target
                            .meta_robots_directives
                            .iter()
                            .any(|d| d.to_lowercase() == "noindex");
                        is_error || has_noindex
                    } else {
                        false
                    }
                } else {
                    false
                }
            })
            .map(|p| {
                let canonical = p.canonical.as_ref().unwrap();
                let target = page_map.get(canonical.as_str()).unwrap();
                let reason = if target.status >= 400 {
                    format!("Target status {}", target.status)
                } else {
                    "Target has noindex".to_string()
                };
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("Canonical {} - {}", canonical, reason)),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Canonicals,
                check: "non_indexable_target".to_string(),
                display_name: "Canonical to Non-Indexable".to_string(),
                severity: Severity::Critical,
                description: "Canonical URLs pointing to non-indexable pages".to_string(),
                guidance: "Canonical tags should point to indexable, 200-status pages. Pointing to 4xx/5xx pages or noindexed pages wastes crawl budget and confuses search engines about the preferred URL.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_multiple_conflicting(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| p.canonical_count > 1)
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: Some(format!("{} canonical tags found", p.canonical_count)),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Canonicals,
                check: "multiple_conflicting".to_string(),
                display_name: "Multiple Canonical Tags".to_string(),
                severity: Severity::Warning,
                description: "Pages with multiple canonical tags".to_string(),
                guidance: "Each page should have exactly one canonical tag. Multiple canonical tags confuse search engines about the preferred URL. Remove duplicate canonical tags and keep only one.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_canonical_relative(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| p.canonical_is_relative)
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: Some(format!(
                    "Relative canonical: {}",
                    p.canonical.as_deref().unwrap_or("(unknown)")
                )),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Canonicals,
                check: "canonical_relative".to_string(),
                display_name: "Relative Canonical URLs".to_string(),
                severity: Severity::Warning,
                description: "Pages with relative canonical URLs".to_string(),
                guidance: "Canonical URLs should be absolute (starting with https://) to avoid ambiguity. Relative canonicals may be resolved incorrectly by search engines.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_canonical_mismatch(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| matches!(p.canonical_source, Some(CanonicalSource::Both)))
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: Some("Canonical specified in both HTML and HTTP header".to_string()),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Canonicals,
                check: "canonical_mismatch".to_string(),
                display_name: "Conflicting HTML/HTTP Canonical".to_string(),
                severity: Severity::Warning,
                description: "Pages with canonical in both HTML and HTTP header".to_string(),
                guidance: "Having a canonical specified in both the HTML <link> tag and the HTTP Link header can cause conflicts if they disagree. Use only one method to declare the canonical URL.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_missing(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| (200..300).contains(&p.status) && p.canonical.is_none())
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: None,
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Canonicals,
                check: "missing".to_string(),
                display_name: "Missing Canonical Tag".to_string(),
                severity: Severity::Warning,
                description: "Pages missing a canonical tag".to_string(),
                guidance: "Every indexable page should have a canonical tag (usually self-referencing) to signal the preferred URL to search engines and prevent duplicate content issues.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_canonicalised(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| p.canonical.is_some() && !p.has_self_canonical)
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: Some(format!(
                    "Canonicalised to {}",
                    p.canonical.as_deref().unwrap_or("(unknown)")
                )),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Canonicals,
                check: "canonicalised".to_string(),
                display_name: "Canonicalised to Different URL".to_string(),
                severity: Severity::Info,
                description: "Pages canonicalised to a different URL".to_string(),
                guidance: "These pages declare a different URL as the canonical version. Verify this is intentional and that the canonical target is the correct preferred URL.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_self_referencing(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| p.has_self_canonical)
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: None,
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Canonicals,
                check: "self_referencing".to_string(),
                display_name: "Self-Referencing Canonical".to_string(),
                severity: Severity::Info,
                description: "Pages with self-referencing canonical tags".to_string(),
                guidance: "Self-referencing canonicals are a best practice. They confirm to search engines that this is the preferred version of the URL.".to_string(),
                urls: affected,
            });
        }
    }
}
