"""Validate that crawl JSON has the fields raptor-link needs."""

from __future__ import annotations

from typing import Any


class ValidationError(Exception):
    """Raised when crawl JSON is missing required fields."""


def validate_crawl_json(data: dict[str, Any]) -> None:
    """Validate crawl JSON structure for raptor-link consumption.

    Checks that required top-level keys and per-page fields exist.
    Raises ValidationError with a descriptive message on failure.
    """
    if not isinstance(data, dict):
        raise ValidationError("Crawl JSON root must be an object")

    if "pages" not in data:
        raise ValidationError("Crawl JSON missing 'pages' array")

    if not isinstance(data["pages"], list):
        raise ValidationError("'pages' must be an array")

    if len(data["pages"]) == 0:
        raise ValidationError("'pages' array is empty — nothing to graph")

    required_page_fields = ["url", "status", "internal_links"]
    for i, page in enumerate(data["pages"]):
        for field in required_page_fields:
            if field not in page:
                raise ValidationError(
                    f"Page {i} ('{page.get('url', 'unknown')}') missing required field '{field}'"
                )

        if not isinstance(page.get("internal_links", []), list):
            raise ValidationError(
                f"Page {i} 'internal_links' must be an array"
            )
