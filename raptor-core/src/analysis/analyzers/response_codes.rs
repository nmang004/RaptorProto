use crate::analysis::{AnalysisContext, Analyzer};
use crate::models::issue::{Issue, IssueCategory, IssueUrl, Severity};

pub struct ResponseCodesAnalyzer;

impl Analyzer for ResponseCodesAnalyzer {
    fn name(&self) -> &str {
        "Response Codes"
    }
    fn category(&self) -> IssueCategory {
        IssueCategory::ResponseCodes
    }
    fn analyze(&self, ctx: &AnalysisContext) -> Vec<Issue> {
        let mut issues = Vec::new();
        self.check_internal_server_error(ctx, &mut issues);
        self.check_internal_client_error(ctx, &mut issues);
        self.check_internal_redirect_loop(ctx, &mut issues);
        self.check_internal_no_response(ctx, &mut issues);
        self.check_internal_redirect_chain(ctx, &mut issues);
        self.check_internal_redirect(ctx, &mut issues);
        issues
    }
}

impl ResponseCodesAnalyzer {
    fn check_internal_server_error(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| (500..600).contains(&p.status))
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: Some(format!("Status {}", p.status)),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::ResponseCodes,
                check: "internal_server_error".to_string(),
                display_name: "5xx Server Errors".to_string(),
                severity: Severity::Critical,
                description: "Pages returning 5xx server errors".to_string(),
                guidance: "Server errors indicate the web server is failing to process requests. Investigate the server logs and fix the underlying issues causing these errors.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_internal_client_error(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| (400..500).contains(&p.status))
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: Some(format!("Status {}", p.status)),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::ResponseCodes,
                check: "internal_client_error".to_string(),
                display_name: "4xx Client Errors".to_string(),
                severity: Severity::Critical,
                description: "Pages returning 4xx client errors".to_string(),
                guidance: "Client errors such as 404 Not Found indicate broken or missing pages. Remove or update any internal links pointing to these URLs, or restore the missing content.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_internal_redirect_loop(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                if let Some(chain) = &p.redirect_chain {
                    chain.iter().any(|hop| hop.url == p.url)
                } else {
                    false
                }
            })
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: Some("Redirect chain loops back to the same URL".to_string()),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::ResponseCodes,
                check: "internal_redirect_loop".to_string(),
                display_name: "Redirect Loops".to_string(),
                severity: Severity::Critical,
                description: "Pages caught in redirect loops".to_string(),
                guidance: "Redirect loops prevent search engines and users from accessing the page. Review the redirect rules and ensure each URL resolves to a final destination without looping.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_internal_no_response(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| p.status == 0)
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: Some("No response (timeout or DNS failure)".to_string()),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::ResponseCodes,
                check: "internal_no_response".to_string(),
                display_name: "No Response".to_string(),
                severity: Severity::Critical,
                description: "Pages that returned no response".to_string(),
                guidance: "A status code of 0 typically means the server did not respond at all, due to a DNS resolution failure, connection timeout, or network error. Verify the server is reachable and DNS records are correct.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_internal_redirect_chain(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                p.redirect_chain
                    .as_ref()
                    .map_or(false, |chain| chain.len() >= 2)
            })
            .map(|p| {
                let chain = p.redirect_chain.as_ref().unwrap();
                let hops: Vec<String> = chain.iter().map(|h| h.url.clone()).collect();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("{} hops: {}", chain.len(), hops.join(" -> "))),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::ResponseCodes,
                check: "internal_redirect_chain".to_string(),
                display_name: "Long Redirect Chains".to_string(),
                severity: Severity::Warning,
                description: "Pages with long redirect chains (2+ hops)".to_string(),
                guidance: "Long redirect chains slow down page loading and waste crawl budget. Update internal links to point directly to the final destination URL.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_internal_redirect(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| (300..400).contains(&p.status))
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: Some(format!("Status {}", p.status)),
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::ResponseCodes,
                check: "internal_redirect".to_string(),
                display_name: "3xx Redirects".to_string(),
                severity: Severity::Info,
                description: "Pages returning 3xx redirects".to_string(),
                guidance: "While redirects are sometimes necessary, they add latency. Where possible, update internal links to point to the final destination URL directly.".to_string(),
                urls: affected,
            });
        }
    }
}
