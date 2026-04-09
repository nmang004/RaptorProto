"""Validate crawl JSON for raptor-entity consumption."""

from __future__ import annotations

from typing import Any


class ValidationError(Exception):
    """Raised when crawl JSON is missing required fields or body text."""


def validate_crawl_json(data: dict[str, Any]) -> None:
    """Validate crawl JSON has populated body_text for NER analysis.

    Checks:
    1. Basic structure (pages array exists and is non-empty)
    2. body_text is populated (not empty string) on at least some pages
    3. If export_settings.include_body_text is false, gives a clear error

    Raises ValidationError with actionable message on failure.
    """
    if not isinstance(data, dict):
        raise ValidationError("Crawl JSON root must be an object")

    if "pages" not in data:
        raise ValidationError("Crawl JSON missing 'pages' array")

    if not isinstance(data["pages"], list) or len(data["pages"]) == 0:
        raise ValidationError(
            "No pages in crawl JSON. Run 'raptor crawl' first."
        )

    # Check export_settings for body text inclusion
    export_settings = data.get("export_settings", {})
    if export_settings.get("include_body_text") is False:
        raise ValidationError(
            "This crawl JSON was exported without body text.\n"
            "  raptor entity requires body text for NER analysis.\n"
            "  Re-crawl with: raptor crawl <URL> --include-body-text"
        )

    # Check that at least some pages have non-empty body_text
    pages_with_text = sum(
        1 for p in data["pages"]
        if p.get("body_text", "").strip()
    )
    if pages_with_text == 0:
        raise ValidationError(
            "All pages have empty body_text.\n"
            "  raptor entity requires body text for NER analysis.\n"
            "  Re-crawl with: raptor crawl <URL> --include-body-text"
        )


def get_domain(data: dict[str, Any]) -> str:
    """Extract domain from crawl JSON, with fallback."""
    domain = data.get("crawl_metadata", {}).get("domain", "")
    if not domain and data.get("pages"):
        from urllib.parse import urlparse
        domain = urlparse(data["pages"][0]["url"]).netloc or "unknown"
    return domain or "unknown"
