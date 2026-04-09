import pytest
from raptor_link.validator import validate_crawl_json, ValidationError


def test_valid_crawl_json():
    data = {
        "pages": [
            {"url": "https://example.com/", "status": 200, "internal_links": []}
        ]
    }
    validate_crawl_json(data)  # Should not raise


def test_missing_pages_key():
    with pytest.raises(ValidationError, match="missing 'pages'"):
        validate_crawl_json({"raptor_version": "0.1.0"})


def test_empty_pages():
    with pytest.raises(ValidationError, match="empty"):
        validate_crawl_json({"pages": []})


def test_page_missing_url():
    with pytest.raises(ValidationError, match="missing required field 'url'"):
        validate_crawl_json({"pages": [{"status": 200, "internal_links": []}]})


def test_page_missing_internal_links():
    with pytest.raises(ValidationError, match="missing required field 'internal_links'"):
        validate_crawl_json({"pages": [{"url": "https://example.com", "status": 200}]})


def test_not_a_dict():
    with pytest.raises(ValidationError, match="must be an object"):
        validate_crawl_json([1, 2, 3])
