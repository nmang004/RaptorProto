"""Tests for HTML report generation."""

import json
from pathlib import Path

from raptor_entity.ner_pipeline import load_model, process_pages
from raptor_entity.sdi import compute_sdi_scores
from raptor_entity.comparison import compare_silos
from raptor_entity.report import generate_html_report

FIXTURES = Path(__file__).parent / "fixtures"


def _run_pipeline():
    data = json.loads((FIXTURES / "sample_crawl_with_body.json").read_text())
    nlp = load_model("en_core_web_sm")
    pages = data["pages"]
    results = process_pages(nlp, pages)
    sdi = compute_sdi_scores(results)
    comparison = compare_silos(results, pages)
    return results, sdi, comparison


def test_report_valid_html():
    results, sdi, comparison = _run_pipeline()
    html = generate_html_report(results, sdi, comparison, "example-pest-control.com")
    assert html.startswith("<!DOCTYPE html>")
    assert "</html>" in html


def test_report_contains_domain():
    results, sdi, comparison = _run_pipeline()
    html = generate_html_report(results, sdi, comparison, "example-pest-control.com")
    assert "example-pest-control.com" in html


def test_report_contains_sdi_section():
    results, sdi, comparison = _run_pipeline()
    html = generate_html_report(results, sdi, comparison, "example-pest-control.com")
    assert "SDI" in html or "Semantic Density" in html


def test_report_contains_heatmap():
    results, sdi, comparison = _run_pipeline()
    html = generate_html_report(results, sdi, comparison, "example-pest-control.com")
    assert "heatmap" in html.lower() or "entity-grid" in html.lower() or "GPE" in html


def test_report_no_external_css():
    results, sdi, comparison = _run_pipeline()
    html = generate_html_report(results, sdi, comparison, "example-pest-control.com")
    assert 'rel="stylesheet" href="http' not in html


def test_report_without_sdi():
    results, _, comparison = _run_pipeline()
    html = generate_html_report(results, None, comparison, "example-pest-control.com")
    assert "<!DOCTYPE html>" in html


def test_report_without_comparison():
    results, sdi, _ = _run_pipeline()
    html = generate_html_report(results, sdi, None, "example-pest-control.com")
    assert "<!DOCTYPE html>" in html


def test_report_empty_results():
    html = generate_html_report([], None, None, "empty.com")
    assert "<!DOCTYPE html>" in html
    assert "No entity" in html or "no pages" in html.lower()


def test_report_has_tab_structure():
    results, sdi, comparison = _run_pipeline()
    html = generate_html_report(results, sdi, comparison, "example-pest-control.com")
    assert 'class="tab-bar"' in html
    assert "tab-overview" in html
    assert "tab-sdi" in html
    assert "tab-heatmap" in html
    assert "tab-entities" in html


def test_report_has_search_inputs():
    results, sdi, comparison = _run_pipeline()
    html = generate_html_report(results, sdi, comparison, "example-pest-control.com")
    assert "sdi-search" in html
    assert "freq-search" in html


def test_report_has_pagination():
    results, sdi, comparison = _run_pipeline()
    html = generate_html_report(results, sdi, comparison, "example-pest-control.com")
    assert "paginated" in html
    assert "data-page-size" in html


def test_report_gaps_collapsed_by_default():
    results, sdi, comparison = _run_pipeline()
    if comparison:
        html = generate_html_report(results, sdi, comparison, "example-pest-control.com")
        assert 'silo-group collapsed' in html
