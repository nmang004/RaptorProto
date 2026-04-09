"""Build and analyze a directed link graph from Raptor crawl JSON."""

from __future__ import annotations

import re
from typing import Any
from urllib.parse import urlparse

import networkx as nx


def build_link_graph(
    crawl_data: dict[str, Any],
    min_links: int = 0,
    exclude_patterns: list[str] | None = None,
) -> nx.DiGraph:
    """Build a directed graph from crawl JSON data.

    Each page becomes a node. Each internal link becomes a directed edge.

    Args:
        crawl_data: Parsed crawl JSON matching the Raptor schema.
        min_links: Only keep nodes with at least this many total links (in+out).
        exclude_patterns: Regex patterns — URLs matching any pattern are excluded.

    Returns:
        A networkx DiGraph with node/edge attributes.
    """
    graph = nx.DiGraph()
    pages = crawl_data.get("pages", [])
    exclude_patterns = exclude_patterns or []

    # Pre-compute silos once
    silos = detect_silos(pages)

    # Add nodes
    for page in pages:
        url = page["url"]
        if any(re.search(pat, url) for pat in exclude_patterns):
            continue
        graph.add_node(
            url,
            title=page.get("title", ""),
            word_count=page.get("word_count", 0),
            status=page.get("status", 0),
            depth=page.get("depth", 0),
            silo=silos.get(url, "root"),
        )

    # Add edges (only if both source and target are in the graph)
    for page in pages:
        source = page["url"]
        if source not in graph:
            continue
        for link in page.get("internal_links", []):
            target = link["url"]
            if target in graph and source != target:
                graph.add_edge(
                    source,
                    target,
                    anchor=link.get("anchor", ""),
                    nofollow=link.get("nofollow", False),
                )

    # Filter by min total links (in + out degree)
    if min_links > 0:
        to_remove = [
            n for n in graph.nodes()
            if (graph.in_degree(n) + graph.out_degree(n)) < min_links
        ]
        graph.remove_nodes_from(to_remove)

    return graph


def detect_silos(pages: list[dict[str, Any]]) -> dict[str, str]:
    """Detect content silos from URL path segments.

    Uses the first path segment after the domain as the silo identifier.
    E.g., /services/mosquito-control -> "services"
          /blog/2026/post -> "blog"
          / -> "root"

    Returns:
        Dict mapping URL -> silo name.
    """
    silos: dict[str, str] = {}
    for page in pages:
        url = page["url"]
        parsed = urlparse(url)
        path_parts = [p for p in parsed.path.strip("/").split("/") if p]
        silo = path_parts[0] if path_parts else "root"
        silos[url] = silo
    return silos


def compute_graph_stats(graph: nx.DiGraph) -> dict[str, Any]:
    """Compute graph analysis metrics for the sidebar display.

    Returns dict with: total_nodes, total_edges, orphan_pages, most_linked,
    hub_pages, components, avg_links_per_page, silo_counts.
    """
    in_degrees = dict(graph.in_degree())
    out_degrees = dict(graph.out_degree())

    # Orphan pages: 0 inbound links, not the homepage (depth > 0)
    orphan_pages = sorted([
        node for node, degree in in_degrees.items()
        if degree == 0 and graph.nodes[node].get("depth", 0) > 0
    ])

    # Most linked pages (top 10 by inbound)
    most_linked = sorted(
        in_degrees.items(),
        key=lambda x: x[1],
        reverse=True,
    )[:10]

    # Hub pages (top 10% by outbound, minimum 1 outbound link)
    if out_degrees:
        sorted_out = sorted(out_degrees.values(), reverse=True)
        cutoff_index = max(0, len(sorted_out) // 10 - 1)
        threshold = sorted_out[cutoff_index] if sorted_out else 0
        hub_pages = sorted([
            n for n, d in out_degrees.items()
            if d >= threshold and d > 0
        ])
    else:
        hub_pages = []

    # Weakly connected components
    components = list(nx.weakly_connected_components(graph))

    # Average outbound links per page
    avg_links = (
        round(sum(out_degrees.values()) / len(out_degrees), 1)
        if out_degrees else 0.0
    )

    # Silo distribution
    silo_counts: dict[str, int] = {}
    for node in graph.nodes():
        silo = graph.nodes[node].get("silo", "root")
        silo_counts[silo] = silo_counts.get(silo, 0) + 1

    return {
        "total_nodes": graph.number_of_nodes(),
        "total_edges": graph.number_of_edges(),
        "orphan_pages": orphan_pages,
        "most_linked": most_linked,
        "hub_pages": hub_pages,
        "components": len(components),
        "avg_links_per_page": avg_links,
        "silo_counts": silo_counts,
    }


def compute_pagerank(graph: nx.DiGraph, alpha: float = 0.85) -> dict[str, float]:
    """Compute PageRank scores for all nodes.

    Args:
        graph: The link graph.
        alpha: Damping factor (default 0.85, standard PageRank).

    Returns:
        Dict mapping URL -> PageRank score (sums to ~1.0).
    """
    if graph.number_of_nodes() == 0:
        return {}
    return nx.pagerank(graph, alpha=alpha)
