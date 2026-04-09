use crate::analysis::{AnalysisContext, Analyzer};
use crate::models::issue::{Issue, IssueCategory, IssueUrl, Severity};
use std::collections::{HashMap, HashSet};

pub struct HreflangAnalyzer;

impl Analyzer for HreflangAnalyzer {
    fn name(&self) -> &str {
        "Hreflang"
    }
    fn category(&self) -> IssueCategory {
        IssueCategory::Hreflang
    }
    fn analyze(&self, ctx: &AnalysisContext) -> Vec<Issue> {
        let mut issues = Vec::new();
        self.check_missing_return_links(ctx, &mut issues);
        self.check_incorrect_lang_codes(ctx, &mut issues);
        self.check_non_200_urls(ctx, &mut issues);
        self.check_non_canonical_urls(ctx, &mut issues);
        self.check_noindex_urls(ctx, &mut issues);
        self.check_multiple_entries(ctx, &mut issues);
        self.check_missing_self_reference(ctx, &mut issues);
        self.check_missing_x_default(ctx, &mut issues);
        issues
    }
}

fn is_valid_lang_code(code: &str) -> bool {
    if code == "x-default" {
        return true;
    }
    let parts: Vec<&str> = code.split('-').collect();
    match parts.len() {
        1 => parts[0].len() == 2 && parts[0].chars().all(|c| c.is_ascii_lowercase()),
        2 => {
            parts[0].len() == 2
                && parts[0].chars().all(|c| c.is_ascii_lowercase())
                && parts[1].len() == 2
        }
        _ => false,
    }
}

