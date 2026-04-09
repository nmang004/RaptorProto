use raptor_core::analysis::scoring::{
    compute_health_score, compute_percentiles, count_by_severity,
};
use raptor_core::models::issue::{Issue, IssueCategory, IssueUrl, Severity};

fn make_issues(category: IssueCategory, severity: Severity, url_count: usize) -> Issue {
    Issue {
        category,
        check: "test_check".to_string(),
        display_name: "Test".to_string(),
        severity,
        description: "Test issue".to_string(),
        guidance: "Fix it".to_string(),
        urls: (0..url_count)
            .map(|i| IssueUrl {
                url: format!("/page-{}", i),
                detail: None,
            })
            .collect(),
    }
}

#[test]
fn test_perfect_score() {
    let grade = compute_health_score(&[]);
    assert_eq!(grade.score, 100);
    assert_eq!(grade.letter, "A");
    assert_eq!(grade.verdict, "Excellent");
}

#[test]
fn test_critical_links_deduct() {
    // Links: critical_per_url = 3.0, cap = 25.0
    let issues = vec![make_issues(IssueCategory::Links, Severity::Critical, 5)];
    let grade = compute_health_score(&issues);
    // 100 - (5 * 3.0) = 85
    assert_eq!(grade.score, 85);
    assert_eq!(grade.letter, "B");
}

#[test]
fn test_deduction_caps_at_category_limit() {
    // Links: 20 critical * 3.0 = 60, capped at 25.0
    let issues = vec![make_issues(IssueCategory::Links, Severity::Critical, 20)];
    let grade = compute_health_score(&issues);
    assert_eq!(grade.score, 75); // 100 - 25 (capped)
    assert_eq!(grade.letter, "C");
}

#[test]
fn test_multiple_categories_compound() {
    // ResponseCodes critical: 5 * 3.0 = 15, cap 30 → 15
    // Links warning: 10 * 0.5 = 5, cap 8 → 5
    let issues = vec![
        make_issues(IssueCategory::ResponseCodes, Severity::Critical, 5),
        make_issues(IssueCategory::Links, Severity::Warning, 10),
    ];
    let grade = compute_health_score(&issues);
    // 100 - 15 - 5 = 80
    assert_eq!(grade.score, 80);
    assert_eq!(grade.letter, "B");
}

#[test]
fn test_floor_at_zero() {
    // Saturate multiple categories to drive score low
    let issues = vec![
        make_issues(IssueCategory::ResponseCodes, Severity::Critical, 100), // cap 30
        make_issues(IssueCategory::Links, Severity::Critical, 100),         // cap 25
        make_issues(IssueCategory::Canonicals, Severity::Critical, 100),    // cap 20
        make_issues(IssueCategory::PageTitles, Severity::Critical, 100),    // cap 20
        make_issues(IssueCategory::Content, Severity::Critical, 100),       // cap 15
    ];
    let grade = compute_health_score(&issues);
    // 100 - 30 - 25 - 20 - 20 - 15 = -10 → 0
    assert_eq!(grade.score, 0);
    assert_eq!(grade.letter, "F");
    assert_eq!(grade.verdict, "Critical");
}

#[test]
fn test_info_issues_minimal_impact() {
    // Info issues: 0.1 per URL, cap 2.0 per category
    let issues = vec![
        make_issues(IssueCategory::Security, Severity::Info, 50),
        make_issues(IssueCategory::Url, Severity::Info, 50),
    ];
    let grade = compute_health_score(&issues);
    // Each: 50 * 0.1 = 5.0, capped at 2.0 → total = 4.0
    assert_eq!(grade.score, 96);
    assert_eq!(grade.letter, "A");
}

#[test]
fn test_percentiles_empty() {
    let (p50, p95) = compute_percentiles(&mut vec![]);
    assert_eq!(p50, 0);
    assert_eq!(p95, 0);
}

#[test]
fn test_percentiles_single() {
    let (p50, p95) = compute_percentiles(&mut vec![100]);
    assert_eq!(p50, 100);
    assert_eq!(p95, 100);
}

#[test]
fn test_percentiles_sorted() {
    let mut times: Vec<u64> = (1..=100).collect();
    let (p50, p95) = compute_percentiles(&mut times);
    assert_eq!(p50, 51); // index 50 of 1..=100
    assert_eq!(p95, 95);
}

#[test]
fn test_severity_counts() {
    let issues = vec![
        make_issues(IssueCategory::Links, Severity::Critical, 2),
        make_issues(IssueCategory::Links, Severity::Warning, 3),
        make_issues(IssueCategory::Links, Severity::Info, 1),
    ];

    let (critical, warning, info) = count_by_severity(&issues);
    assert_eq!(critical, 2);
    assert_eq!(warning, 3);
    assert_eq!(info, 1);
}

#[test]
fn test_deductions_populated() {
    let issues = vec![
        make_issues(IssueCategory::Links, Severity::Critical, 5),
        make_issues(IssueCategory::PageTitles, Severity::Warning, 3),
    ];
    let grade = compute_health_score(&issues);
    assert_eq!(grade.deductions.len(), 2);
    assert!(grade.deductions.iter().any(|d| d.category == "Links"));
    assert!(grade.deductions.iter().any(|d| d.category == "Page Titles"));
}
