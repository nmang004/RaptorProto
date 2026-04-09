use anyhow::{Context, Result};
use tracing::{debug, warn};

/// Checks URLs against robots.txt rules.
pub struct RobotsChecker {
    rules: Vec<RobotsRule>,
    crawl_delay_secs: Option<u64>,
    sitemap_urls: Vec<String>,
    #[allow(dead_code)]
    user_agent: String,
}

#[derive(Debug, Clone)]
struct RobotsRule {
    path: String,
    allow: bool,
}

impl RobotsChecker {
    /// Parse robots.txt content for the given user agent.
    pub fn from_str(content: &str, user_agent: &str) -> Self {
        let mut rules = Vec::new();
        let mut crawl_delay_secs = None;
        let mut sitemap_urls = Vec::new();
        let mut in_matching_block = false;
        let ua_lower = user_agent.to_lowercase();

        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            let parts: Vec<&str> = line.splitn(2, ':').collect();
            if parts.len() != 2 {
                continue;
            }

            let directive = parts[0].trim().to_lowercase();
            let value = parts[1].trim();

            match directive.as_str() {
                "user-agent" => {
                    let val_lower = value.to_lowercase();
                    in_matching_block = val_lower == "*"
                        || ua_lower.contains(&val_lower)
                        || val_lower.contains(&ua_lower);
                }
                "disallow" if in_matching_block && !value.is_empty() => {
                    rules.push(RobotsRule {
                        path: value.to_string(),
                        allow: false,
                    });
                }
                "allow" if in_matching_block && !value.is_empty() => {
                    rules.push(RobotsRule {
                        path: value.to_string(),
                        allow: true,
                    });
                }
                "crawl-delay" if in_matching_block => {
                    if let Ok(delay) = value.parse::<u64>() {
                        crawl_delay_secs = Some(delay);
                    }
                }
                "sitemap" => {
                    if !value.is_empty() {
                        sitemap_urls.push(value.to_string());
                    }
                }
                _ => {}
            }
        }

        debug!(
            "Parsed robots.txt: {} rules, crawl-delay: {:?}, {} sitemaps",
            rules.len(),
            crawl_delay_secs,
            sitemap_urls.len()
        );

        Self {
            rules,
            crawl_delay_secs,
            sitemap_urls,
            user_agent: user_agent.to_string(),
        }
    }

    /// Fetch and parse robots.txt from a domain.
    pub async fn fetch(domain: &str, user_agent: &str) -> Result<Self> {
        let robots_url = format!("https://{}/robots.txt", domain);
        let client = reqwest::Client::new();

        match client.get(&robots_url).send().await {
            Ok(response) if response.status().is_success() => {
                let content = response
                    .text()
                    .await
                    .with_context(|| "Failed to read robots.txt body")?;
                Ok(Self::from_str(&content, user_agent))
            }
            Ok(response) => {
                warn!(
                    "robots.txt returned {}, allowing all paths",
                    response.status()
                );
                Ok(Self::from_str("", user_agent))
            }
            Err(e) => {
                warn!("Failed to fetch robots.txt: {}, allowing all paths", e);
                Ok(Self::from_str("", user_agent))
            }
        }
    }

    /// Check if a path is allowed by robots.txt rules.
    /// Allow rules take precedence over disallow when both match.
    pub fn is_allowed(&self, path: &str) -> bool {
        let mut dominated_by_allow = false;
        let mut dominated_by_disallow = false;
        let mut best_allow_len = 0;
        let mut best_disallow_len = 0;

        for rule in &self.rules {
            if path.starts_with(&rule.path) || (rule.path == "/" && !path.is_empty()) {
                let match_len = rule.path.len();
                if rule.allow {
                    if match_len >= best_allow_len {
                        best_allow_len = match_len;
                        dominated_by_allow = true;
                    }
                } else if match_len >= best_disallow_len {
                    best_disallow_len = match_len;
                    dominated_by_disallow = true;
                }
            }
        }

        if dominated_by_allow && dominated_by_disallow {
            // Longer match wins; if equal, allow wins
            best_allow_len >= best_disallow_len
        } else {
            !dominated_by_disallow
        }
    }

    pub fn sitemap_urls(&self) -> &[String] {
        &self.sitemap_urls
    }

    pub fn crawl_delay(&self) -> Option<u64> {
        self.crawl_delay_secs
    }

    pub fn rules_count(&self) -> usize {
        self.rules.len()
    }
}
