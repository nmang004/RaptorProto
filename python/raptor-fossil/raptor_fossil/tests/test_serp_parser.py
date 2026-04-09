"""Tests for Google SERP HTML parser."""

from pathlib import Path
from raptor_fossil.serp_parser import parse_serp_html, parse_serp_snapshots

FIXTURES = Path(__file__).parent / "fixtures"


def test_parse_modern_serp():
    html = (FIXTURES / "serp_modern.html").read_text(encoding="utf-8")
    results = parse_serp_html(html)
    assert len(results) == 3
    assert results[0]["position"] == 1
    assert "example-pest.com" in results[0]["url"]
    assert results[0]["title"] == "Mosquito Control Houston - Example Pest"


def test_parse_extracts_all_fields():
    html = (FIXTURES / "serp_modern.html").read_text(encoding="utf-8")
    results = parse_serp_html(html)
    for r in results:
        assert "position" in r
        assert "url" in r
        assert "title" in r
        assert "snippet" in r
        assert r["url"].startswith("http")


def test_parse_empty_html():
    results = parse_serp_html("<html><body>No results</body></html>")
    assert results == []


def test_parse_serp_snapshots():
    html = (FIXTURES / "serp_modern.html").read_text(encoding="utf-8")
    snapshots = [
        {"timestamp": "20260101", "date": "2026-01-01", "html": html},
        {"timestamp": "20260201", "date": "2026-02-01", "html": html},
    ]
    timeline = parse_serp_snapshots(snapshots)
    assert len(timeline) == 2
    assert timeline[0]["date"] == "2026-01-01"
    assert timeline[0]["result_count"] == 3


def test_parse_google_redirect_url():
    """Should unwrap /url?q=... redirect URLs."""
    html = (FIXTURES / "serp_modern.html").read_text(encoding="utf-8")
    results = parse_serp_html(html)
    for r in results:
        assert "/url?" not in r["url"]
        assert r["url"].startswith("https://")
