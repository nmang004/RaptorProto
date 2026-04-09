use anyhow::Result;
use clap::{Parser, Subcommand};
use console::style;
use indicatif::{ProgressBar, ProgressStyle};
use raptor_core::{CrawlConfig, CrawlEvent};
use tokio::sync::mpsc;

#[derive(Parser)]
#[command(name = "raptor")]
#[command(version = "0.2.0")]
#[command(about = "Raptor — fast, modular SEO toolkit", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Crawl a website and analyze its SEO attributes
    Crawl {
        /// The seed URL to begin crawling
        url: String,

        /// Maximum crawl depth from seed URL
        #[arg(short, long, default_value_t = 10)]
        depth: u32,

        /// Maximum number of pages to crawl
        #[arg(short, long, default_value_t = 500)]
        max_pages: u32,

        /// Maximum concurrent requests
        #[arg(short, long, default_value_t = 3)]
        concurrency: u32,

        /// Delay between requests to same host in ms
        #[arg(long, default_value_t = 250)]
        delay: u64,

        /// Output file path
        #[arg(short, long)]
        output: Option<String>,

        /// Generate HTML report
        #[arg(long, default_value_t = true)]
        html: bool,

        /// Skip HTML report generation
        #[arg(long)]
        no_html: bool,

        /// Custom User-Agent string
        #[arg(long, default_value = "Raptor/0.2.0 (SEO audit tool)")]
        user_agent: String,

        /// Ignore robots.txt (not recommended)
        #[arg(long)]
        ignore_robots: bool,

        /// Also crawl subdomains of the target domain
        #[arg(long)]
        follow_subdomains: bool,

        /// Request timeout in seconds
        #[arg(long, default_value_t = 15)]
        timeout: u64,

        /// Verbose output
        #[arg(short, long)]
        verbose: bool,

        /// Suppress all output except errors
        #[arg(short, long)]
        quiet: bool,

        /// Compact (minified) JSON output
        #[arg(long)]
        json_compact: bool,

        /// Include body text in JSON output (excluded by default to reduce size)
        #[arg(long)]
        include_body_text: bool,

        /// Output only metadata, issues, and summary (no page data)
        #[arg(long)]
        summary_only: bool,

        /// Also generate a CSV export of page data
        #[arg(long)]
        csv: bool,

        /// Crawl backend: local or cloudflare
        #[arg(long, default_value = "local", value_parser = ["local", "cloudflare"])]
        backend: String,

        /// Cloudflare Account ID (or set CLOUDFLARE_ACCOUNT_ID)
        #[arg(long)]
        cf_account_id: Option<String>,

        /// Cloudflare API Token (or set CLOUDFLARE_API_TOKEN)
        #[arg(long)]
        cf_api_token: Option<String>,

        /// Skip HEAD requests for security headers in CF mode
        #[arg(long)]
        skip_header_check: bool,
    },

    /// Analyze named entities across crawled pages
    Entity {
        /// Arguments passed to raptor-entity
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },

    /// Visualize internal link structure as a graph
    Link {
        /// Arguments passed to raptor-link
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },

    /// Track historical SERP rankings via Wayback Machine
    Fossil {
        /// Arguments passed to raptor-fossil
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },

    /// Take a full-page screenshot [cloudflare]
    Screenshot {
        /// URL to screenshot
        url: String,
        /// Output file path
        #[arg(short, long)]
        output: Option<String>,
        /// Capture the full scrollable page
        #[arg(long)]
        full_page: bool,
        /// Image format: png or jpeg
        #[arg(long, default_value = "png")]
        format: String,
        /// JPEG quality (1-100)
        #[arg(long)]
        quality: Option<u32>,
        /// CSS selector to capture a specific element
        #[arg(long)]
        selector: Option<String>,
        /// Viewport size as WxH (e.g., 1920x1080)
        #[arg(long, default_value = "1920x1080")]
        viewport: String,
        /// Cloudflare Account ID
        #[arg(long)]
        cf_account_id: Option<String>,
        /// Cloudflare API Token
        #[arg(long)]
        cf_api_token: Option<String>,
    },

    /// Single-page SEO audit [cloudflare optional]
    Inspect {
        /// URL to inspect
        url: String,
        /// Use Cloudflare JS rendering
        #[arg(long)]
        rendered: bool,
        /// Compare static vs rendered side-by-side
        #[arg(long)]
        compare: bool,
        /// Wait for CSS selector before capturing (CF modes)
        #[arg(long)]
        wait_for: Option<String>,
        /// Save results as JSON
        #[arg(short, long)]
        output: Option<String>,
        /// Cloudflare Account ID
        #[arg(long)]
        cf_account_id: Option<String>,
        /// Cloudflare API Token
        #[arg(long)]
        cf_api_token: Option<String>,
    },

    /// AI-powered data extraction [cloudflare]
    Extract {
        /// URL to extract data from
        url: String,
        /// Custom extraction prompt
        #[arg(long)]
        prompt: Option<String>,
        /// File path to a custom JSON schema
        #[arg(long)]
        schema: Option<String>,
        /// Output file path
        #[arg(short, long)]
        output: Option<String>,
        /// Wait for a CSS selector before extracting
        #[arg(long)]
        wait_for: Option<String>,
        /// Cloudflare Account ID
        #[arg(long)]
        cf_account_id: Option<String>,
        /// Cloudflare API Token
        #[arg(long)]
        cf_api_token: Option<String>,
    },

    /// Show installed component versions
    Version,

    /// Configure integrations
    Setup {
        /// Integration to set up (e.g., "cloudflare")
        integration: Option<String>,
        /// Force reinstall even if tools are already installed
        #[arg(long)]
        reinstall: bool,
    },
}

#[allow(clippy::too_many_arguments)]
fn build_crawl_config(
    url: String,
    depth: u32,
    max_pages: u32,
    concurrency: u32,
    delay: u64,
    output: Option<String>,
    no_html: bool,
    user_agent: String,
    ignore_robots: bool,
    follow_subdomains: bool,
    timeout: u64,
    json_compact: bool,
    include_body_text: bool,
    summary_only: bool,
    generate_csv: bool,
    backend: String,
    cf_account_id: Option<String>,
    cf_api_token: Option<String>,
    skip_header_check: bool,
) -> CrawlConfig {
    CrawlConfig {
        seed_url: url,
        max_depth: depth,
        max_pages,
        concurrency,
        delay_ms: delay,
        user_agent,
        ignore_robots,
        follow_subdomains,
        timeout_seconds: timeout,
        generate_html: !no_html,
        output_path: output,
        json_compact,
        include_body_text,
        summary_only,
        generate_csv,
        backend,
        cf_account_id,
        cf_api_token,
        skip_header_check,
    }
}