impl HreflangAnalyzer {
    fn check_missing_return_links(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let page_map: HashMap<&str, &crate::models::page::PageData> =
            ctx.pages.iter().map(|p| (p.url.as_str(), p)).collect();

        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| !p.hreflang_tags.is_empty())
            .filter(|p| {
                p.hreflang_tags.iter().any(|tag| {
                    if tag.url == p.url {
                        return false; // skip self-references
                    }
                    if let Some(target_page) = page_map.get(tag.url.as_str()) {
                        // Check if target page has a hreflang pointing back
                        !target_page.hreflang_tags.iter().any(|t| t.url == p.url)
                    } else {
                        false // target not crawled, can't verify
                    }
                })
            })
            .map(|p| {
                let missing: Vec<String> = p
                    .hreflang_tags
                    .iter()
                    .filter(|tag| {
                        if tag.url == p.url {
                            return false;
                        }
                        if let Some(target_page) = page_map.get(tag.url.as_str()) {
                            !target_page.hreflang_tags.iter().any(|t| t.url == p.url)
                        } else {
                            false
                        }
                    })
                    .map(|tag| format!("{} ({})", tag.url, tag.lang))
                    .collect();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("Missing return links from: {}", missing.join(", "))),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Hreflang,
                check: "missing_return_links".to_string(),
                display_name: "Missing Return Links".to_string(),
                severity: Severity::Warning,
                description: "Hreflang tags without reciprocal return links".to_string(),
                guidance: "Hreflang annotations must be reciprocal. If page A declares page B as an alternate language version, page B must also declare page A. Add the missing return hreflang tags.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_incorrect_lang_codes(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                p.hreflang_tags
                    .iter()
                    .any(|tag| !is_valid_lang_code(&tag.lang))
            })
            .map(|p| {
                let invalid: Vec<String> = p
                    .hreflang_tags
                    .iter()
                    .filter(|tag| !is_valid_lang_code(&tag.lang))
                    .map(|tag| format!("\"{}\"", tag.lang))
                    .collect();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("Invalid language codes: {}", invalid.join(", "))),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Hreflang,
                check: "incorrect_lang_codes".to_string(),
                display_name: "Invalid Language Codes".to_string(),
                severity: Severity::Warning,
                description: "Hreflang tags with invalid language codes".to_string(),
                guidance: "Language codes must be a valid ISO 639-1 code (e.g., 'en'), optionally followed by an ISO 3166-1 alpha-2 region code (e.g., 'en-US'), or 'x-default'. Fix the invalid language codes.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_non_200_urls(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let status_map: HashMap<&str, u16> = ctx
            .pages
            .iter()
            .map(|p| (p.url.as_str(), p.status))
            .collect();

        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| !p.hreflang_tags.is_empty())
            .filter(|p| {
                p.hreflang_tags.iter().any(|tag| {
                    status_map
                        .get(tag.url.as_str())
                        .map_or(false, |&s| s != 200)
                })
            })
            .map(|p| {
                let bad: Vec<String> = p
                    .hreflang_tags
                    .iter()
                    .filter_map(|tag| {
                        status_map.get(tag.url.as_str()).and_then(|&s| {
                            if s != 200 {
                                Some(format!("{} (status {})", tag.url, s))
                            } else {
                                None
                            }
                        })
                    })
                    .collect();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("Non-200 targets: {}", bad.join(", "))),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Hreflang,
                check: "non_200_urls".to_string(),
                display_name: "Hreflang to Non-200 Pages".to_string(),
                severity: Severity::Warning,
                description: "Hreflang tags pointing to non-200 status pages".to_string(),
                guidance: "Hreflang alternate URLs should return a 200 status code. Non-200 pages (redirects, errors) confuse search engines about the correct alternate version. Update hreflang tags to point to the final, accessible URLs.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_non_canonical_urls(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let page_map: HashMap<&str, &crate::models::page::PageData> =
            ctx.pages.iter().map(|p| (p.url.as_str(), p)).collect();

        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| !p.hreflang_tags.is_empty())
            .filter(|p| {
                p.hreflang_tags.iter().any(|tag| {
                    if let Some(target) = page_map.get(tag.url.as_str()) {
                        // Target has a canonical that points elsewhere
                        target
                            .canonical
                            .as_ref()
                            .map_or(false, |c| c != &target.url)
                    } else {
                        false
                    }
                })
            })
            .map(|p| {
                let bad: Vec<String> = p
                    .hreflang_tags
                    .iter()
                    .filter_map(|tag| {
                        page_map.get(tag.url.as_str()).and_then(|target| {
                            target.canonical.as_ref().and_then(|c| {
                                if c != &target.url {
                                    Some(format!("{} (canonical: {})", tag.url, c))
                                } else {
                                    None
                                }
                            })
                        })
                    })
                    .collect();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("Non-canonical targets: {}", bad.join(", "))),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Hreflang,
                check: "non_canonical_urls".to_string(),
                display_name: "Hreflang to Non-Canonical".to_string(),
                severity: Severity::Warning,
                description: "Hreflang tags pointing to non-canonical pages".to_string(),
                guidance: "Hreflang tags should point to canonical URLs. If the target page has a different canonical URL, search engines may ignore the hreflang annotation. Update hreflang tags to use the canonical versions.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_noindex_urls(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let page_map: HashMap<&str, &crate::models::page::PageData> =
            ctx.pages.iter().map(|p| (p.url.as_str(), p)).collect();

        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| !p.hreflang_tags.is_empty())
            .filter(|p| {
                p.hreflang_tags.iter().any(|tag| {
                    if let Some(target) = page_map.get(tag.url.as_str()) {
                        target
                            .meta_robots_directives
                            .iter()
                            .any(|d| d.to_lowercase() == "noindex")
                    } else {
                        false
                    }
                })
            })
            .map(|p| {
                let bad: Vec<String> = p
                    .hreflang_tags
                    .iter()
                    .filter(|tag| {
                        page_map.get(tag.url.as_str()).map_or(false, |target| {
                            target
                                .meta_robots_directives
                                .iter()
                                .any(|d| d.to_lowercase() == "noindex")
                        })
                    })
                    .map(|tag| tag.url.clone())
                    .collect();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("Noindexed targets: {}", bad.join(", "))),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Hreflang,
                check: "noindex_urls".to_string(),
                display_name: "Hreflang to Noindex Pages".to_string(),
                severity: Severity::Warning,
                description: "Hreflang tags pointing to noindexed pages".to_string(),
                guidance: "Hreflang alternate URLs should be indexable. Pointing to noindexed pages means the alternate version won't appear in search results. Either remove the noindex directive from the target or remove the hreflang annotation.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_multiple_entries(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                let mut seen = HashSet::new();
                p.hreflang_tags
                    .iter()
                    .any(|tag| !seen.insert(tag.lang.to_lowercase()))
            })
            .map(|p| {
                let mut counts: HashMap<String, u32> = HashMap::new();
                for tag in &p.hreflang_tags {
                    *counts.entry(tag.lang.to_lowercase()).or_insert(0) += 1;
                }
                let dupes: Vec<String> = counts
                    .iter()
                    .filter(|(_, &count)| count > 1)
                    .map(|(lang, count)| format!("{} ({}x)", lang, count))
                    .collect();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("Duplicate language codes: {}", dupes.join(", "))),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Hreflang,
                check: "multiple_entries".to_string(),
                display_name: "Duplicate Language Entries".to_string(),
                severity: Severity::Warning,
                description: "Pages with duplicate hreflang language codes".to_string(),
                guidance: "Each language/region code should appear only once in a page's hreflang annotations. Duplicate entries confuse search engines about which URL to use for that language. Remove duplicate entries.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_missing_self_reference(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                !p.hreflang_tags.is_empty() && !p.hreflang_tags.iter().any(|tag| tag.url == p.url)
            })
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: None,
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Hreflang,
                check: "missing_self_reference".to_string(),
                display_name: "Missing Self-Reference".to_string(),
                severity: Severity::Info,
                description: "Pages with hreflang tags but no self-referencing entry".to_string(),
                guidance: "Each page with hreflang annotations should include a self-referencing entry for its own language/region. This helps search engines confirm the page's language assignment.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_missing_x_default(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                !p.hreflang_tags.is_empty()
                    && !p
                        .hreflang_tags
                        .iter()
                        .any(|tag| tag.lang.to_lowercase() == "x-default")
            })
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: None,
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Hreflang,
                check: "missing_x_default".to_string(),
                display_name: "Missing x-default".to_string(),
                severity: Severity::Info,
                description: "Pages with hreflang tags but no x-default entry".to_string(),
                guidance: "Include an x-default hreflang entry to specify the fallback page for users whose language/region doesn't match any of the declared alternates.".to_string(),
                urls: affected,
            });
        }
    }
}
