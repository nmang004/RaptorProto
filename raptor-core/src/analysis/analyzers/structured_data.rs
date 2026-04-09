use crate::analysis::{AnalysisContext, Analyzer};
use crate::models::issue::{Issue, IssueCategory, IssueUrl, Severity};
use std::collections::HashSet;

pub struct StructuredDataAnalyzer;

impl Analyzer for StructuredDataAnalyzer {
    fn name(&self) -> &str {
        "Structured Data"
    }
    fn category(&self) -> IssueCategory {
        IssueCategory::StructuredData
    }
    fn analyze(&self, ctx: &AnalysisContext) -> Vec<Issue> {
        let mut issues = Vec::new();
        self.check_parse_errors(ctx, &mut issues);
        self.check_missing_required(ctx, &mut issues);
        self.check_multiple_conflicting(ctx, &mut issues);
        self.check_missing(ctx, &mut issues);
        issues
    }
}

impl StructuredDataAnalyzer {
    fn check_parse_errors(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| p.structured_data.iter().any(|sd| sd.parse_error.is_some()))
            .map(|p| {
                let errors: Vec<String> = p
                    .structured_data
                    .iter()
                    .filter_map(|sd| sd.parse_error.as_ref().map(|e| e.clone()))
                    .collect();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("Parse errors: {}", errors.join("; "))),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::StructuredData,
                check: "parse_errors".to_string(),
                display_name: "Schema Parse Errors".to_string(),
                severity: Severity::Warning,
                description: "Pages with structured data parse errors".to_string(),
                guidance: "Structured data with parse errors will be ignored by search engines. Fix the JSON-LD or microdata syntax errors to ensure rich results can be generated.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_missing_required(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                p.structured_data
                    .iter()
                    .any(|sd| !sd.missing_required.is_empty())
            })
            .map(|p| {
                let missing: Vec<String> = p
                    .structured_data
                    .iter()
                    .filter(|sd| !sd.missing_required.is_empty())
                    .map(|sd| {
                        format!(
                            "{}: [{}]",
                            sd.schema_type.as_deref().unwrap_or("unknown"),
                            sd.missing_required.join(", ")
                        )
                    })
                    .collect();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("Missing required fields: {}", missing.join("; "))),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::StructuredData,
                check: "missing_required".to_string(),
                display_name: "Missing Required Fields".to_string(),
                severity: Severity::Warning,
                description: "Structured data missing required fields".to_string(),
                guidance: "Missing required fields prevent structured data from qualifying for rich results. Add the required properties to satisfy schema.org requirements.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_multiple_conflicting(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| {
                if p.structured_data.len() < 2 {
                    return false;
                }
                let types: HashSet<&str> = p
                    .structured_data
                    .iter()
                    .filter_map(|sd| sd.schema_type.as_deref())
                    .collect();
                types.len() > 1
            })
            .map(|p| {
                let types: Vec<String> = p
                    .structured_data
                    .iter()
                    .filter_map(|sd| sd.schema_type.clone())
                    .collect();
                IssueUrl {
                    url: p.url.clone(),
                    detail: Some(format!("Schema types: {}", types.join(", "))),
                }
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::StructuredData,
                check: "multiple_conflicting".to_string(),
                display_name: "Multiple Schema Types".to_string(),
                severity: Severity::Info,
                description: "Pages with multiple different structured data types".to_string(),
                guidance: "Multiple structured data types on one page is valid but may indicate conflicting or redundant markup. Verify each schema type is appropriate for the page content.".to_string(),
                urls: affected,
            });
        }
    }

    fn check_missing(&self, ctx: &AnalysisContext, issues: &mut Vec<Issue>) {
        let affected: Vec<IssueUrl> = ctx
            .pages
            .iter()
            .filter(|p| (200..300).contains(&p.status) && p.structured_data.is_empty())
            .map(|p| IssueUrl {
                url: p.url.clone(),
                detail: None,
            })
            .collect();
        if !affected.is_empty() {
            issues.push(Issue {
                category: IssueCategory::StructuredData,
                check: "missing".to_string(),
                display_name: "No Structured Data".to_string(),
                severity: Severity::Info,
                description: "Pages without any structured data".to_string(),
                guidance: "Structured data helps search engines understand page content and can enable rich results. Consider adding JSON-LD structured data appropriate to your content type.".to_string(),
                urls: affected,
            });
        }
    }
}
