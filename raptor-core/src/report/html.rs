use crate::crawler::detect_js_rendering;
use crate::models::crawl_result::CrawlResult;
use crate::report::svg;
use anyhow::{Context, Result};
use minijinja::{context, Environment};
use std::collections::HashMap;

const CSS: &str = include_str!("../../../templates/styles/report.css");
const TEMPLATE: &str = include_str!("../../../templates/report.html");
const HEADER_TEMPLATE: &str = include_str!("../../../templates/components/header.html");
const OVERVIEW_TEMPLATE: &str = include_str!("../../../templates/components/tab-overview.html");
const ISSUES_TEMPLATE: &str = include_str!("../../../templates/components/tab-issues.html");
const PAGES_TEMPLATE: &str = include_str!("../../../templates/components/tab-pages.html");
const STRUCTURE_TEMPLATE: &str = include_str!("../../../templates/components/tab-structure.html");
const MASCOT_SVG: &str = include_str!("../../../templates/mascot.svg");

fn score_message(score: u32) -> &'static str {
    match score {
        90..=100 => "This site is in peak hunting form",
        80..=89 => "Looking strong — just a few scratches",
        70..=79 => "Some work needed to sharpen those claws",
        60..=69 => "This raptor needs some TLC",
        _ => "Houston, we have a prehistoric problem",
    }
}

fn empty_message(domain: &str) -> &'static str {
    let messages: &[&str] = &[
        "No issues here — this raptor's done hunting",
        "All clear! Nothing but tumbleweeds",
        "Clean as a fossil in a museum",
        "Zero issues? You're a natural predator",
    ];
    let hash: usize = domain.bytes().map(|b| b as usize).sum();
    messages[hash % messages.len()]
}

fn clean_message(category: &str) -> &'static str {
    let messages: &[&str] = &[
        "No issues found — looking sharp!",
        "This territory is well-defended",
        "All checks passed — impressive!",
        "Nothing to report — carry on!",
    ];
    let hash: usize = category.bytes().map(|b| b as usize).sum();
    messages[hash % messages.len()]
}

/// Render the crawl result as a self-contained HTML report.
pub fn render_html_report(result: &CrawlResult) -> Result<String> {
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| minijinja::AutoEscape::None);

    env.add_template("report", TEMPLATE)
        .context("Failed to load report template")?;
    env.add_template("header", HEADER_TEMPLATE)
        .context("Failed to load header template")?;
    env.add_template("tab-overview", OVERVIEW_TEMPLATE)
        .context("Failed to load overview template")?;
    env.add_template("tab-issues", ISSUES_TEMPLATE)
        .context("Failed to load issues template")?;
    env.add_template("tab-pages", PAGES_TEMPLATE)
        .context("Failed to load pages template")?;
    env.add_template("tab-structure", STRUCTURE_TEMPLATE)
        .context("Failed to load structure template")?;

    // Format duration and date
    let duration = format!("{:.1}s", result.crawl_metadata.duration_ms as f64 / 1000.0);
    let crawl_date = &result.crawl_metadata.crawl_date[..10];

    // Backend detection
    let backend = &result.crawl_metadata.backend;

    // JS rendering detection (for local backend warning)
    let (js_detection_warning, js_detection_count, js_detection_total) =
        if backend != "cloudflare" {
            match detect_js_rendering(&result.pages) {
                Some((count, total)) => (true, count, total),
                None => (false, 0, 0),
            }
        } else {
            (false, 0, 0)
        };

    // Render header
    let header_html = env.get_template("header")?.render(context! {
        domain => result.crawl_metadata.domain,
        crawl_date => crawl_date,
        duration => duration,
        total_pages => result.summary.total_pages,
        mascot_svg => MASCOT_SVG,
        total_issues => result.summary.total_issues,
        backend => backend,
    })?;

    // Render tab content
    let tab_overview_html = render_overview_tab(
        &env,
        result,
        backend,
        js_detection_warning,
        js_detection_count,
        js_detection_total,
    )?;
    let tab_issues_html = render_issues_tab(&env, result)?;
    let tab_pages_html = render_pages_tab(&env, result)?;
    let tab_structure_html = render_structure_tab(&env, result)?;
    let tab_scripts = render_tab_scripts(result);

    // Render main template
    let rendered = env.get_template("report")?.render(context! {
        css => CSS,
        domain => result.crawl_metadata.domain,
        header_html => header_html,
        total_issues => result.summary.total_issues,
        tab_overview_html => tab_overview_html,
        tab_issues_html => tab_issues_html,
        tab_pages_html => tab_pages_html,
        tab_structure_html => tab_structure_html,
        tab_scripts => tab_scripts,
    })?;

    Ok(rendered)
}