/// Run the post-crawl analysis/scoring pipeline and build a CrawlResult.
#[allow(clippy::too_many_arguments)]
fn run_post_crawl_pipeline(
    pages: Vec<raptor_core::PageData>,
    config: &CrawlConfig,
    duration_ms: u64,
    pages_discovered: u32,
    pages_crawled: u32,
    pages_skipped_robots: u32,
    pages_errored: u32,
    backend: &str,
) -> Result<raptor_core::CrawlResult> {
    let domain = url::Url::parse(&config.seed_url)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_default();

    // Run analyzers
    let registry = raptor_core::analysis::AnalyzerRegistry::default_registry();
    let analysis_ctx = raptor_core::analysis::AnalysisContext {
        seed_url: config.seed_url.clone(),
        domain: domain.clone(),
        sitemap_data: None,
        pages: pages.clone(),
    };
    let issues_list = registry.run_all(&analysis_ctx);
    let issues = raptor_core::models::crawl_result::CrawlIssues { issues: issues_list };

    // Build summary and scoring
    let mut summary = raptor_core::crawler::build_summary(&pages);
    let grade = raptor_core::analysis::scoring::compute_health_score(&issues.issues);
    summary.health_score = grade.score;
    summary.grade = grade.letter;
    summary.grade_verdict = grade.verdict;
    let (critical, warning, info_count) =
        raptor_core::analysis::scoring::count_by_severity(&issues.issues);
    summary.critical_issues = critical;
    summary.warning_issues = warning;
    summary.info_issues = info_count;
    summary.total_issues = critical + warning + info_count;
    summary.issues_by_category =
        raptor_core::analysis::scoring::build_category_summaries(&issues.issues);

    let mut times: Vec<u64> = pages.iter().map(|p| p.response_time_ms).collect();
    let (p50, p95) = raptor_core::analysis::scoring::compute_percentiles(&mut times);
    summary.response_time_p50_ms = p50;
    summary.response_time_p95_ms = p95;

    Ok(raptor_core::CrawlResult {
        raptor_version: env!("CARGO_PKG_VERSION").to_string(),
        crawl_metadata: raptor_core::models::crawl_result::CrawlMetadata {
            domain,
            seed_url: config.seed_url.clone(),
            crawl_date: chrono::Utc::now().to_rfc3339(),
            duration_ms,
            pages_discovered,
            pages_crawled,
            pages_skipped_robots,
            pages_errored,
            settings: config.clone(),
            backend: backend.to_string(),
        },
        export_settings: raptor_core::models::crawl_result::ExportSettings::default(),
        pages,
        issues,
        summary,
    })
}

/// Check if a Python tool is installed and return its path.
fn find_python_tool(name: &str) -> Option<std::path::PathBuf> {
    which::which(name).ok()
}

/// Dispatch to a Python tool, forwarding arguments.
fn dispatch_python_tool(tool_name: &str, args: &[String]) -> Result<()> {
    match find_python_tool(tool_name) {
        Some(path) => {
            let status = std::process::Command::new(path).args(args).status()?;
            if !status.success() {
                std::process::exit(status.code().unwrap_or(1));
            }
            Ok(())
        }
        None => {
            println!(
                "  {} {} is not installed",
                style("\u{2717}").red(),
                tool_name,
            );
            println!(
                "    {}",
                style(format!("Install with: pip install {}", tool_name)).dim(),
            );
            std::process::exit(1);
        }
    }
}

fn show_dashboard() -> Result<()> {
    let green = console::Style::new().green();
    let green_bold = console::Style::new().green().bold();
    let dim = console::Style::new().dim();
    let cyan = console::Style::new().cyan();
    let bold = console::Style::new().bold();

    let border = green.apply_to("\u{2500}".repeat(58));
    let top_left = green.apply_to("\u{250c}");
    let top_right = green.apply_to("\u{2510}");
    let bot_left = green.apply_to("\u{2514}");
    let bot_right = green.apply_to("\u{2518}");
    let vert = green.apply_to("\u{2502}");
    let tee_left = green.apply_to("\u{251c}");
    let tee_right = green.apply_to("\u{2524}");

    // Header
    println!("  {}{}{}", top_left, border, top_right);
    println!(
        "  {}  {}{: >width$}{}",
        vert,
        green_bold.apply_to("Raptor v0.2.0  \u{1F996}"),
        "",
        vert,
        width = 34,
    );
    println!(
        "  {}  {}{: >width$}{}",
        vert,
        dim.apply_to("SEO audit toolkit"),
        "",
        vert,
        width = 39,
    );
    println!("  {}{}{}", tee_left, border, tee_right);

    // Commands section
    println!(
        "  {}  {}{: >width$}{}",
        vert,
        bold.apply_to("Commands"),
        "",
        vert,
        width = 48,
    );
    println!("  {}{: >width$}{}", vert, "", vert, width = 59,);

    let commands = [
        ("crawl     ", "Crawl a site & generate audit data"),
        ("screenshot", "Full-page screenshot               [cloudflare]"),
        ("inspect   ", "Single-page SEO audit  [cloudflare optional]"),
        ("extract   ", "AI-powered data extraction         [cloudflare]"),
        ("entity    ", "Named entity analysis (NER)"),
        ("link      ", "Internal link graph visualization"),
        ("fossil    ", "Historical SERP tracking"),
    ];
    for (name, desc) in &commands {
        let line = format!(
            "  {}  {}   {}",
            vert,
            cyan.apply_to(name),
            dim.apply_to(desc),
        );
        println!("{}", line);
    }

    println!("  {}{: >width$}{}", vert, "", vert, width = 59,);
    println!("  {}{}{}", tee_left, border, tee_right);

    // Recent crawls
    println!(
        "  {}  {}{: >width$}{}",
        vert,
        bold.apply_to("Recent Crawls"),
        "",
        vert,
        width = 43,
    );
    println!("  {}{: >width$}{}", vert, "", vert, width = 59,);

    let mut crawl_files: Vec<_> = match std::fs::read_dir(".") {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                let name = entry.file_name().to_string_lossy().to_string();
                name.starts_with("crawl-") && name.ends_with(".json")
            })
            .collect(),
        Err(_) => Vec::new(),
    };

    crawl_files.sort_by(|a, b| {
        let time_a = a
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        let time_b = b
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        time_b.cmp(&time_a)
    });

    if crawl_files.is_empty() {
        println!(
            "  {}  {}",
            vert,
            dim.apply_to("No crawls yet -- run raptor crawl <url> to get started"),
        );
    } else {
        for entry in crawl_files.iter().take(3) {
            let path = entry.path();

            if let Ok(contents) = std::fs::read_to_string(&path) {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&contents) {
                    let domain = json["crawl_metadata"]["domain"]
                        .as_str()
                        .unwrap_or("unknown");
                    let pages = json["summary"]["total_pages"].as_u64().unwrap_or(0);
                    let grade = json["summary"]["grade"].as_str().unwrap_or("?");
                    let score = json["summary"]["health_score"].as_u64().unwrap_or(0);

                    let age = entry
                        .metadata()
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .map(|d| {
                            let hours = d.as_secs() / 3600;
                            if hours < 1 {
                                "just now".to_string()
                            } else if hours == 1 {
                                "1 hour ago".to_string()
                            } else if hours < 24 {
                                format!("{} hours ago", hours)
                            } else if hours < 48 {
                                "1 day ago".to_string()
                            } else if hours < 168 {
                                format!("{} days ago", hours / 24)
                            } else {
                                format!("{} weeks ago", hours / 168)
                            }
                        })
                        .unwrap_or_else(|| "unknown".to_string());

                    let grade_styled = match grade {
                        "A" | "B" => style(grade).green().bold(),
                        "C" => style(grade).yellow().bold(),
                        _ => style(grade).red().bold(),
                    };

                    println!(
                        "  {}  {:<20} {:>3} pages   {} ({})   {}",
                        vert,
                        cyan.apply_to(domain),
                        pages,
                        grade_styled,
                        score,
                        dim.apply_to(&age),
                    );
                    continue;
                }
            }
            let name = entry.file_name().to_string_lossy().to_string();
            println!("  {}  {}", vert, dim.apply_to(&name));
        }
    }

    println!("  {}{: >width$}{}", vert, "", vert, width = 59,);
    println!("  {}{}{}", tee_left, border, tee_right);

    // Toolkit status
    println!(
        "  {}  {}{: >width$}{}",
        vert,
        bold.apply_to("Toolkit"),
        "",
        vert,
        width = 49,
    );

    let cf_available = std::env::var("CLOUDFLARE_ACCOUNT_ID").is_ok()
        && std::env::var("CLOUDFLARE_API_TOKEN").is_ok();

    let tools = [
        ("crawl", true),
        ("cloudflare", cf_available),
        ("entity", find_python_tool("raptor-entity").is_some()),
        ("link", find_python_tool("raptor-link").is_some()),
        ("fossil", find_python_tool("raptor-fossil").is_some()),
    ];

    let mut toolkit_line = format!("  {}  ", vert);
    for (name, installed) in &tools {
        if *installed {
            toolkit_line.push_str(&format!("{} {} ", name, green.apply_to("\u{2713}")));
        } else {
            toolkit_line.push_str(&format!("{} {} ", name, dim.apply_to("\u{2717}")));
        }
        toolkit_line.push_str("  ");
    }
    println!("{}", toolkit_line);

    println!("  {}{: >width$}{}", vert, "", vert, width = 59,);

    // Rotating tip
    let tips = [
        "Run raptor crawl <url> --include-body-text to enable entity analysis.",
        "Use raptor fossil --keywords file.txt for batch SERP tracking.",
        "Add --csv to any crawl for spreadsheet-friendly output.",
        "Use raptor link --color-by depth to visualize crawl depth.",
        "Add --compare --sdi to entity analysis for cross-silo insights.",
        "Set up Cloudflare for JS rendering: raptor setup cloudflare",
        "Use raptor extract <url> to pull business info with AI.",
        "Take screenshots: raptor screenshot <url> --full-page",
    ];
    let tip_idx = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as usize % tips.len())
        .unwrap_or(0);

    println!(
        "  {}  {} {}",
        vert,
        bold.apply_to("Tip:"),
        dim.apply_to(tips[tip_idx]),
    );

    println!("  {}{: >width$}{}", vert, "", vert, width = 59,);
    println!("  {}{}{}", bot_left, border, bot_right);

    Ok(())
}

