"""End-to-end integration tests."""

import json
from pathlib import Path

from raptor_link.graph_builder import build_link_graph, compute_graph_stats
from raptor_link.report import generate_html_report

FIXTURES = Path(__file__).parent / "fixtures"


def test_full_pipeline():
    """Run the full pipeline and verify output consistency."""
    data = json.loads((FIXTURES / "sample_crawl.json").read_text())
    graph = build_link_graph(data)
    stats = compute_graph_stats(graph)
    html = generate_html_report(graph, stats, "example-pest-control.com", "silo")

    # Verify consistency between stats and report
    assert str(stats["total_nodes"]) in html
    assert "<!DOCTYPE html>" in html
    assert len(html) > 1000  # Not trivially small


def test_all_color_modes():
    """Verify all color modes produce valid output."""
    data = json.loads((FIXTURES / "sample_crawl.json").read_text())

    for mode in ["silo", "depth", "status", "word_count"]:
        graph = build_link_graph(data)
        stats = compute_graph_stats(graph)
        html = generate_html_report(graph, stats, "example-pest-control.com", mode)
        assert "<!DOCTYPE html>" in html
        assert len(html) > 1000


def test_single_page_graph():
    """A site with just one page should render without errors."""
    data = {
        "crawl_metadata": {"domain": "single.com"},
        "pages": [
            {"url": "https://single.com/", "status": 200, "title": "Home",
             "word_count": 100, "depth": 0, "internal_links": []}
        ]
    }
    graph = build_link_graph(data)
    stats = compute_graph_stats(graph)
    html = generate_html_report(graph, stats, "single.com", "silo")
    assert "<!DOCTYPE html>" in html
    assert "single.com" in html


def test_large_exclude_leaves_no_nodes():
    """Excluding everything should produce the empty report."""
    data = json.loads((FIXTURES / "sample_crawl.json").read_text())
    graph = build_link_graph(data, exclude_patterns=[r".*"])
    stats = compute_graph_stats(graph)
    html = generate_html_report(graph, stats, "example-pest-control.com", "silo")
    assert "No pages" in html or "empty" in html.lower()