fn render_overview_tab(
    env: &Environment,
    result: &CrawlResult,
    backend: &str,
    js_detection_warning: bool,
    js_detection_count: usize,
    js_detection_total: usize,
) -> Result<String> {
    // Compute the health score color from the grade
    let score_color = match result.summary.health_score {
        90..=100 => "#10b981",
        80..=89 => "#10b981",
        70..=79 => "#f59e0b",
        60..=69 => "#f97316",
        _ => "#ef4444",
    };

    // Generate SVG charts
    let score_gauge = svg::render_score_gauge(
        result.summary.health_score,
        &result.summary.grade,
        score_color,
    );

    // Compute deductions for score breakdown
    let grade = crate::analysis::scoring::compute_health_score(&result.issues.issues);
    let deductions_ctx: Vec<minijinja::Value> = grade
        .deductions
        .iter()
        .map(|d| {
            context! {
                category => d.category.clone(),
                critical => d.critical_count,
                warning => d.warning_count,
                info => d.info_count,
                points => format!("{:.1}", d.points_deducted),
            }
        })
        .collect();
    let total_deducted: f64 = grade.deductions.iter().map(|d| d.points_deducted).sum();

    // Status distribution donut
    let total = result.summary.total_pages.max(1) as f64;
    let mut count_2xx: u32 = 0;
    let mut count_3xx: u32 = 0;
    let mut count_4xx: u32 = 0;
    let mut count_5xx: u32 = 0;
    for (status_str, &count) in &result.summary.by_status {
        if let Ok(status) = status_str.parse::<u16>() {
            match status {
                200..=299 => count_2xx += count,
                300..=399 => count_3xx += count,
                400..=499 => count_4xx += count,
                500..=599 => count_5xx += count,
                _ => {}
            }
        }
    }

    let mut donut_segments: Vec<(f64, &str, &str)> = Vec::new();
    if count_2xx > 0 {
        donut_segments.push((count_2xx as f64 / total * 100.0, "2xx", "#10b981"));
    }
    if count_3xx > 0 {
        donut_segments.push((count_3xx as f64 / total * 100.0, "3xx", "#f59e0b"));
    }
    if count_4xx > 0 {
        donut_segments.push((count_4xx as f64 / total * 100.0, "4xx", "#ef4444"));
    }
    if count_5xx > 0 {
        donut_segments.push((count_5xx as f64 / total * 100.0, "5xx", "#f97316"));
    }
    if donut_segments.is_empty() {
        donut_segments.push((100.0, "2xx", "#10b981"));
    }
    let donut_chart = svg::render_donut_chart(&donut_segments, result.summary.total_pages);

    // Response time buckets
    let mut fast = 0u32;
    let mut moderate = 0u32;
    let mut slow = 0u32;
    let mut very_slow = 0u32;
    for page in &result.pages {
        match page.response_time_ms {
            0..=199 => fast += 1,
            200..=499 => moderate += 1,
            500..=999 => slow += 1,
            _ => very_slow += 1,
        }
    }
    let bar_buckets: Vec<(String, u32, &str)> = vec![
        ("0-200ms".to_string(), fast, "#10b981"),
        ("200-500ms".to_string(), moderate, "#f59e0b"),
        ("500-1000ms".to_string(), slow, "#f97316"),
        ("1000ms+".to_string(), very_slow, "#ef4444"),
    ];
    let bar_chart = svg::render_bar_chart(&bar_buckets);

    // Response time color
    let response_color = match result.summary.avg_response_time_ms {
        0..=299 => "green",
        300..=599 => "yellow",
        _ => "red",
    };

    // Top 3 issues from the new Issue model
    let mut top_issues: Vec<minijinja::Value> = Vec::new();
    {
        use crate::models::issue::Severity;

        let mut issue_entries: Vec<(&str, &str, &str, usize, &str)> = result
            .issues
            .issues
            .iter()
            .map(|issue| {
                let sev = match issue.severity {
                    Severity::Critical => "critical",
                    Severity::Warning => "warning",
                    Severity::Info => "info",
                };
                (
                    sev,
                    issue.display_name.as_str(),
                    issue.check.as_str(),
                    issue.urls.len(),
                    issue.description.as_str(),
                )
            })
            .filter(|(_, _, _, count, _)| *count > 0)
            .collect();

        issue_entries.sort_by(|a, b| {
            let sev_order = |s: &str| match s {
                "critical" => 0,
                "warning" => 1,
                _ => 2,
            };
            sev_order(a.0).cmp(&sev_order(b.0)).then(b.3.cmp(&a.3))
        });

        for (severity, display_name, _check, count, why) in issue_entries.into_iter().take(3) {
            top_issues.push(context! {
                severity => severity,
                display_name => display_name,
                count => count,
                why => why,
            });
        }
    }

    let mascot_mood = if result.summary.health_score >= 70 { "happy" } else { "concerned" };

    let rendered = env.get_template("tab-overview")?.render(context! {
        score_gauge => score_gauge,
        score_color => score_color,
        grade_verdict => result.summary.grade_verdict,
        fun_verdict => score_message(result.summary.health_score),
        mascot_mood => mascot_mood,
        donut_chart => donut_chart,
        total_pages => result.summary.total_pages,
        pages_discovered => result.crawl_metadata.pages_discovered,
        pages_errored => result.crawl_metadata.pages_errored,
        avg_response_time => result.summary.avg_response_time_ms,
        response_color => response_color,
        p50 => result.summary.response_time_p50_ms,
        p95 => result.summary.response_time_p95_ms,
        total_issues => result.summary.total_issues,
        critical_issues => result.summary.critical_issues,
        warning_issues => result.summary.warning_issues,
        info_issues => result.summary.info_issues,
        avg_word_count => result.summary.avg_word_count,
        top_issues => top_issues,
        bar_chart => bar_chart,
        deductions => deductions_ctx,
        total_deducted => format!("{:.1}", total_deducted),
        has_deductions => !grade.deductions.is_empty(),
        health_score => result.summary.health_score,
        backend => backend,
        js_detection_warning => js_detection_warning,
        js_detection_count => js_detection_count,
        js_detection_total => js_detection_total,
    })?;

    Ok(rendered)
}

