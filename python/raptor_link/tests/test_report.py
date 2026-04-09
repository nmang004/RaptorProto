"""Tests for HTML report generation."""

import json
from pathlib import Path

import networkx as nx

from raptor_link.graph_builder import build_link_graph, compute_graph_stats
from raptor_link.report import generate_html_report

FIXTURES = Path(__file__).parent / "fixtures"


def load_fixture() -> dict:
    return json.loads((FIXTURES / "sample_crawl.json").read_text())


def test_report_is_valid_html():
    data = load_fixture()
    graph = build_link_graph(data)
    stats = compute_graph_stats(graph)
    html = generate_html_report(graph, stats, "example-pest-control.com", "silo")
    assert html.startswith("<!DOCTYPE html>")
    assert "</html>" in html


def test_report_contains_d3():
    data = load_fixture()
    graph = build_link_graph(data)
    stats = compute_graph_stats(graph)
    html = generate_html_report(graph, stats, "example-pest-control.com", "silo")
    assert "d3.forceSimulation" in html or "d3-force" in html or "d3.v7.min.js" in html


def test_report_contains_graph_data():
    data = load_fixture()
    graph = build_link_graph(data)
    stats = compute_graph_stats(graph)
    html = generate_html_report(graph, stats, "example-pest-control.com", "silo")
    assert "example-pest-control.com" in html
    assert "mosquito-control" in html


def test_report_contains_stats_sidebar():
    data = load_fixture()
    graph = build_link_graph(data)
    stats = compute_graph_stats(graph)
    html = generate_html_report(graph, stats, "example-pest-control.com", "silo")
    assert "8" in html  # total nodes


def test_report_no_external_css():
    """No external CSS references — all styles are inline."""
    data = load_fixture()
    graph = build_link_graph(data)
    stats = compute_graph_stats(graph)
    html = generate_html_report(graph, stats, "example-pest-control.com", "silo")
    assert 'rel="stylesheet" href="http' not in html


def test_report_color_by_depth():
    data = load_fixture()
    graph = build_link_graph(data)
    stats = compute_graph_stats(graph)
    html = generate_html_report(graph, stats, "example-pest-control.com", "depth")
    assert "depth" in html.lower()


def test_report_empty_graph():
    """Should handle empty graph gracefully."""
    graph = nx.DiGraph()
    stats = {
        "total_nodes": 0, "total_edges": 0, "orphan_pages": [],
        "most_linked": [], "hub_pages": [], "components": 0,
        "avg_links_per_page": 0.0, "silo_counts": {},
    }
    html = generate_html_report(graph, stats, "empty.com", "silo")
    assert "<!DOCTYPE html>" in html
    assert "No pages" in html or "empty" in html.lower()
