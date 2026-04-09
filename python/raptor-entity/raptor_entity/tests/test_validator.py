"""Tests for crawl JSON validation."""

import json
from pathlib import Path

import pytest

from raptor_entity.validator import validate_crawl_json, ValidationError, get_domain

FIXTURES = Path(__file__).parent / "fixtures"


def load_fixture():
    return json.loads((FIXTURES / "sample_crawl_with_body.json").read_text())


def test_valid_crawl_with_body_text():
    validate_crawl_json(load_fixture())  # Should not raise


def test_missing_pages():
    with pytest.raises(ValidationError, match="missing 'pages'"):
        validate_crawl_json({"raptor_version": "0.1.0"})


def test_empty_pages():
    with pytest.raises(ValidationError, match="No pages"):
        validate_crawl_json({"pages": []})


def test_body_text_not_included():
    """Should error when export_settings says body text was excluded."""
    data = load_fixture()
    data["export_settings"]["include_body_text"] = False
    with pytest.raises(ValidationError, match="without body text"):
        validate_crawl_json(data)


def test_all_body_text_empty():
    """Should error when all pages have empty body_text."""
    data = load_fixture()
    for page in data["pages"]:
        page["body_text"] = ""
    # Also set export_settings to true so it doesn't hit that check first
    data["export_settings"]["include_body_text"] = True
    with pytest.raises(ValidationError, match="empty body_text"):
        validate_crawl_json(data)


def test_not_a_dict():
    with pytest.raises(ValidationError, match="must be an object"):
        validate_crawl_json([1, 2, 3])


def test_get_domain_from_metadata():
    data = load_fixture()
    assert get_domain(data) == "example-pest-control.com"


def test_get_domain_fallback():
    data = {"pages": [{"url": "https://fallback.com/page"}]}
    assert get_domain(data) == "fallback.com"