fn render_issues_tab(env: &Environment, result: &CrawlResult) -> Result<String> {
    use crate::models::issue::{IssueCategory, Severity};

    // Define category display order and names
    let category_order = [
        (IssueCategory::ResponseCodes, "Response Codes"),
        (IssueCategory::Security, "Security"),
        (IssueCategory::Url, "URL"),
        (IssueCategory::PageTitles, "Page Titles"),
        (IssueCategory::MetaDescription, "Meta Description"),
        (IssueCategory::Headings, "Headings"),
        (IssueCategory::Content, "Content"),
        (IssueCategory::Images, "Images"),
        (IssueCategory::Canonicals, "Canonicals"),
        (IssueCategory::Directives, "Directives"),
        (IssueCategory::Hreflang, "Hreflang"),
        (IssueCategory::Links, "Links"),
        (IssueCategory::StructuredData, "Structured Data"),
        (IssueCategory::Sitemaps, "Sitemaps"),
    ];

    let category_descriptions: &[&str] = &[
        "HTTP status codes, redirects, and server errors across crawled pages",
        "HTTPS usage, security headers, mixed content, and cross-origin safety",
        "URL structure, length, encoding, and SEO-friendly formatting",
        "Title tag presence, uniqueness, length, and pixel width for SERP display",
        "Meta description presence, uniqueness, and length for SERP snippets",
        "Heading hierarchy (H1-H6), uniqueness, and semantic structure",
        "Page content quality, duplicate detection, and thin content identification",
        "Image alt text, dimensions, and accessibility compliance",
        "Canonical tag presence, self-referencing, and consistency",
        "Robots directives (meta robots, X-Robots-Tag) and crawl control",
        "International targeting tags, language codes, and return link validation",
        "Internal/external link health, orphan pages, and crawl coverage",
        "Schema.org markup, JSON-LD validation, and required field checks",
        "Sitemap presence, URL coverage, and consistency with crawled pages",
    ];

    let mut categories: Vec<minijinja::Value> = Vec::new();

    for (idx, (cat, display_name)) in category_order.iter().enumerate() {
        let mut cat_issues: Vec<_> = result
            .issues
            .issues
            .iter()
            .filter(|i| &i.category == cat && !i.urls.is_empty())
            .collect();

        cat_issues.sort_by(|a, b| {
            a.severity
                .cmp(&b.severity)
                .then(b.urls.len().cmp(&a.urls.len()))
        });

        let issue_count: usize = cat_issues.iter().map(|i| i.urls.len()).sum();
        let has_critical = cat_issues.iter().any(|i| i.severity == Severity::Critical);
        let has_warning = cat_issues.iter().any(|i| i.severity == Severity::Warning);

        let status = if has_critical {
            "critical"
        } else if has_warning {
            "warning"
        } else if !cat_issues.is_empty() {
            "info"
        } else {
            "clean"
        };

        let checks: Vec<minijinja::Value> = cat_issues
            .iter()
            .map(|issue| {
                let severity = match issue.severity {
                    Severity::Critical => "critical",
                    Severity::Warning => "warning",
                    Severity::Info => "info",
                };

                let domain = &result.crawl_metadata.domain;
                let items: Vec<minijinja::Value> = issue
                    .urls
                    .iter()
                    .map(|u| {
                        let path = u
                            .url
                            .replace(&format!("https://{}", domain), "")
                            .replace(&format!("http://{}", domain), "");
                        let path = if path.is_empty() {
                            "/".to_string()
                        } else {
                            path
                        };

                        context! {
                            path => path,
                            full_url => u.url.clone(),
                            detail => u.detail.clone(),
                        }
                    })
                    .collect();

                context! {
                    severity => severity,
                    display_name => issue.display_name,
                    count => issue.urls.len(),
                    why => issue.description,
                    fix => issue.guidance,
                    items => items,
                }
            })
            .collect();

        let cat_id = format!("{}", cat).replace(' ', "_").to_lowercase();
        let cat_name = *display_name;

        categories.push(context! {
            id => cat_id,
            name => cat_name,
            description => category_descriptions[idx],
            status => status,
            issue_count => issue_count,
            checks_count => cat_issues.len(),
            checks => checks,
            clean_msg => clean_message(cat_name),
        });
    }

    let rendered = env.get_template("tab-issues")?.render(context! {
        critical_issues => result.summary.critical_issues,
        warning_issues => result.summary.warning_issues,
        info_issues => result.summary.info_issues,
        categories => categories,
        empty_msg => empty_message(&result.crawl_metadata.domain),
    })?;

    Ok(rendered)
}

