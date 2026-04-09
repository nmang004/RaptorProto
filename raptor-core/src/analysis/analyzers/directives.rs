use crate::analysis::{AnalysisContext, Analyzer};
use crate::models::issue::{Issue, IssueCategory, IssueUrl, Severity};

pub struct DirectivesAnalyzer;

impl Analyzer for DirectivesAnalyzer {
    fn name(&self) -> &str {
        "Directives"
    }
    fn category(&self) -> IssueCategory {
        IssueCategory::Directives
    }
    fn analyze(&self, ctx: &AnalysisContext) -> Vec<Issue> {
        let mut issues = Vec::new();
        self.check_conflicting_directives(ctx, &mut issues);
        self.check_noindex(ctx, &mut issues);
        self.check_nofollow(ctx, &mut issues);
        self.check_none(ctx, &mut issues);
        self.check_nosnippet(ctx, &mut issues);
        self.check_noimageindex(ctx, &mut issues);
        issues
    }
}

impl DirectivesAnalyzer {
    fn check_conflicting_directives(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                let has_meta = !p.meta_robots_directives.is_empty();
                let has_header = p.x_robots_tag.is_some();
                if !has_meta || !has_header {
                    return false;
                }
                // Parse x_robots_tag directives
                let header_directives: Vec<String> = p
                    .x_robots_tag
                    .as_ref()
                    .unwrap()
                    .split(',')
                    .flat_map(|s| s.split_whitespace())
                    .map(|s| s.to_lowercase().trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                let meta_directives: Vec<String> = p
                    .meta_robots_directives
                    .iter()
                    .map(|d| d.to_lowercase())
                    .collect();
                // Check for conflicts: one source has noindex/nofollow and the other doesn't
                let meta_has_noindex = meta_directives.iter().any(|d| d == "noindex");
                let header_has_noindex = header_directives.iter().any(|d| d == "noindex");
                let meta_has_nofollow = meta_directives.iter().any(|d| d == "nofollow");
                let header_has_nofollow = header_directives.iter().any(|d| d == "nofollow");
                (meta_has_noindex != header_has_noindex)
                    || (meta_has_nofollow != header_has_nofollow)
            })
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: Some(format!(
                    "Meta robots: [{}], X-Robots-Tag: {}",
                    p.meta_robots_directives.join(", "),
                    p.x_robots_tag.as_deref().unwrap_or("")
                )),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Directives,
                check: "conflicting_directives".to_string(),
                display_name: "Conflicting Directives".to_string(),
                severity: Severity::Warning,
                description: "Pages with conflicting meta robots and X-Robots-Tag directives"
                    .to_string(),
                guidance: "When meta robots and X-Robots-Tag headers contain conflicting directives, search engines typically apply the most restrictive combination. Align both sources to avoid unintended indexing behavior.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_directive(
        &self,
        ctx: &AnalysisContext,
        issues: &mut Vec<Issue>,
        directive: &str,
        check_name: &str,
        display_name: &str,
        description: &str,
        guidance: &str,
    ) {
        let directive_lower = directive.to_lowercase();
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                p.meta_robots_directives
                    .iter()
                    .any(|d| d.to_lowercase() == directive_lower)
            })
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: Some(format!(
                    "Directives: [{}]",
                    p.meta_robots_directives.join(", ")
                )),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::Directives,
                check: check_name.to_string(),
                display_name: display_name.to_string(),
                severity: Severity::Info,
                description: description.to_string(),
                guidance: guidance.to_string(),
                urls: affected,
            });
        }
    }

    fn check_noindex(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        self.check_directive(
            ctx,
            issues,
            "noindex",
            "noindex",
            "Noindex Pages",
            "Pages with noindex directive",
            "These pages are excluded from search engine indexes. Verify this is intentional, as noindexed pages will not appear in search results.",
        );
    }

    fn check_nofollow(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        self.check_directive(
            ctx,
            issues,
            "nofollow",
            "nofollow",
            "Nofollow Pages",
            "Pages with nofollow directive",
            "Search engines will not follow links on these pages for ranking purposes. Verify this is intentional, as it prevents link equity from flowing through these pages.",
        );
    }

    fn check_none(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        self.check_directive(
            ctx,
            issues,
            "none",
            "none",
            "None Directive (Noindex + Nofollow)",
            "Pages with none directive (equivalent to noindex, nofollow)",
            "The 'none' directive is equivalent to 'noindex, nofollow'. These pages are excluded from search indexes and their links are not followed. Verify this is intentional.",
        );
    }

    fn check_nosnippet(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        self.check_directive(
            ctx,
            issues,
            "nosnippet",
            "nosnippet",
            "Nosnippet Pages",
            "Pages with nosnippet directive",
            "Search engines will not show a text snippet or video preview for these pages in search results. This may reduce click-through rates.",
        );
    }

    fn check_noimageindex(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        self.check_directive(
            ctx,
            issues,
            "noimageindex",
            "noimageindex",
            "Noimageindex Pages",
            "Pages with noimageindex directive",
            "Images on these pages will not be indexed by search engines. Verify this is intentional if the page contains important visual content.",
        );
    }
}
