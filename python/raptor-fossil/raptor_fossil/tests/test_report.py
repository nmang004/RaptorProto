"""Tests for HTML report generation."""

from pathlib import Path
from raptor_fossil.serp_parser import parse_serp_snapshots
from raptor_fossil.report import generate_html_report

FIXTURES = Path(__file__).parent / "fixtures"


def _build_test_data():
    html = (FIXTURES / "serp_modern.html").read_text(encoding="utf-8")
    snapshots = [
        {"timestamp": "20260101120000", "date": "2026-01-01", "html": html},
        {"timestamp": "20260201120000", "date": "2026-02-01", "html": html},
        {"timestamp": "20260301120000", "date": "2026-03-01", "html": html},
    ]
    rankings = parse_serp_snapshots(snapshots)
    return rankings, snapshots


def test_report_valid_html():
    rankings, snapshots = _build_test_data()
    html = generate_html_report("mosquito control houston", rankings, snapshots)
    assert html.startswith("<!DOCTYPE html>")
    assert "</html>" in html


def test_report_contains_keyword():
    rankings, snapshots = _build_test_data()
    html = generate_html_report("mosquito control houston", rankings, snapshots)
    assert "mosquito control houston" in html.lower()


def test_report_contains_domain_leaderboard():
    rankings, snapshots = _build_test_data()
    html = generate_html_report("mosquito control houston", rankings, snapshots)
    assert "example-pest.com" in html


def test_report_contains_snapshot_info():
    rankings, snapshots = _build_test_data()
    html = generate_html_report("mosquito control houston", rankings, snapshots)
    assert "3 snapshots" in html or "snapshot" in html.lower()


def test_report_no_external_css():
    rankings, snapshots = _build_test_data()
    html = generate_html_report("mosquito control houston", rankings, snapshots)
    assert 'rel="stylesheet" href="http' not in html


def test_report_contains_caveats():
    rankings, snapshots = _build_test_data()
    html = generate_html_report("mosquito control houston", rankings, snapshots)
    assert "caveat" in html.lower() or "coverage" in html.lower() or "limitation" in html.lower()


def test_report_empty_rankings():
    html = generate_html_report("no results keyword", [], [])
    assert "<!DOCTYPE html>" in html
    assert "no snapshot" in html.lower() or "no data" in html.lower()