fn render_pages_tab(env: &Environment, result: &CrawlResult) -> Result<String> {
    use crate::models::issue::Severity;

    // Build per-page issue counts and detail lists
    let mut page_issues: HashMap<String, (u32, u32, u32)> = HashMap::new();
    let mut page_issue_details: HashMap<String, Vec<(String, String)>> = HashMap::new();

    for issue in &result.issues.issues {
        let sev_str = match issue.severity {
            Severity::Critical => "critical",
            Severity::Warning => "warning",
            Severity::Info => "info",
        };
        for u in &issue.urls {
            let entry = page_issues.entry(u.url.clone()).or_insert((0, 0, 0));
            match issue.severity {
                Severity::Critical => entry.0 += 1,
                Severity::Warning => entry.1 += 1,
                Severity::Info => entry.2 += 1,
            }
            page_issue_details
                .entry(u.url.clone())
                .or_default()
                .push((issue.display_name.clone(), sev_str.to_string()));
        }
    }

    let pages: Vec<minijinja::Value> = result
        .pages
        .iter()
        .map(|p| {
            let status_class = match p.status {
                200..=299 => "2xx",
                300..=399 => "3xx",
                400..=499 => "4xx",
                _ => "5xx",
            };
            let link_count = p.internal_links.len() + p.external_links.len();
            let og_display = if p.og_tags.is_empty() {
                "—".to_string()
            } else {
                p.og_tags
                    .iter()
                    .map(|(k, v)| format!("{}: {}", k, v))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let redirect_display = format_redirect_chain(&p.redirect_chain);
            context! {
                url => p.url,
                status => p.status,
                status_class => status_class,
                title => p.title.as_deref().unwrap_or("—"),
                meta_description => p.meta_description.as_deref().unwrap_or("—"),
                h1 => if p.h1.is_empty() { "—".to_string() } else { p.h1.join(", ") },
                canonical => p.canonical.as_deref().unwrap_or("—"),
                schema_types => if p.schema_types.is_empty() { "—".to_string() } else { p.schema_types.join(", ") },
                og_tags_display => og_display,
                word_count => p.word_count,
                internal_link_count => p.internal_links.len(),
                external_link_count => p.external_links.len(),
                image_count => p.images.len(),
                images_no_alt => p.images.iter().filter(|i| i.alt.is_none()).count(),
                link_count => link_count,
                response_time_ms => p.response_time_ms,
                depth => p.depth,
                content_type => p.content_type.as_deref().unwrap_or("—"),
                has_redirect => p.redirect_chain.is_some(),
                redirect_chain_display => redirect_display,
                // Issue indicators
                issue_critical => page_issues.get(&p.url).map(|c| c.0).unwrap_or(0),
                issue_warning => page_issues.get(&p.url).map(|c| c.1).unwrap_or(0),
                issue_info => page_issues.get(&p.url).map(|c| c.2).unwrap_or(0),
                has_issues => page_issues.get(&p.url).map(|c| c.0 + c.1 + c.2 > 0).unwrap_or(false),
                issue_badges => {
                    let details = page_issue_details.get(&p.url).cloned().unwrap_or_default();
                    let badges: Vec<minijinja::Value> = details.iter().map(|(name, sev)| {
                        context! { display_name => name.clone(), severity => sev.clone() }
                    }).collect();
                    badges
                },
                // Richer detail fields
                is_indexable => {
                    let noindex = p.meta_robots.as_deref().unwrap_or("").contains("noindex")
                        || p.x_robots_tag.as_deref().unwrap_or("").contains("noindex");
                    !noindex
                },
                title_length => p.title_length.unwrap_or(0),
                title_pixel_width => p.title_pixel_width.unwrap_or(0),
                meta_desc_length => p.meta_description_length.unwrap_or(0),
                meta_desc_pixel_width => p.meta_description_pixel_width.unwrap_or(0),
                readability_score => p.readability_score.map(|s| format!("{:.0}", s)).unwrap_or_else(|| "\u{2014}".to_string()),
                is_https => p.is_https,
                has_hsts => p.security_headers.has_hsts,
                has_csp => p.security_headers.has_csp,
            }
        })
        .collect();

    let rendered = env.get_template("tab-pages")?.render(context! {
        pages => pages,
    })?;

    Ok(rendered)
}

fn format_redirect_chain(chain: &Option<Vec<crate::models::page::RedirectHop>>) -> String {
    match chain {
        None => String::new(),
        Some(hops) => {
            let mut parts = Vec::new();
            for hop in hops {
                parts.push(format!(
                    "<span class=\"chain-url\">{}</span><span class=\"chain-arrow\"> --{}--> </span>",
                    hop.url, hop.status
                ));
            }
            parts.join("")
        }
    }
}

fn render_structure_tab(env: &Environment, result: &CrawlResult) -> Result<String> {
    use crate::models::issue::Severity;

    // 1. Depth distribution
    let mut depth_counts: HashMap<u32, u32> = HashMap::new();
    let mut max_depth: u32 = 0;
    for page in &result.pages {
        *depth_counts.entry(page.depth).or_insert(0) += 1;
        if page.depth > max_depth {
            max_depth = page.depth;
        }
    }

    let max_count = depth_counts.values().copied().max().unwrap_or(1);
    let mut depth_bars: Vec<minijinja::Value> = Vec::new();
    for d in 0..=max_depth {
        let count = depth_counts.get(&d).copied().unwrap_or(0);
        let pct = if max_count > 0 {
            (count as f64 / max_count as f64 * 100.0) as u32
        } else {
            0
        };
        depth_bars.push(context! {
            depth => d,
            count => count,
            pct => pct,
        });
    }

    // 2. Build per-page issue map
    let mut page_issues: HashMap<String, (u32, u32, u32)> = HashMap::new();
    for issue in &result.issues.issues {
        for u in &issue.urls {
            let entry = page_issues.entry(u.url.clone()).or_insert((0, 0, 0));
            match issue.severity {
                Severity::Critical => entry.0 += 1,
                Severity::Warning => entry.1 += 1,
                Severity::Info => entry.2 += 1,
            }
        }
    }

    // 3. Build directory tree structure
    #[derive(Default)]
    struct DirNode {
        children: HashMap<String, DirNode>,
        pages: Vec<usize>, // indices into result.pages
    }

    let mut dir_root = DirNode::default();
    for (idx, page) in result.pages.iter().enumerate() {
        let path = url::Url::parse(&page.url)
            .map(|u| u.path().to_string())
            .unwrap_or_else(|_| "/".to_string());

        let segments: Vec<&str> = path
            .trim_matches('/')
            .split('/')
            .filter(|s| !s.is_empty())
            .collect();

        if segments.is_empty() || segments.len() == 1 {
            dir_root.pages.push(idx);
        } else {
            // Navigate to parent directory, last segment is the page
            let dir_segments = &segments[..segments.len() - 1];
            let mut node = &mut dir_root;
            for seg in dir_segments {
                node = node.children.entry(seg.to_string()).or_default();
            }
            node.pages.push(idx);
        }
    }

    // 4. Render directory nodes as HTML
    fn count_all_pages(node: &DirNode) -> usize {
        let mut total = node.pages.len();
        for child in node.children.values() {
            total += count_all_pages(child);
        }
        total
    }

    fn collect_all_page_indices(node: &DirNode) -> Vec<usize> {
        let mut indices = node.pages.clone();
        for child in node.children.values() {
            indices.extend(collect_all_page_indices(child));
        }
        indices
    }

    fn render_dir_html(
        name: &str,
        path: &str,
        node: &DirNode,
        pages: &[crate::models::page::PageData],
        page_issues: &HashMap<String, (u32, u32, u32)>,
        is_root: bool,
    ) -> String {
        let mut html = String::new();
        let total_pages = count_all_pages(node);
        let all_indices = collect_all_page_indices(node);

        // Aggregate stats for directory
        let mut total_crit: u32 = 0;
        let mut total_warn: u32 = 0;
        let mut total_info: u32 = 0;
        let mut total_time: u64 = 0;
        let mut time_count: u32 = 0;

        for &idx in &all_indices {
            let p = &pages[idx];
            let (c, w, i) = page_issues.get(&p.url).copied().unwrap_or((0, 0, 0));
            total_crit += c;
            total_warn += w;
            total_info += i;
            total_time += p.response_time_ms;
            time_count += 1;
        }
        let avg_time = if time_count > 0 {
            total_time / time_count as u64
        } else {
            0
        };

        let display_name = if is_root { "/" } else { name };
        let dir_path = if is_root {
            "/".to_string()
        } else {
            path.to_string()
        };

        // Build issue dots HTML
        let mut dots = String::new();
        if total_crit > 0 {
            dots.push_str(&format!(
                "<span class=\"issue-dot dot-critical\">{}</span>",
                total_crit
            ));
        }
        if total_warn > 0 {
            dots.push_str(&format!(
                "<span class=\"issue-dot dot-warning\">{}</span>",
                total_warn
            ));
        }
        if total_info > 0 {
            dots.push_str(&format!(
                "<span class=\"issue-dot dot-info\">{}</span>",
                total_info
            ));
        }

        let has_children = !node.children.is_empty() || !node.pages.is_empty();

        if has_children {
            html.push_str(&format!(
                "<div class=\"dir-node\" data-path=\"{}\"><div class=\"dir-header\" onclick=\"toggleDir(this); selectDir(this)\"><span class=\"dir-toggle\">\u{25BC}</span><span class=\"dir-icon\"><svg width=\"14\" height=\"14\" viewBox=\"0 0 16 16\" fill=\"none\"><path d=\"M2 4.5A1.5 1.5 0 013.5 3h3.293a1 1 0 01.707.293L8.707 4.5H12.5A1.5 1.5 0 0114 6v6.5a1.5 1.5 0 01-1.5 1.5h-9A1.5 1.5 0 012 12.5v-8z\" stroke=\"currentColor\" stroke-width=\"1.2\" fill=\"none\"/></svg></span><span class=\"dir-name\">{}</span><span class=\"dir-stats\"><span class=\"dir-count\">{} page{}</span>{}<span class=\"dir-time\">{}ms avg</span></span></div><div class=\"dir-children\">",
                dir_path,
                display_name,
                total_pages,
                if total_pages != 1 { "s" } else { "" },
                dots,
                avg_time,
            ));

            // Render child directories first (sorted)
            let mut dir_keys: Vec<&String> = node.children.keys().collect();
            dir_keys.sort();
            let base_path = if path.ends_with('/') {
                path.to_string()
            } else {
                format!("{}/", path)
            };
            for key in dir_keys {
                let child_path = format!("{}{}/", base_path, key);
                html.push_str(&render_dir_html(
                    key,
                    &child_path,
                    &node.children[key],
                    pages,
                    page_issues,
                    false,
                ));
            }

            // Render leaf pages
            for &idx in &node.pages {
                let p = &pages[idx];
                let page_path = url::Url::parse(&p.url)
                    .map(|u| u.path().to_string())
                    .unwrap_or_else(|_| p.url.clone());
                let leaf_name = page_path
                    .split('/')
                    .filter(|s| !s.is_empty())
                    .last()
                    .unwrap_or("/");
                let (c, w, i) = page_issues.get(&p.url).copied().unwrap_or((0, 0, 0));

                let status_class = match p.status {
                    200..=299 => "node-ok",
                    300..=399 => "node-redirect",
                    _ => "node-error",
                };

                let mut page_dots = String::new();
                if c > 0 {
                    page_dots.push_str(&format!(
                        "<span class=\"issue-dot dot-critical\">{}</span>",
                        c
                    ));
                }
                if w > 0 {
                    page_dots.push_str(&format!(
                        "<span class=\"issue-dot dot-warning\">{}</span>",
                        w
                    ));
                }
                if i > 0 {
                    page_dots.push_str(&format!("<span class=\"issue-dot dot-info\">{}</span>", i));
                }

                html.push_str(&format!(
                    "<div class=\"page-node {}\" data-url=\"{}\" data-depth=\"{}\" onclick=\"selectPage(this)\"><span class=\"page-name\">{}</span><span class=\"page-stats\"><span class=\"page-words\">{} words</span>{}<span class=\"page-time\">{}ms</span></span></div>",
                    status_class,
                    p.url,
                    p.depth,
                    if leaf_name == "/" || leaf_name.is_empty() { "/" } else { leaf_name },
                    p.word_count,
                    page_dots,
                    p.response_time_ms,
                ));
            }

            html.push_str("</div></div>");
        }

        html
    }

    let tree_html = render_dir_html("/", "/", &dir_root, &result.pages, &page_issues, true);

    // 5. Count directories
    fn count_dirs(node: &DirNode) -> usize {
        let mut count = node.children.len();
        for child in node.children.values() {
            count += count_dirs(child);
        }
        count
    }
    let dir_count = count_dirs(&dir_root);

    // 6. Build page data JSON for detail panel
    let mut page_data_entries = Vec::new();
    for page in &result.pages {
        let (c, w, i) = page_issues.get(&page.url).copied().unwrap_or((0, 0, 0));
        let noindex = page
            .meta_robots
            .as_deref()
            .unwrap_or("")
            .contains("noindex")
            || page
                .x_robots_tag
                .as_deref()
                .unwrap_or("")
                .contains("noindex");

        // Build issue detail list for this page
        let mut issue_list = Vec::new();
        for issue in &result.issues.issues {
            let sev = match issue.severity {
                Severity::Critical => "critical",
                Severity::Warning => "warning",
                Severity::Info => "info",
            };
            for u in &issue.urls {
                if u.url == page.url {
                    issue_list.push(format!(
                        "{{\"name\":\"{}\",\"severity\":\"{}\"}}",
                        issue.display_name.replace('"', "\\\""),
                        sev
                    ));
                }
            }
        }

        page_data_entries.push(format!(
            "\"{}\":{{\"url\":\"{}\",\"title\":\"{}\",\"status\":{},\"words\":{},\"depth\":{},\"time\":{},\"critical\":{},\"warning\":{},\"info\":{},\"indexable\":{},\"https\":{},\"hsts\":{},\"csp\":{},\"h1\":\"{}\",\"canonical\":\"{}\",\"metaDesc\":\"{}\",\"titleLen\":{},\"titlePx\":{},\"metaDescLen\":{},\"metaDescPx\":{},\"readability\":\"{}\",\"issues\":[{}]}}",
            page.url.replace('"', "\\\""),
            page.url.replace('"', "\\\""),
            page.title.as_deref().unwrap_or("\u{2014}").replace('"', "\\\""),
            page.status,
            page.word_count,
            page.depth,
            page.response_time_ms,
            c, w, i,
            !noindex,
            page.is_https,
            page.security_headers.has_hsts,
            page.security_headers.has_csp,
            if page.h1.is_empty() { "\u{2014}".to_string() } else { page.h1.join(", ") }.replace('"', "\\\""),
            page.canonical.as_deref().unwrap_or("\u{2014}").replace('"', "\\\""),
            page.meta_description.as_deref().unwrap_or("\u{2014}").replace('"', "\\\""),
            page.title_length.unwrap_or(0),
            page.title_pixel_width.unwrap_or(0),
            page.meta_description_length.unwrap_or(0),
            page.meta_description_pixel_width.unwrap_or(0),
            page.readability_score.map(|s| format!("{:.0}", s)).unwrap_or_else(|| "\u{2014}".to_string()),
            issue_list.join(","),
        ));
    }
    let page_data_json = format!("{{{}}}", page_data_entries.join(","));

    let rendered = env.get_template("tab-structure")?.render(context! {
        total_pages => result.summary.total_pages,
        dir_count => dir_count,
        max_depth => max_depth,
        depth_bars => depth_bars,
        tree_html => tree_html,
        page_data_json => page_data_json,
    })?;

    Ok(rendered)
}

fn render_tab_scripts(_result: &CrawlResult) -> String {
    r#"
function toggleIssue(header) {
    header.classList.toggle('open');
    var body = header.nextElementSibling;
    body.classList.toggle('open');
}

// Page detail expansion
function toggleDetail(row) {
    var idx = row.getAttribute('data-idx');
    var detail = document.getElementById('detail-' + idx);
    if (detail) {
        detail.classList.toggle('open');
    }
}

// Filtering
function filterPages() {
    updateFilteredRows();
    currentPage = 0;
    applyPagination();
}

// Sorting
var sortDir = {};
function sortTable(col) {
    var tbody = document.querySelector('#pages-table tbody');
    var rowPairs = [];
    var trs = tbody.querySelectorAll('tr');
    for (var i = 0; i < trs.length; i += 2) {
        rowPairs.push([trs[i], trs[i+1]]);
    }
    var dir = sortDir[col] = !sortDir[col];
    rowPairs.sort(function(a, b) {
        var va = a[0].cells[col].textContent.trim();
        var vb = b[0].cells[col].textContent.trim();
        var na = parseFloat(va.replace(/[^0-9.\-]/g, ''));
        var nb = parseFloat(vb.replace(/[^0-9.\-]/g, ''));
        if (!isNaN(na) && !isNaN(nb)) {
            return dir ? na - nb : nb - na;
        }
        return dir ? va.localeCompare(vb) : vb.localeCompare(va);
    });
    rowPairs.forEach(function(pair) {
        tbody.appendChild(pair[0]);
        tbody.appendChild(pair[1]);
    });
    updateFilteredRows();
    applyPagination();
}

// Pagination
var currentPage = 0;
var pageSize = 25;
var filteredRows = [];

function updateFilteredRows() {
    var query = document.getElementById('page-filter').value.toLowerCase();
    var statusFilter = document.getElementById('status-filter').value;
    var rows = document.querySelectorAll('#pages-table tbody tr.expandable');
    filteredRows = [];
    rows.forEach(function(row) {
        var text = row.textContent.toLowerCase();
        var statusCell = row.cells[1].textContent.trim();
        var matchText = !query || text.includes(query);
        var matchStatus = !statusFilter || statusCell.charAt(0) === statusFilter;
        if (matchText && matchStatus) {
            filteredRows.push(row);
        }
    });
}

function applyPagination() {
    var allRows = document.querySelectorAll('#pages-table tbody tr.expandable');
    // Hide all rows and their details first
    allRows.forEach(function(row) {
        row.style.display = 'none';
        var idx = row.getAttribute('data-idx');
        var detail = document.getElementById('detail-' + idx);
        if (detail) detail.classList.remove('open');
    });
    // Show only rows in current page of filtered results
    var totalPages = Math.max(1, Math.ceil(filteredRows.length / pageSize));
    if (currentPage >= totalPages) currentPage = totalPages - 1;
    if (currentPage < 0) currentPage = 0;
    var start = currentPage * pageSize;
    var end = Math.min(start + pageSize, filteredRows.length);
    for (var i = start; i < end; i++) {
        filteredRows[i].style.display = '';
    }
    document.getElementById('page-info').textContent =
        'Page ' + (currentPage + 1) + ' of ' + totalPages + ' (' + filteredRows.length + ' rows)';
    document.getElementById('prev-btn').disabled = currentPage === 0;
    document.getElementById('next-btn').disabled = currentPage >= totalPages - 1;
}
function goToPage(p) { currentPage = p; applyPagination(); }
function changePageSize(s) { pageSize = parseInt(s); currentPage = 0; applyPagination(); }

// Structure tab: directory toggle
function toggleDir(header) {
    var node = header.parentElement;
    var children = node.querySelector('.dir-children');
    var toggle = header.querySelector('.dir-toggle');
    if (children.style.display === 'none') {
        children.style.display = '';
        toggle.textContent = '\u25BC';
    } else {
        children.style.display = 'none';
        toggle.textContent = '\u25B6';
    }
}

function expandAllDirs() {
    document.querySelectorAll('.dir-children').forEach(function(el) { el.style.display = ''; });
    document.querySelectorAll('.dir-toggle').forEach(function(el) { el.textContent = '\u25BC'; });
}
function collapseAllDirs() {
    document.querySelectorAll('.dir-children').forEach(function(el) {
        if (el.parentElement.parentElement.classList.contains('dir-node')) { return; }
        el.style.display = 'none';
    });
    document.querySelectorAll('.dir-toggle').forEach(function(el) { el.textContent = '\u25B6'; });
}

function searchStructure(query) {
    query = query.toLowerCase();
    document.querySelectorAll('.page-node').forEach(function(el) {
        var url = (el.getAttribute('data-url') || '').toLowerCase();
        var name = el.querySelector('.page-name').textContent.toLowerCase();
        el.style.display = (!query || url.includes(query) || name.includes(query)) ? '' : 'none';
    });
}

function filterByDepth(depth) {
    var activeBar = document.querySelector('.depth-bar-row.active');
    if (activeBar) activeBar.classList.remove('active');
    if (depth === null) {
        document.querySelectorAll('.page-node').forEach(function(el) { el.style.display = ''; });
        return;
    }
    var bar = document.querySelector('.depth-bar-row[data-depth="' + depth + '"]');
    if (bar) bar.classList.add('active');
    document.querySelectorAll('.page-node').forEach(function(el) {
        el.style.display = el.getAttribute('data-depth') == depth ? '' : 'none';
    });
}

// Structure detail panel
function selectPage(el) {
    document.querySelectorAll('.page-node.selected, .dir-header.selected').forEach(function(s) { s.classList.remove('selected'); });
    el.classList.add('selected');
    var url = el.getAttribute('data-url');
    var data = window.__structurePageData[url];
    if (!data) return;
    renderPageDetail(data);
}

function selectDir(header) {
    document.querySelectorAll('.page-node.selected, .dir-header.selected').forEach(function(s) { s.classList.remove('selected'); });
    header.classList.add('selected');
    var path = header.parentElement.getAttribute('data-path');
    renderDirDetail(path, header);
}

function renderPageDetail(data) {
    var panel = document.getElementById('structure-detail');
    while (panel.firstChild) panel.removeChild(panel.firstChild);

    var title = document.createElement('h3');
    title.className = 'detail-title';
    title.textContent = data.title || data.url;
    panel.appendChild(title);

    var url = document.createElement('div');
    url.className = 'detail-url';
    url.textContent = data.url;
    panel.appendChild(url);

    var grid = document.createElement('div');
    grid.className = 'detail-grid';

    function addField(label, value, className) {
        var d = document.createElement('div');
        var lbl = document.createElement('span');
        lbl.className = 'label';
        lbl.textContent = label;
        d.appendChild(lbl);
        d.appendChild(document.createElement('br'));
        var val = document.createElement('span');
        if (className) val.className = className;
        val.textContent = value;
        d.appendChild(val);
        grid.appendChild(d);
    }

    addField('Status', data.status);
    addField('Words', data.words);
    addField('Depth', data.depth);
    addField('Response Time', data.time + 'ms');
    addField('Indexability', data.indexable ? 'Indexable' : 'Noindex', data.indexable ? 'idx-yes' : 'idx-no');
    addField('Security', 'HTTPS ' + (data.https ? '\u2713' : '\u2717') + ' \u00b7 HSTS ' + (data.hsts ? '\u2713' : '\u2717') + ' \u00b7 CSP ' + (data.csp ? '\u2713' : '\u2717'));
    addField('H1', data.h1);
    addField('Canonical', data.canonical);
    if (data.titleLen > 0) addField('Title Length', data.titleLen + ' chars \u00b7 ' + data.titlePx + 'px');
    if (data.metaDescLen > 0) addField('Meta Desc Length', data.metaDescLen + ' chars \u00b7 ' + data.metaDescPx + 'px');
    addField('Readability', data.readability);

    panel.appendChild(grid);

    if (data.issues && data.issues.length > 0) {
        var issueDiv = document.createElement('div');
        issueDiv.className = 'detail-issues';
        var issueLabel = document.createElement('span');
        issueLabel.className = 'label';
        issueLabel.textContent = 'Issues';
        issueDiv.appendChild(issueLabel);
        var badges = document.createElement('div');
        badges.className = 'page-issue-badges';
        badges.style.marginTop = '0.3rem';
        data.issues.forEach(function(iss) {
            var badge = document.createElement('span');
            badge.className = 'page-badge badge-' + iss.severity;
            badge.textContent = iss.name;
            badge.style.cursor = 'pointer';
            badge.onclick = function() { showIssueFromPage(iss.name); };
            badges.appendChild(badge);
        });
        issueDiv.appendChild(badges);
        panel.appendChild(issueDiv);
    }
}

function renderDirDetail(path, header) {
    var panel = document.getElementById('structure-detail');
    while (panel.firstChild) panel.removeChild(panel.firstChild);

    var title = document.createElement('h3');
    title.className = 'detail-title';
    title.textContent = path;
    panel.appendChild(title);

    // Get stats from the header
    var countEl = header.querySelector('.dir-count');
    var timeEl = header.querySelector('.dir-time');

    var stats = document.createElement('div');
    stats.className = 'dir-detail-stats';
    if (countEl) {
        var s = document.createElement('span');
        s.textContent = countEl.textContent;
        stats.appendChild(s);
    }
    if (timeEl) {
        var dot = document.createTextNode(' \u00b7 ');
        stats.appendChild(dot);
        var t = document.createElement('span');
        t.textContent = timeEl.textContent;
        stats.appendChild(t);
    }
    panel.appendChild(stats);

    // List child pages
    var childPages = header.parentElement.querySelectorAll('.page-node');
    if (childPages.length > 0) {
        var listLabel = document.createElement('div');
        listLabel.className = 'label';
        listLabel.style.marginTop = '1rem';
        listLabel.textContent = 'Pages in this section';
        panel.appendChild(listLabel);

        var list = document.createElement('div');
        list.className = 'dir-page-list';
        childPages.forEach(function(pn) {
            var item = document.createElement('div');
            item.className = 'dir-page-item';
            var name = document.createElement('span');
            name.className = 'dir-page-name';
            name.textContent = pn.querySelector('.page-name').textContent;
            item.appendChild(name);
            var pageStats = document.createElement('span');
            pageStats.className = 'dir-page-stats';
            pageStats.textContent = pn.querySelector('.page-words').textContent + ' \u00b7 ' + pn.querySelector('.page-time').textContent;
            item.appendChild(pageStats);
            list.appendChild(item);
        });
        panel.appendChild(list);
    }
}

// Score breakdown toggle
function toggleScoreBreakdown() {
    var el = document.getElementById('score-breakdown');
    var arrow = document.getElementById('score-toggle-arrow');
    if (el.style.display === 'none') {
        el.style.display = 'block';
        arrow.textContent = '\u25BC';
    } else {
        el.style.display = 'none';
        arrow.textContent = '\u25B6';
    }
}

// Cross-tab navigation
function showPageFromIssue(url) {
    // Switch to Pages tab
    var pagesTab = document.getElementById('nav-pages');
    switchTab('pages', pagesTab);

    // Set filter to URL and apply
    var filter = document.getElementById('page-filter');
    var path = url;
    try { path = new URL(url).pathname; } catch(e) {}
    filter.value = path;
    filterPages();

    // Find and highlight matching row
    setTimeout(function() {
        var rows = document.querySelectorAll('#pages-table tbody tr.expandable');
        for (var i = 0; i < rows.length; i++) {
            if (rows[i].style.display !== 'none' && rows[i].cells[0].textContent.trim().includes(path)) {
                rows[i].scrollIntoView({ behavior: 'smooth', block: 'center' });
                rows[i].style.outline = '2px solid var(--accent-light)';
                rows[i].style.outlineOffset = '-2px';
                setTimeout(function(r) { r.style.outline = ''; r.style.outlineOffset = ''; }, 2000, rows[i]);
                break;
            }
        }
    }, 100);
}

function showIssueFromPage(displayName) {
    // Switch to Issues tab
    var issuesTab = document.getElementById('nav-issues');
    switchTab('issues', issuesTab);

    // Find the issue header matching the display name
    setTimeout(function() {
        var headers = document.querySelectorAll('.issue-header');
        for (var i = 0; i < headers.length; i++) {
            if (headers[i].textContent.includes(displayName)) {
                // Find the category panel this header belongs to
                var panel = headers[i].closest('.category-panel');
                if (panel) {
                    var panelId = panel.id.replace('panel-', '');
                    showCategory(panelId);
                }
                // Open the issue if not already open
                if (!headers[i].classList.contains('open')) {
                    toggleIssue(headers[i]);
                }
                // Scroll and highlight
                headers[i].scrollIntoView({ behavior: 'smooth', block: 'center' });
                headers[i].style.outline = '2px solid var(--accent-light)';
                headers[i].style.outlineOffset = '-2px';
                setTimeout(function(h) { h.style.outline = ''; h.style.outlineOffset = ''; }, 2000, headers[i]);
                break;
            }
        }
    }, 100);
}

// Init pagination on load
updateFilteredRows();
applyPagination();

// Category sidebar navigation
function showCategory(id) {
    document.querySelectorAll('.category-panel').forEach(function(p) { p.style.display = 'none'; });
    document.querySelectorAll('.category-nav-item').forEach(function(n) { n.classList.remove('active'); });
    var panel = document.getElementById('panel-' + id);
    var nav = document.getElementById('nav-' + id);
    if (panel) panel.style.display = 'block';
    if (nav) nav.classList.add('active');
}
// Activate first category
var firstNav = document.querySelector('.category-nav-item');
if (firstNav) firstNav.classList.add('active');
"#
    .to_string()
}