fn run_setup(reinstall: bool) -> Result<()> {
    println!(
        "  {} \u{1F996}",
        style("Raptor v0.2.0 \u{2014} setup").green().bold()
    );
    println!();

    // Step 1: Find Python
    print!("  {} Checking Python...", style("\u{25cf}").green());
    let python = find_python();
    match &python {
        Some(py) => {
            let version = get_python_version(py);
            println!(
                "\r  {} Checking Python...           {} {}",
                style("\u{25cf}").green(),
                version,
                style("\u{2713}").green()
            );
        }
        None => {
            println!(
                "\r  {} Checking Python...           {}",
                style("\u{2717}").red(),
                style("not found").red()
            );
            println!();
            println!(
                "  {}",
                style("Python 3.10+ is required for entity, link, and fossil tools.").dim()
            );
            println!(
                "  {}",
                style("Install from https://python.org or your system package manager.").dim()
            );
            std::process::exit(1);
        }
    }
    let python = python.unwrap();

    // Step 2: Determine venv path
    let raptor_home = std::env::var("RAPTOR_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| {
            if cfg!(windows) {
                get_home_dir().join("raptor")
            } else {
                get_home_dir().join(".raptor")
            }
        });
    let venv_path = raptor_home.join("venv");
    let bin_dir = raptor_home.join("bin");

    // Step 3: Create venv
    let venv_bin_subdir = if cfg!(windows) { "Scripts" } else { "bin" };
    let venv_exists = venv_path.join(venv_bin_subdir).exists();
    if !venv_exists || reinstall {
        if reinstall && venv_path.exists() {
            std::fs::remove_dir_all(&venv_path)?;
        }
        print!("  {} Creating venv...", style("\u{25cf}").green());
        let status = std::process::Command::new(&python)
            .args(["-m", "venv", &venv_path.to_string_lossy()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()?;
        if !status.success() {
            println!(
                "\r  {} Creating venv...             {}",
                style("\u{2717}").red(),
                style("failed").red()
            );
            std::process::exit(1);
        }
        println!(
            "\r  {} Creating venv...             {} {}",
            style("\u{25cf}").green(),
            style(venv_path.display()).cyan(),
            style("\u{2713}").green()
        );
    } else {
        println!(
            "  {} Creating venv...             {} {}",
            style("\u{25cf}").green(),
            style("exists").dim(),
            style("\u{2713}").green()
        );
    }

    // Step 4: Install raptor-seo
    let venv_py = venv_python(&venv_path);
    print!("  {} Installing raptor-seo...", style("\u{25cf}").green());
    let pip_args = if reinstall {
        vec![
            "-m",
            "pip",
            "install",
            "--upgrade",
            "--force-reinstall",
            "raptor-seo",
        ]
    } else {
        vec!["-m", "pip", "install", "--upgrade", "raptor-seo"]
    };
    let status = std::process::Command::new(&venv_py)
        .args(&pip_args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    if !status.success() {
        println!(
            "\r  {} Installing raptor-seo...     {}",
            style("\u{2717}").red(),
            style("failed").red()
        );
        println!("    {}", style("Try: pip install raptor-seo").dim());
        std::process::exit(1);
    }
    println!(
        "\r  {} Installing raptor-seo...     {} {}",
        style("\u{25cf}").green(),
        style("raptor-entity, raptor-link, raptor-fossil").dim(),
        style("\u{2713}").green()
    );

    // Step 5: Download spaCy model
    print!("  {} Downloading spaCy model...", style("\u{25cf}").green());
    let spacy_status = std::process::Command::new(&venv_py)
        .args(["-m", "spacy", "download", "en_core_web_sm"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    if !spacy_status.success() {
        println!(
            "\r  {} Downloading spaCy model...   {} {}",
            style("\u{25cf}").green(),
            style("skipped (install manually: python -m spacy download en_core_web_sm)").dim(),
            style("\u{2717}").dim()
        );
    } else {
        println!(
            "\r  {} Downloading spaCy model...   {} {}",
            style("\u{25cf}").green(),
            style("en_core_web_sm").dim(),
            style("\u{2713}").green()
        );
    }

    // Step 6: Create bin shims
    print!("  {} Updating PATH shims...", style("\u{25cf}").green());
    std::fs::create_dir_all(&bin_dir)?;
    let tools = ["raptor-entity", "raptor-link", "raptor-fossil"];
    let venv_bin_dir = venv_path.join(venv_bin_subdir);
    let ext = if cfg!(windows) { ".exe" } else { "" };

    for tool in &tools {
        let source = venv_bin_dir.join(format!("{}{}", tool, ext));
        let dest = bin_dir.join(format!("{}{}", tool, ext));

        if source.exists() {
            if cfg!(windows) {
                std::fs::copy(&source, &dest)?;
            } else {
                #[cfg(unix)]
                {
                    if dest.exists() {
                        std::fs::remove_file(&dest)?;
                    }
                    std::os::unix::fs::symlink(&source, &dest)?;
                }
            }
        }
    }
    println!(
        "\r  {} Updating PATH shims...       {} {}",
        style("\u{25cf}").green(),
        style(bin_dir.display()).cyan(),
        style("\u{2713}").green()
    );

    // Check if bin_dir is on PATH
    let path_var = std::env::var("PATH").unwrap_or_default();
    let bin_dir_str = bin_dir.to_string_lossy().to_string();
    if !path_var.contains(&bin_dir_str) {
        println!();
        println!("  {} Add to your PATH:", style("Note:").yellow().bold());
        if cfg!(windows) {
            println!(
                "    {}",
                style(format!("setx PATH \"%PATH%;{}\"", bin_dir.display())).cyan()
            );
        } else {
            println!(
                "    {}",
                style(format!(
                    "echo 'export PATH=\"{}:$PATH\"' >> ~/.bashrc",
                    bin_dir.display()
                ))
                .cyan()
            );
        }
    }

    println!();
    println!(
        "  {} Setup complete \u{2014} all tools installed",
        style("\u{2713}").green()
    );
    println!();

    // Show toolkit status
    println!("  {}:", style("Toolkit").bold());
    print!("    ");
    let green_s = console::Style::new().green();
    let dim_s = console::Style::new().dim();
    for (name, check) in [
        ("crawl", true),
        (
            "entity",
            venv_bin_dir.join(format!("raptor-entity{}", ext)).exists(),
        ),
        (
            "link",
            venv_bin_dir.join(format!("raptor-link{}", ext)).exists(),
        ),
        (
            "fossil",
            venv_bin_dir.join(format!("raptor-fossil{}", ext)).exists(),
        ),
    ] {
        if check {
            print!("{} {}  ", name, green_s.apply_to("\u{2713}"));
        } else {
            print!("{} {}  ", name, dim_s.apply_to("\u{2717}"));
        }
    }
    println!();
    println!();

    Ok(())
}

async fn setup_cloudflare() -> Result<()> {
    use dialoguer::Input;

    println!();
    println!(
        "  {} {}",
        style("Cloudflare Browser Rendering Setup").green().bold(),
        style("☁").cyan()
    );
    println!("  {}", style("─".repeat(40)).dim());
    println!();
    println!(
        "  {}",
        style("This connects Raptor to Cloudflare's browser rendering API,").dim()
    );
    println!(
        "  {}",
        style("enabling JS rendering, screenshots, and AI extraction.").dim()
    );
    println!();
    println!(
        "  {}",
        style("Free tier includes 10 minutes of browser time per day.").dim()
    );
    println!();

    let account_id: String = Input::new()
        .with_prompt("  Cloudflare Account ID")
        .interact_text()?;

    println!(
        "  {}",
        style("(Create token at: dash.cloudflare.com/profile/api-tokens)").dim()
    );
    println!(
        "  {}",
        style("Required permission: Browser Rendering - Edit").dim()
    );

    let api_token: String = Input::new()
        .with_prompt("  API Token")
        .interact_text()?;

    // Validate — just check auth works
    print!("  Validating...");
    let validation = reqwest::Client::new()
        .get(format!(
            "https://api.cloudflare.com/client/v4/accounts/{}/browser-rendering",
            account_id
        ))
        .header("Authorization", format!("Bearer {}", api_token))
        .send()
        .await;

    match validation {
        Ok(resp)
            if resp.status().is_success()
                || resp.status() == reqwest::StatusCode::NOT_FOUND =>
        {
            println!(" {}", style("✓ Connected!").green());
        }
        Ok(resp)
            if resp.status() == reqwest::StatusCode::UNAUTHORIZED
                || resp.status() == reqwest::StatusCode::FORBIDDEN =>
        {
            println!(
                " {}",
                style("✗ Auth failed — check your token and permissions.").red()
            );
            std::process::exit(1);
        }
        Ok(resp) => {
            println!(
                " {}",
                style(format!("✗ Unexpected response: {}", resp.status())).red()
            );
            std::process::exit(1);
        }
        Err(e) => {
            println!(
                " {}",
                style(format!("✗ Could not reach Cloudflare: {}", e)).red()
            );
            std::process::exit(1);
        }
    }

    // Write .env file
    let env_contents = format!(
        "CLOUDFLARE_ACCOUNT_ID={}\nCLOUDFLARE_API_TOKEN={}\n",
        account_id, api_token
    );
    let env_path = std::path::Path::new(".env");
    std::fs::write(env_path, &env_contents)?;
    println!(
        "  {} Credentials saved to {}",
        style("✓").green(),
        style(".env").cyan()
    );

    // Set env vars for the current process so subsequent commands work immediately
    std::env::set_var("CLOUDFLARE_ACCOUNT_ID", &account_id);
    std::env::set_var("CLOUDFLARE_API_TOKEN", &api_token);

    println!();
    println!(
        "  {} Try: {}",
        style("You're all set!").green().bold(),
        style("raptor screenshot https://example.com").cyan()
    );
    println!();

    Ok(())
}

/// Find Python 3.10+ on PATH.
fn find_python() -> Option<std::path::PathBuf> {
    for name in &["python3", "python"] {
        if let Ok(path) = which::which(name) {
            if let Ok(output) = std::process::Command::new(&path)
                .args(["--version"])
                .output()
            {
                let version_str = String::from_utf8_lossy(&output.stdout);
                if check_python_version(&version_str) {
                    return Some(path);
                }
            }
        }
    }
    None
}

/// Check if a Python version string indicates 3.10+.
fn check_python_version(version_str: &str) -> bool {
    let parts: Vec<&str> = version_str.split_whitespace().collect();
    if parts.len() < 2 {
        return false;
    }
    let version_parts: Vec<&str> = parts[1].split('.').collect();
    if version_parts.len() < 2 {
        return false;
    }
    let major: u32 = version_parts[0].parse().unwrap_or(0);
    let minor: u32 = version_parts[1].parse().unwrap_or(0);
    major == 3 && minor >= 10
}

/// Get a display-friendly Python version string.
fn get_python_version(python: &std::path::Path) -> String {
    std::process::Command::new(python)
        .args(["--version"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "Python (unknown version)".to_string())
}

/// Get the path to the Python executable inside a venv.
fn venv_python(venv_path: &std::path::Path) -> std::path::PathBuf {
    if cfg!(windows) {
        venv_path.join("Scripts").join("python.exe")
    } else {
        venv_path.join("bin").join("python3")
    }
}

/// Get the user's home directory.
fn get_home_dir() -> std::path::PathBuf {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("."))
}

#[tokio::main]
async fn main() -> Result<()> {
    // Load .env file if present (for CF credentials, etc.)
    let _ = dotenvy::dotenv();

    let cli = Cli::parse();

    match cli.command {
        None => {
            show_dashboard()?;
        }
        Some(Commands::Crawl {
            url,
            depth,
            max_pages,
            concurrency,
            delay,
            output,
            html: _,
            no_html,
            user_agent,
            ignore_robots,
            follow_subdomains,
            timeout,
            verbose,
            quiet,
            json_compact,
            include_body_text,
            summary_only,
            csv,
            backend,
            cf_account_id,
            cf_api_token,
            skip_header_check,
        }) => {
            if verbose {
                tracing_subscriber::fmt()
                    .with_max_level(tracing::Level::DEBUG)
                    .init();
            } else if !quiet {
                tracing_subscriber::fmt()
                    .with_max_level(tracing::Level::INFO)
                    .init();
            }

            let config = build_crawl_config(
                url,
                depth,
                max_pages,
                concurrency,
                delay,
                output,
                no_html,
                user_agent,
                ignore_robots,
                follow_subdomains,
                timeout,
                json_compact,
                include_body_text,
                summary_only,
                csv,
                backend,
                cf_account_id,
                cf_api_token,
                skip_header_check,
            );

            if !quiet {
                println!(
                    "  {} \u{1F996}",
                    style("Raptor v0.2.0 \u{2014} crawl").green().bold()
                );
                println!(
                    "  {} \u{00b7} {} \u{00b7} {} \u{00b7} {}",
                    style(&config.seed_url).cyan(),
                    style(format!("{} concurrent", config.concurrency)).dim(),
                    style(format!("{}ms delay", config.delay_ms)).dim(),
                    style(format!(
                        "max {} pages \u{00b7} depth {}",
                        config.max_pages, config.max_depth
                    ))
                    .dim(),
                );
                println!();
            }

            // ── Cloudflare backend ──────────────────────────────────
            if config.backend == "cloudflare" {
                #[cfg(feature = "cloudflare")]
                {
                    use raptor_core::cloudflare::CloudflareClient;

                    let client = match CloudflareClient::new(
                        config.cf_account_id.clone(),
                        config.cf_api_token.clone(),
                    ) {
                        Some(c) => c,
                        None => {
                            println!("{}", CloudflareClient::not_configured_message());
                            std::process::exit(1);
                        }
                    };

                    if config.ignore_robots && !quiet {
                        println!(
                            "  {} --ignore-robots is not supported in Cloudflare mode (ignored)",
                            style("\u{26a0}").yellow(),
                        );
                    }

                    if !quiet {
                        println!(
                            "  {} Cloudflare backend \u{2014} JS rendering enabled",
                            style("\u{2601}").cyan(),
                        );
                        println!();
                    }

                    let start_time = std::time::Instant::now();

                    let pb = ProgressBar::new(0);
                    pb.set_style(
                        ProgressStyle::with_template(
                            "  {spinner:.green} Discovering {pos}/{len} pages  [{elapsed_precise}]  {msg}",
                        )
                        .unwrap()
                        .tick_chars("\u{280b}\u{2819}\u{2839}\u{2838}\u{283c}\u{2834}\u{2826}\u{2827}\u{2807}\u{280f}"),
                    );
                    pb.enable_steady_tick(std::time::Duration::from_millis(100));

                    let (event_tx, mut event_rx) = tokio::sync::mpsc::unbounded_channel::<CrawlEvent>();

                    let cf_handle = {
                        let client = client.clone();
                        let seed_url = config.seed_url.clone();
                        let max_pages = config.max_pages;
                        let max_depth = config.max_depth;
                        let follow_subdomains = config.follow_subdomains;
                        tokio::spawn(async move {
                            raptor_core::cloudflare::crawl::run_cf_crawl(
                                &client,
                                &seed_url,
                                max_pages,
                                max_depth,
                                follow_subdomains,
                                Some(event_tx),
                            )
                            .await
                        })
                    };

                    // Listen for events from CF crawl
                    let mut phase2_started = false;
                    let mut pages_retrieved: u64 = 0;
                    while let Some(event) = event_rx.recv().await {
                        match event {
                            CrawlEvent::PageCrawled { url, status, .. } => {
                                if !phase2_started {
                                    phase2_started = true;
                                    pb.set_style(
                                        ProgressStyle::with_template(
                                            "  {spinner:.cyan} Rendering {pos}/{len} pages  [{elapsed_precise}]",
                                        )
                                        .unwrap()
                                        .tick_chars("\u{280b}\u{2819}\u{2839}\u{2838}\u{283c}\u{2834}\u{2826}\u{2827}\u{2807}\u{280f}"),
                                    );
                                    pb.set_position(0);
                                }
                                pages_retrieved += 1;
                                pb.set_position(pages_retrieved);
                                if verbose {
                                    let status_style = if status >= 400 {
                                        style(status).red()
                                    } else if status >= 300 {
                                        style(status).yellow()
                                    } else {
                                        style(status).green()
                                    };
                                    pb.println(format!(
                                        "  {} {} {}",
                                        status_style,
                                        url,
                                        style("\u{2713}").green()
                                    ));
                                }
                            }
                            CrawlEvent::PageError { url, error } => {
                                if !quiet {
                                    pb.println(format!(
                                        "  {} {} \u{2014} {}",
                                        style("\u{2717}").red(),
                                        url,
                                        style(&error).red()
                                    ));
                                }
                            }
                            CrawlEvent::QueueUpdate {
                                crawled,
                                estimated_total,
                                ..
                            } => {
                                pb.set_length(estimated_total as u64);
                                pb.set_position(crawled as u64);
                            }
                            _ => {}
                        }
                    }

                    pb.finish_and_clear();

                    let (mut pages, _browser_seconds, pages_crawled, pages_errored, pages_skipped_robots) =
                        cf_handle.await??;

                    let duration_ms = start_time.elapsed().as_millis() as u64;

                    if !config.skip_header_check {
                        println!("  {} Fetching security headers...", style("◆").green());
                        raptor_core::cloudflare::crawl::run_header_requests(
                            &mut pages,
                            &config.user_agent,
                            config.timeout_seconds,
                            config.concurrency,
                        ).await;
                    }

                    if !quiet {
                        let duration = duration_ms as f64 / 1000.0;
                        println!(
                            "  {} Crawl complete \u{2014} {} pages in {:.1}s",
                            style("\u{2713}").green(),
                            pages_crawled,
                            duration,
                        );
                        println!();
                    }

                    let mut result = run_post_crawl_pipeline(
                        pages,
                        &config,
                        duration_ms,
                        pages_crawled + pages_errored + pages_skipped_robots,
                        pages_crawled,
                        pages_skipped_robots,
                        pages_errored,
                        "cloudflare",
                    )?;

                    if !quiet {
                        // Summary section
                        println!("  {}", style("Summary:").bold());

                        let grade_str = &result.summary.grade;
                        let score = result.summary.health_score;
                        match grade_str.as_str() {
                            "A" | "B" => println!(
                                "    Health   {} ({}/100)",
                                style(grade_str).green().bold(),
                                score,
                            ),
                            "C" => println!(
                                "    Health   {} ({}/100)",
                                style(grade_str).yellow().bold(),
                                score,
                            ),
                            _ => println!(
                                "    Health   {} ({}/100)",
                                style(grade_str).red().bold(),
                                score,
                            ),
                        }

                        println!(
                            "    Response {}ms avg \u{00b7} p50: {}ms \u{00b7} p95: {}ms",
                            result.summary.avg_response_time_ms,
                            result.summary.response_time_p50_ms,
                            result.summary.response_time_p95_ms,
                        );

                        let total_issues = result.summary.total_issues;
                        if total_issues > 0 {
                            println!(
                                "    Issues   {} found ({} critical \u{00b7} {} warning \u{00b7} {} info)",
                                style(total_issues).yellow(),
                                style(result.summary.critical_issues).red(),
                                result.summary.warning_issues,
                                result.summary.info_issues,
                            );

                            let mut cats: Vec<_> = result.summary
                                .issues_by_category
                                .iter()
                                .filter(|(_, s)| s.issues_found > 0)
                                .collect();
                            cats.sort_by(|a, b| {
                                b.1.critical
                                    .cmp(&a.1.critical)
                                    .then(b.1.warning.cmp(&a.1.warning))
                                    .then(b.1.affected_urls.cmp(&a.1.affected_urls))
                            });
                            for (name, cat_summary) in cats.iter().take(3) {
                                println!(
                                    "             {} \u{2014} {} issues, {} URLs",
                                    style(name).dim(),
                                    cat_summary.issues_found,
                                    cat_summary.affected_urls,
                                );
                            }
                        } else {
                            println!("    Issues   {}", style("None found").green());
                        }
                        println!();
                    }

                    // Apply export settings
                    result.export_settings = raptor_core::models::crawl_result::ExportSettings {
                        include_body_text: config.include_body_text,
                        summary_only: config.summary_only,
                        format: if config.json_compact {
                            "compact".to_string()
                        } else {
                            "pretty".to_string()
                        },
                    };

                    let domain = &result.crawl_metadata.domain;

                    // Write JSON output
                    let json_path = config
                        .output_path
                        .clone()
                        .unwrap_or_else(|| {
                            let date = &result.crawl_metadata.crawl_date[..10];
                            format!("crawl-{}-{}.json", domain, date)
                        });

                    let json = raptor_core::report::json::serialize_crawl_result(&result)?;
                    std::fs::write(&json_path, &json)?;

                    if !quiet {
                        println!("  {}", style("Output:").bold());
                        println!("    JSON  {}", style(&json_path).cyan());
                    }

                    // Write CSV if enabled
                    if config.generate_csv {
                        let csv_path = json_path.replace(".json", ".csv");
                        let csv_data = raptor_core::report::csv::generate_csv(&result)?;
                        std::fs::write(&csv_path, &csv_data)?;
                        if !quiet {
                            println!("    CSV   {}", style(&csv_path).cyan());
                        }
                    }

                    // Write HTML report if enabled
                    if config.generate_html {
                        let html_path = json_path.replace(".json", ".html");
                        let html = raptor_core::report::html::render_html_report(&result)?;
                        std::fs::write(&html_path, &html)?;
                        if !quiet {
                            println!("    HTML  {}", style(&html_path).cyan());
                        }
                    }

                    if !quiet {
                        println!();
                        println!("  {}", style("Next:").dim());
                        println!(
                            "    {}",
                            style(format!("raptor entity {} --compare --sdi", &json_path)).cyan()
                        );
                        println!(
                            "    {}",
                            style(format!("raptor link {}", &json_path)).cyan()
                        );
                        println!();
                    }

                    return Ok(());
                }

                #[cfg(not(feature = "cloudflare"))]
                {
                    eprintln!(
                        "  {} Cloudflare backend requires the 'cloudflare' feature.",
                        style("\u{2717}").red(),
                    );
                    eprintln!("    Rebuild with: cargo build --features cloudflare");
                    std::process::exit(1);
                }
            }

            // Create event channel
            let (event_tx, mut event_rx) = mpsc::channel::<CrawlEvent>(256);

            // Spawn the crawler
            let crawl_handle =
                tokio::spawn(async move { raptor_core::crawler::crawl(config, event_tx).await });

            // Progress bar
            let pb = ProgressBar::new(0);
            pb.set_style(
                ProgressStyle::with_template(
                    "  {spinner:.green} Crawling {pos}/{len} pages  [{elapsed_precise}]  {msg}",
                )
                .unwrap()
                .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏"),
            );
            pb.enable_steady_tick(std::time::Duration::from_millis(100));

            // Listen for events
            while let Some(event) = event_rx.recv().await {
                match event {
                    CrawlEvent::Started { domain, .. } => {
                        if !quiet {
                            pb.set_message(domain.to_string());
                        }
                    }
                    CrawlEvent::RobotsFetched {
                        rules_count,
                        crawl_delay,
                    } => {
                        if !quiet {
                            let delay_msg = crawl_delay
                                .map(|d| format!(", crawl-delay: {}s", d))
                                .unwrap_or_default();
                            pb.println(format!(
                                "  {} robots.txt: {} rules{}",
                                style("\u{25cf}").green(),
                                rules_count,
                                delay_msg
                            ));
                        }
                    }
                    CrawlEvent::PageCrawled { url, status, .. } => {
                        if verbose {
                            let status_style = if status >= 400 {
                                style(status).red()
                            } else if status >= 300 {
                                style(status).yellow()
                            } else {
                                style(status).green()
                            };
                            pb.println(format!(
                                "  {} {} {}",
                                status_style,
                                url,
                                style("\u{2713}").green()
                            ));
                        }
                    }
                    CrawlEvent::PageError { url, error } => {
                        if !quiet {
                            pb.println(format!(
                                "  {} {} \u{2014} {}",
                                style("\u{2717}").red(),
                                url,
                                style(&error).red()
                            ));
                        }
                    }
                    CrawlEvent::QueueUpdate {
                        crawled,
                        estimated_total,
                        ..
                    } => {
                        pb.set_length(estimated_total as u64);
                        pb.set_position(crawled as u64);
                    }
                    CrawlEvent::Completed { result } => {
                        pb.finish_and_clear();
                        if !quiet {
                            let duration = result.crawl_metadata.duration_ms as f64 / 1000.0;

                            println!(
                                "  {} Crawl complete \u{2014} {} pages in {:.1}s",
                                style("\u{2713}").green(),
                                result.summary.total_pages,
                                duration
                            );
                            println!();

                            // Summary section
                            println!("  {}", style("Summary:").bold());

                            // Health score with colored grade
                            let grade = &result.summary.grade;
                            let score = result.summary.health_score;
                            match grade.as_str() {
                                "A" | "B" => println!(
                                    "    Health   {} ({}/100)",
                                    style(grade).green().bold(),
                                    score,
                                ),
                                "C" => println!(
                                    "    Health   {} ({}/100)",
                                    style(grade).yellow().bold(),
                                    score,
                                ),
                                _ => println!(
                                    "    Health   {} ({}/100)",
                                    style(grade).red().bold(),
                                    score,
                                ),
                            }

                            // Response time
                            println!(
                                "    Response {}ms avg \u{00b7} p50: {}ms \u{00b7} p95: {}ms",
                                result.summary.avg_response_time_ms,
                                result.summary.response_time_p50_ms,
                                result.summary.response_time_p95_ms,
                            );

                            // Issues
                            let total_issues = result.summary.total_issues;
                            if total_issues > 0 {
                                println!(
                                    "    Issues   {} found ({} critical \u{00b7} {} warning \u{00b7} {} info)",
                                    style(total_issues).yellow(),
                                    style(result.summary.critical_issues).red(),
                                    result.summary.warning_issues,
                                    result.summary.info_issues,
                                );

                                // Top categories by issue count
                                let mut cats: Vec<_> = result
                                    .summary
                                    .issues_by_category
                                    .iter()
                                    .filter(|(_, s)| s.issues_found > 0)
                                    .collect();
                                cats.sort_by(|a, b| {
                                    b.1.critical
                                        .cmp(&a.1.critical)
                                        .then(b.1.warning.cmp(&a.1.warning))
                                        .then(b.1.affected_urls.cmp(&a.1.affected_urls))
                                });
                                for (name, summary) in cats.iter().take(3) {
                                    println!(
                                        "             {} \u{2014} {} issues, {} URLs",
                                        style(name).dim(),
                                        summary.issues_found,
                                        summary.affected_urls,
                                    );
                                }
                            } else {
                                println!("    Issues   {}", style("None found").green(),);
                            }
                            println!();
                        }
                    }
                }
            }

            // Wait for crawler to finish and get the result
            let mut result = crawl_handle.await??;

            // Detect JS-rendered pages
            if let Some((js_count, total_count)) = raptor_core::crawler::detect_js_rendering(&result.pages) {
                println!(
                    "\n  {} {} of {} pages appear to be JavaScript-rendered.",
                    style("\u{26a0}").yellow(), js_count, total_count,
                );
                println!("    {}", style("Re-run with --backend cloudflare for better results.").dim());
                println!();
            }

            // Apply export settings from config
            result.export_settings = raptor_core::models::crawl_result::ExportSettings {
                include_body_text: result.crawl_metadata.settings.include_body_text,
                summary_only: result.crawl_metadata.settings.summary_only,
                format: if result.crawl_metadata.settings.json_compact {
                    "compact".to_string()
                } else {
                    "pretty".to_string()
                },
            };

            let generate_csv_flag = result.crawl_metadata.settings.generate_csv;

            // Write JSON output
            let json_path = result
                .crawl_metadata
                .settings
                .output_path
                .clone()
                .unwrap_or_else(|| {
                    let date = &result.crawl_metadata.crawl_date[..10]; // YYYY-MM-DD
                    format!("crawl-{}-{}.json", result.crawl_metadata.domain, date)
                });

            let json = raptor_core::report::json::serialize_crawl_result(&result)?;
            std::fs::write(&json_path, &json)?;

            if !quiet {
                println!("  {}", style("Output:").bold());
                println!("    JSON  {}", style(&json_path).cyan());
            }

            // Write CSV if enabled
            if generate_csv_flag {
                let csv_path = json_path.replace(".json", ".csv");
                let csv_data = raptor_core::report::csv::generate_csv(&result)?;
                std::fs::write(&csv_path, &csv_data)?;
                if !quiet {
                    println!("    CSV   {}", style(&csv_path).cyan());
                }
            }

            // Write HTML report if enabled
            if result.crawl_metadata.settings.generate_html {
                let html_path = json_path.replace(".json", ".html");
                let html = raptor_core::report::html::render_html_report(&result)?;
                std::fs::write(&html_path, &html)?;
                if !quiet {
                    println!("    HTML  {}", style(&html_path).cyan());
                }
            }

            // Next steps
            if !quiet {
                println!();
                println!("  {}", style("Next:").dim());
                println!(
                    "    {}",
                    style(format!("raptor entity {} --compare --sdi", &json_path)).cyan()
                );
                println!(
                    "    {}",
                    style(format!("raptor link {}", &json_path)).cyan()
                );
                println!();
            }
        }
        Some(Commands::Entity { args }) => {
            dispatch_python_tool("raptor-entity", &args)?;
        }
        Some(Commands::Link { args }) => {
            dispatch_python_tool("raptor-link", &args)?;
        }
        Some(Commands::Fossil { args }) => {
            dispatch_python_tool("raptor-fossil", &args)?;
        }
        Some(Commands::Screenshot {
            url,
            output,
            full_page,
            format,
            quality,
            selector,
            viewport,
            cf_account_id,
            cf_api_token,
        }) => {
            #[cfg(feature = "cloudflare")]
            {
                use raptor_core::cloudflare::CloudflareClient;
                use raptor_core::cloudflare::screenshot::{take_screenshot, ScreenshotConfig};

                let client = match CloudflareClient::new(cf_account_id, cf_api_token) {
                    Some(c) => c,
                    None => {
                        println!("{}", CloudflareClient::not_configured_message());
                        std::process::exit(1);
                    }
                };

                // Parse viewport "WxH"
                let (vw, vh) = match viewport.split_once('x') {
                    Some((w, h)) => {
                        let w: u32 = w.parse().unwrap_or_else(|_| {
                            eprintln!(
                                "  {} Invalid viewport width: {}",
                                style("\u{2717}").red(),
                                w,
                            );
                            std::process::exit(1);
                        });
                        let h: u32 = h.parse().unwrap_or_else(|_| {
                            eprintln!(
                                "  {} Invalid viewport height: {}",
                                style("\u{2717}").red(),
                                h,
                            );
                            std::process::exit(1);
                        });
                        (w, h)
                    }
                    None => {
                        eprintln!(
                            "  {} Invalid viewport format: {} (expected WxH, e.g. 1920x1080)",
                            style("\u{2717}").red(),
                            viewport,
                        );
                        std::process::exit(1);
                    }
                };

                let config = ScreenshotConfig {
                    url: url.clone(),
                    full_page,
                    format: format.clone(),
                    quality,
                    selector,
                    viewport_width: vw,
                    viewport_height: vh,
                    ..Default::default()
                };

                let bytes = take_screenshot(&client, &config).await?;

                // Build default output path: screenshot-<domain>-<date>.<format>
                let out_path = match output {
                    Some(p) => p,
                    None => {
                        let domain = url::Url::parse(&url)
                            .ok()
                            .and_then(|u| u.host_str().map(|h| h.to_string()))
                            .unwrap_or_else(|| "unknown".to_string());
                        let date = chrono::Utc::now().format("%Y-%m-%d");
                        format!("screenshot-{}-{}.{}", domain, date, format)
                    }
                };

                std::fs::write(&out_path, &bytes)?;

                let size_kb = bytes.len() as f64 / 1024.0;
                println!(
                    "  {} Saved screenshot to {} ({:.1} KB)",
                    style("\u{2713}").green(),
                    style(&out_path).cyan(),
                    size_kb,
                );
            }

            #[cfg(not(feature = "cloudflare"))]
            {
                let _ = (url, output, full_page, format, quality, selector, viewport, cf_account_id, cf_api_token);
                eprintln!(
                    "  {} The screenshot command requires the 'cloudflare' feature.",
                    style("\u{2717}").red(),
                );
                eprintln!("    Rebuild with: cargo build --features cloudflare");
                std::process::exit(1);
            }
        }
        Some(Commands::Extract {
            url,
            prompt,
            schema,
            output,
            wait_for,
            cf_account_id,
            cf_api_token,
        }) => {
            #[cfg(feature = "cloudflare")]
            {
                use raptor_core::cloudflare::CloudflareClient;
                use raptor_core::cloudflare::extract;

                let client = match CloudflareClient::new(cf_account_id, cf_api_token) {
                    Some(c) => c,
                    None => {
                        println!("{}", CloudflareClient::not_configured_message());
                        std::process::exit(1);
                    }
                };

                // Load custom schema from file if provided
                let schema_str = match &schema {
                    Some(path) => {
                        let content = std::fs::read_to_string(path).unwrap_or_else(|e| {
                            eprintln!(
                                "  {} Failed to read schema file {}: {}",
                                style("\u{2717}").red(),
                                path,
                                e,
                            );
                            std::process::exit(1);
                        });
                        Some(content)
                    }
                    None => None,
                };

                let is_seo_preset = prompt.is_none() && schema_str.is_none();

                let result = extract::extract(
                    &client,
                    &url,
                    prompt.as_deref(),
                    schema_str.as_deref(),
                    wait_for.as_deref(),
                )
                .await?;

                if is_seo_preset {
                    // Formatted SEO output
                    let domain = url::Url::parse(&url)
                        .ok()
                        .and_then(|u| u.host_str().map(|h| h.to_string()))
                        .unwrap_or_else(|| "unknown".to_string());

                    println!(
                        "  {} {}",
                        style("Extract").green().bold(),
                        style(&url).cyan(),
                    );
                    println!();
                    println!("{}", extract::format_seo_result(&result));
                    println!();

                    // Auto-save or use --output
                    let out_path = match output {
                        Some(p) => p,
                        None => {
                            let date = chrono::Utc::now().format("%Y-%m-%d");
                            format!("extract-{}-{}.json", domain, date)
                        }
                    };

                    let json = serde_json::to_string_pretty(&result)
                        .unwrap_or_else(|_| result.to_string());
                    std::fs::write(&out_path, &json)?;

                    println!(
                        "  {} Saved to {}",
                        style("\u{2713}").green(),
                        style(&out_path).cyan(),
                    );
                } else {
                    // Custom prompt/schema — raw pretty JSON to stdout
                    let json = serde_json::to_string_pretty(&result)
                        .unwrap_or_else(|_| result.to_string());

                    if let Some(path) = output {
                        std::fs::write(&path, &json)?;
                        println!(
                            "  {} Saved to {}",
                            style("\u{2713}").green(),
                            style(&path).cyan(),
                        );
                    } else {
                        println!("{}", json);
                    }
                }
            }

            #[cfg(not(feature = "cloudflare"))]
            {
                let _ = (url, prompt, schema, output, wait_for, cf_account_id, cf_api_token);
                eprintln!(
                    "  {} The extract command requires the 'cloudflare' feature.",
                    style("\u{2717}").red(),
                );
                eprintln!("    Rebuild with: cargo build --features cloudflare");
                std::process::exit(1);
            }
        }
        Some(Commands::Inspect {
            url,
            rendered,
            compare,
            wait_for,
            output,
            cf_account_id,
            cf_api_token,
        }) => {
            use raptor_core::cloudflare::inspect::{
                format_compare_table, format_inspect_output, run_inspect, InspectMode,
            };

            // Determine mode: --compare wins over --rendered, default is Static
            let mode = if compare {
                InspectMode::Compare
            } else if rendered {
                InspectMode::Rendered
            } else {
                InspectMode::Static
            };

            // For Rendered/Compare modes we need a Cloudflare client
            let cf_client = if mode == InspectMode::Rendered || mode == InspectMode::Compare {
                #[cfg(feature = "cloudflare")]
                {
                    use raptor_core::cloudflare::CloudflareClient;

                    match CloudflareClient::new(cf_account_id.clone(), cf_api_token.clone()) {
                        Some(c) => Some(c),
                        None => {
                            println!("{}", CloudflareClient::not_configured_message());
                            std::process::exit(1);
                        }
                    }
                }
                #[cfg(not(feature = "cloudflare"))]
                {
                    let _ = (&cf_account_id, &cf_api_token);
                    eprintln!(
                        "  {} Rendered/compare modes require the 'cloudflare' feature.",
                        style("\u{2717}").red(),
                    );
                    eprintln!("    Rebuild with: cargo build --features cloudflare");
                    std::process::exit(1);
                }
            } else {
                None
            };

            let result = run_inspect(
                &url,
                mode.clone(),
                wait_for.as_deref(),
                cf_client.as_ref(),
            )
            .await?;

            // For Compare mode, print comparison table first
            if mode == InspectMode::Compare {
                if let (Some(sp), Some(si)) = (&result.static_page, &result.static_issues) {
                    println!(
                        "{}",
                        format_compare_table(&url, sp, &result.page, si, &result.issues)
                    );
                }
                println!();
                println!(
                    "  {}",
                    style("Full audit (rendered):").bold(),
                );
            }

            // Always print the primary inspection output
            println!(
                "{}",
                format_inspect_output(&url, &result.page, &result.issues)
            );

            // Save JSON if --output provided
            if let Some(path) = output {
                let json = serde_json::to_string_pretty(&result)?;
                std::fs::write(&path, &json)?;
                println!(
                    "  {} Saved to {}",
                    style("\u{2713}").green(),
                    style(&path).cyan(),
                );
            }
        }
        Some(Commands::Setup { integration, reinstall }) => {
            match integration.as_deref() {
                Some("cloudflare") | Some("cf") => {
                    setup_cloudflare().await?;
                }
                Some(other) => {
                    eprintln!("  {} Unknown integration: {}", style("✗").red(), other);
                    println!("  Available: cloudflare");
                    std::process::exit(1);
                }
                None => {
                    run_setup(reinstall)?;
                }
            }
        }
        Some(Commands::Version) => {
            println!("  {} \u{1F996}", style("Raptor v0.2.0").green().bold());

            println!("    crawl    0.2.0  {}", style("(built-in)").dim());

            for tool in &["raptor-entity", "raptor-link", "raptor-fossil"] {
                let label = tool.replace("raptor-", "");
                let padding = " ".repeat(9 - label.len());
                match find_python_tool(tool) {
                    Some(_) => {
                        println!(
                            "    {}{}0.2.0  {}",
                            label,
                            padding,
                            style("(installed)").green(),
                        );
                    }
                    None => {
                        println!(
                            "    {}{}       {}",
                            label,
                            padding,
                            style(format!("(not found \u{2014} pip install {})", tool)).dim(),
                        );
                    }
                }
            }
        }
    }

    Ok(())
}
