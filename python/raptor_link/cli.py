"""CLI entry point for raptor-link."""

from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path

from raptor_common.style import RaptorConsole
from raptor_link.validator import validate_crawl_json, ValidationError


def main() -> None:
    parser = argparse.ArgumentParser(
        prog="raptor-link",
        description="Generate interactive internal link graph from Raptor crawl data",
    )
    parser.add_argument(
        "--version",
        action="version",
        version="%(prog)s 0.1.0",
    )
    parser.add_argument(
        "crawl_json",
        type=Path,
        help="Path to crawl JSON file produced by 'raptor crawl'",
    )
    parser.add_argument(
        "-o", "--output",
        type=Path,
        default=None,
        help="Output HTML file path [default: linkgraph-{domain}.html]",
    )
    parser.add_argument(
        "--min-links",
        type=int,
        default=0,
        help="Only show pages with at least N total links (in+out) [default: 0]",
    )
    parser.add_argument(
        "--color-by",
        choices=["silo", "depth", "status", "word_count"],
        default="silo",
        help="Color nodes by field [default: silo]",
    )
    parser.add_argument(
        "--exclude",
        action="append",
        default=[],
        metavar="PATTERN",
        help="Exclude URLs matching regex pattern (can be repeated)",
    )
    parser.add_argument(
        "-q", "--quiet",
        action="store_true",
        help="Suppress non-essential output (errors and file paths still shown)",
    )
    parser.add_argument(
        "--no-color",
        action="store_true",
        help="Disable colored output",
    )

    args = parser.parse_args()

    no_color = args.no_color or os.environ.get("NO_COLOR", "") != ""
    console = RaptorConsole(quiet=args.quiet, no_color=no_color)

    # --- Load and validate JSON ---
    if not args.crawl_json.exists():
        console.error(f"File not found: {args.crawl_json}")
        sys.exit(1)

    try:
        with open(args.crawl_json, encoding="utf-8") as f:
            crawl_data = json.load(f)
    except json.JSONDecodeError as e:
        console.error(f"Invalid JSON: {e}")
        sys.exit(1)

    try:
        validate_crawl_json(crawl_data)
    except ValidationError as e:
        console.error(f"Invalid crawl data: {e}")
        sys.exit(1)

    # --- Derive output path ---
    domain = crawl_data.get("crawl_metadata", {}).get("domain", "")
    if not domain:
        from urllib.parse import urlparse
        first_url = crawl_data["pages"][0]["url"]
        domain = urlparse(first_url).netloc or "unknown"

    if args.output is None:
        args.output = Path(f"linkgraph-{domain}.html")

    # --- Build graph and generate report ---
    from raptor_link.graph_builder import build_link_graph, compute_graph_stats
    from raptor_link.report import generate_html_report

    page_count = len(crawl_data.get("pages", []))
    console.header("link", domain, f"{page_count} pages")

    with console.status("Building link graph..."):
        graph = build_link_graph(
            crawl_data,
            min_links=args.min_links,
            exclude_patterns=args.exclude,
        )
        stats = compute_graph_stats(graph)

    console.success(
        f"{stats['total_nodes']} nodes, {stats['total_edges']} edges, "
        f"{len(stats['orphan_pages'])} orphans"
    )

    html = generate_html_report(graph, stats, domain, args.color_by)
    args.output.write_text(html, encoding="utf-8")

    console.output({"HTML": str(args.output)})

    json_name = args.crawl_json.stem
    console.next_steps([f"raptor entity {json_name} --compare --sdi"])
