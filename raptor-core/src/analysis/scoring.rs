use crate::models::issue::{Issue, IssueCategory, Severity};
use serde::Serialize;
use std::collections::HashMap;

pub struct HealthGrade {
    pub score: u32,
    pub letter: String,
    pub verdict: String,
    pub color: String,
    pub deductions: Vec<CategoryDeduction>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CategoryDeduction {
    pub category: String,
    pub critical_count: u32,
    pub warning_count: u32,
    pub info_count: u32,
    pub points_deducted: f64,
}

struct CategoryWeight {
    category: IssueCategory,
    critical_per_url: f64,
    critical_cap: f64,
    warning_per_url: f64,
    warning_cap: f64,
    info_per_url: f64,
    info_cap: f64,
}

pub fn compute_health_score(issues: &[Issue]) -> HealthGrade {
    let weights = vec![
        CategoryWeight {
            category: IssueCategory::ResponseCodes,
            critical_per_url: 3.0,
            critical_cap: 30.0,
            warning_per_url: 1.0,
            warning_cap: 10.0,
            info_per_url: 0.1,
            info_cap: 2.0,
        },
        CategoryWeight {
            category: IssueCategory::Security,
            critical_per_url: 1.5,
            critical_cap: 15.0,
            warning_per_url: 0.5,
            warning_cap: 8.0,
            info_per_url: 0.1,
            info_cap: 2.0,
        },
        CategoryWeight {
            category: IssueCategory::Url,
            critical_per_url: 0.0,
            critical_cap: 0.0,
            warning_per_url: 0.5,
            warning_cap: 5.0,
            info_per_url: 0.1,
            info_cap: 2.0,
        },
        CategoryWeight {
            category: IssueCategory::PageTitles,
            critical_per_url: 2.0,
            critical_cap: 20.0,
            warning_per_url: 1.0,
            warning_cap: 10.0,
            info_per_url: 0.1,
            info_cap: 2.0,
        },
        CategoryWeight {
            category: IssueCategory::MetaDescription,
            critical_per_url: 0.0,
            critical_cap: 0.0,
            warning_per_url: 0.75,
            warning_cap: 10.0,
            info_per_url: 0.1,
            info_cap: 2.0,
        },
        CategoryWeight {
            category: IssueCategory::Headings,
            critical_per_url: 0.0,
            critical_cap: 0.0,
            warning_per_url: 0.75,
            warning_cap: 8.0,
            info_per_url: 0.1,
            info_cap: 2.0,
        },
        CategoryWeight {
            category: IssueCategory::Content,
            critical_per_url: 3.0,
            critical_cap: 15.0,
            warning_per_url: 1.0,
            warning_cap: 10.0,
            info_per_url: 0.1,
            info_cap: 2.0,
        },
        CategoryWeight {
            category: IssueCategory::Images,
            critical_per_url: 0.0,
            critical_cap: 0.0,
            warning_per_url: 0.25,
            warning_cap: 5.0,
            info_per_url: 0.1,
            info_cap: 2.0,
        },
        CategoryWeight {
            category: IssueCategory::Canonicals,
            critical_per_url: 3.0,
            critical_cap: 20.0,
            warning_per_url: 1.0,
            warning_cap: 10.0,
            info_per_url: 0.1,
            info_cap: 2.0,
        },
        CategoryWeight {
            category: IssueCategory::Directives,
            critical_per_url: 0.0,
            critical_cap: 0.0,
            warning_per_url: 0.5,
            warning_cap: 5.0,
            info_per_url: 0.1,
            info_cap: 1.0,
        },
        CategoryWeight {
            category: IssueCategory::Hreflang,
            critical_per_url: 0.0,
            critical_cap: 0.0,
            warning_per_url: 0.75,
            warning_cap: 8.0,
            info_per_url: 0.1,
            info_cap: 2.0,
        },
        CategoryWeight {
            category: IssueCategory::Links,
            critical_per_url: 3.0,
            critical_cap: 25.0,
            warning_per_url: 0.5,
            warning_cap: 8.0,
            info_per_url: 0.1,
            info_cap: 2.0,
        },
        CategoryWeight {
            category: IssueCategory::StructuredData,
            critical_per_url: 0.0,
            critical_cap: 0.0,
            warning_per_url: 0.5,
            warning_cap: 5.0,
            info_per_url: 0.1,
            info_cap: 2.0,
        },
        CategoryWeight {
            category: IssueCategory::Sitemaps,
            critical_per_url: 0.0,
            critical_cap: 0.0,
            warning_per_url: 1.0,
            warning_cap: 10.0,
            info_per_url: 0.1,
            info_cap: 2.0,
        },
    ];

    let mut total_deduction = 0.0f64;
    let mut deductions_list = Vec::new();

    for weight in &weights {
        let category_issues: Vec<&Issue> = issues
            .iter()
            .filter(|i| i.category == weight.category)
            .collect();

        let mut category_deduction = 0.0f64;
        let mut critical_count = 0u32;
        let mut warning_count = 0u32;
        let mut info_count = 0u32;

        for severity in [Severity::Critical, Severity::Warning, Severity::Info] {
            let url_count: usize = category_issues
                .iter()
                .filter(|i| i.severity == severity)
                .map(|i| i.urls.len())
                .sum();

            let (per_url, cap) = match severity {
                Severity::Critical => (weight.critical_per_url, weight.critical_cap),
                Severity::Warning => (weight.warning_per_url, weight.warning_cap),
                Severity::Info => (weight.info_per_url, weight.info_cap),
            };

            let deduction = (url_count as f64 * per_url).min(cap);
            category_deduction += deduction;
            total_deduction += deduction;

            match severity {
                Severity::Critical => critical_count = url_count as u32,
                Severity::Warning => warning_count = url_count as u32,
                Severity::Info => info_count = url_count as u32,
            }
        }

        if category_deduction > 0.0 {
            deductions_list.push(CategoryDeduction {
                category: format!("{}", weight.category),
                critical_count,
                warning_count,
                info_count,
                points_deducted: category_deduction,
            });
        }
    }

    let score = (100.0 - total_deduction).max(0.0) as u32;

    let (letter, verdict, color) = match score {
        90..=100 => ("A", "Excellent", "#00b894"),
        80..=89 => ("B", "Good", "#55efc4"),
        70..=79 => ("C", "Needs Work", "#fdcb6e"),
        60..=69 => ("D", "Poor", "#e67e22"),
        _ => ("F", "Critical", "#e17055"),
    };

    HealthGrade {
        score,
        letter: letter.to_string(),
        verdict: verdict.to_string(),
        color: color.to_string(),
        deductions: deductions_list,
    }
}

/// Build category summaries from issues.
pub fn build_category_summaries(
    issues: &[Issue],
) -> HashMap<String, crate::models::crawl_result::CategorySummary> {
    use crate::models::crawl_result::CategorySummary;

    let mut summaries: HashMap<String, CategorySummary> = HashMap::new();

    for issue in issues {
        let key = format!("{}", issue.category);
        let entry = summaries.entry(key).or_insert(CategorySummary {
            total_checks: 0,
            issues_found: 0,
            affected_urls: 0,
            critical: 0,
            warning: 0,
            info: 0,
        });

        entry.issues_found += 1;
        entry.affected_urls += issue.urls.len() as u32;
        match issue.severity {
            Severity::Critical => entry.critical += 1,
            Severity::Warning => entry.warning += 1,
            Severity::Info => entry.info += 1,
        }
    }

    summaries
}

pub fn count_by_severity(issues: &[Issue]) -> (u32, u32, u32) {
    let critical = issues
        .iter()
        .filter(|i| i.severity == Severity::Critical)
        .map(|i| i.urls.len() as u32)
        .sum();
    let warning = issues
        .iter()
        .filter(|i| i.severity == Severity::Warning)
        .map(|i| i.urls.len() as u32)
        .sum();
    let info = issues
        .iter()
        .filter(|i| i.severity == Severity::Info)
        .map(|i| i.urls.len() as u32)
        .sum();
    (critical, warning, info)
}

pub fn compute_percentiles(response_times: &mut [u64]) -> (u32, u32) {
    if response_times.is_empty() {
        return (0, 0);
    }
    response_times.sort();
    let len = response_times.len();
    let p50 = response_times[len / 2] as u32;
    let p95_idx = (len as f64 * 0.95).ceil() as usize - 1;
    let p95 = response_times[p95_idx.min(len - 1)] as u32;
    (p50, p95)
}
