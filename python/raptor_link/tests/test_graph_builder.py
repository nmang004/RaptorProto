"""Tests for link graph construction and analysis."""

import json
from pathlib import Path

import pytest

from raptor_link.graph_builder import (
    build_link_graph,
    compute_graph_stats,
    detect_silos,
    compute_pagerank,
)

FIXTURES = Path(__file__).parent / "fixtures"


def load_fixture() -> dict:
    return json.loads((FIXTURES / "sample_crawl.json").read_text())


# --- Fixture-based integration tests ---

class TestBuildLinkGraph:
    def test_node_count(self):
        graph = build_link_graph(load_fixture())
        assert graph.number_of_nodes() == 8

    def test_edge_count(self):
        """Fixture has 14 internal links as unique source->target pairs."""
        graph = build_link_graph(load_fixture())
        assert graph.number_of_edges() == 14

    def test_node_attributes(self):
        graph = build_link_graph(load_fixture())
        home = graph.nodes["https://example-pest-control.com/"]
        assert home["title"] == "Example Pest Control \u2014 Houston TX" or "Example Pest Control" in home["title"]
        assert home["word_count"] == 650
        assert home["status"] == 200
        assert home["depth"] == 0

    def test_edge_attributes(self):
        graph = build_link_graph(load_fixture())
        edge = graph.edges[
            "https://example-pest-control.com/",
            "https://example-pest-control.com/services",
        ]
        assert edge["anchor"] == "Our Services"

    def test_silo_assigned_to_nodes(self):
        graph = build_link_graph(load_fixture())
        mosquito = graph.nodes["https://example-pest-control.com/services/mosquito-control"]
        assert mosquito["silo"] == "services"

    def test_min_links_filters_nodes(self):
        graph = build_link_graph(load_fixture(), min_links=3)
        assert graph.number_of_nodes() < 8

    def test_exclude_pattern(self):
        graph = build_link_graph(load_fixture(), exclude_patterns=[r"/blog"])
        urls = list(graph.nodes())
        assert not any("/blog" in u for u in urls)
        assert graph.number_of_nodes() == 7

    def test_exclude_multiple_patterns(self):
        graph = build_link_graph(
            load_fixture(),
            exclude_patterns=[r"/blog", r"/about"],
        )
        assert graph.number_of_nodes() == 6


class TestDetectSilos:
    def test_service_pages_share_silo(self):
        pages = load_fixture()["pages"]
        silos = detect_silos(pages)
        assert silos["https://example-pest-control.com/services"] == "services"
        assert silos["https://example-pest-control.com/services/mosquito-control"] == "services"
        assert silos["https://example-pest-control.com/services/termite-control"] == "services"

    def test_root_page_silo(self):
        pages = load_fixture()["pages"]
        silos = detect_silos(pages)
        assert silos["https://example-pest-control.com/"] == "root"

    def test_distinct_silos(self):
        pages = load_fixture()["pages"]
        silos = detect_silos(pages)
        assert silos["https://example-pest-control.com/about"] == "about"
        assert silos["https://example-pest-control.com/blog"] == "blog"
        assert silos["https://example-pest-control.com/locations"] == "locations"


class TestComputeGraphStats:
    def test_total_counts(self):
        graph = build_link_graph(load_fixture())
        stats = compute_graph_stats(graph)
        assert stats["total_nodes"] == 8
        assert stats["total_edges"] == 14

    def test_orphan_detection(self):
        data = load_fixture()
        data["pages"].append({
            "url": "https://example-pest-control.com/hidden-landing",
            "status": 200,
            "title": "Hidden Landing",
            "word_count": 100,
            "depth": 5,
            "internal_links": [],
            "external_links": [],
        })
        graph = build_link_graph(data)
        stats = compute_graph_stats(graph)
        assert "https://example-pest-control.com/hidden-landing" in stats["orphan_pages"]

    def test_most_linked(self):
        graph = build_link_graph(load_fixture())
        stats = compute_graph_stats(graph)
        top_url, top_count = stats["most_linked"][0]
        assert "example-pest-control.com" in top_url
        assert top_count > 0

    def test_hub_pages(self):
        graph = build_link_graph(load_fixture())
        stats = compute_graph_stats(graph)
        assert any("example-pest-control.com/" == u or "example-pest-control.com" in u
                    for u in stats["hub_pages"])

    def test_components_connected(self):
        graph = build_link_graph(load_fixture())
        stats = compute_graph_stats(graph)
        assert stats["components"] == 1

    def test_avg_links(self):
        graph = build_link_graph(load_fixture())
        stats = compute_graph_stats(graph)
        assert stats["avg_links_per_page"] > 0


class TestPageRank:
    def test_pagerank_returns_scores(self):
        graph = build_link_graph(load_fixture())
        ranks = compute_pagerank(graph)
        assert len(ranks) == 8
        assert all(0 < v < 1 for v in ranks.values())
        assert abs(sum(ranks.values()) - 1.0) < 0.01

    def test_home_has_high_pagerank(self):
        graph = build_link_graph(load_fixture())
        ranks = compute_pagerank(graph)
        home_rank = ranks["https://example-pest-control.com/"]
        sorted_ranks = sorted(ranks.values(), reverse=True)
        assert home_rank >= sorted_ranks[2]
