"""Command-line interface for Raptor Fossil."""

import argparse
import os
import re
import sys
from pathlib import Path

from raptor_common.style import RaptorConsole
from raptor_fossil import __version__


def build_parser():
    """Build and return the argument parser."""
    parser = argparse.ArgumentParser(
        prog="raptor-fossil",
        description="Historical SERP tracking via Wayback Machine",
    )
    parser.add_argument(
        "keyword",
        nargs="?",
        help="Search keyword to track",
    )
    parser.add_argument(
        "-o", "--output",
        type=Path,
        help="Output file path for the HTML report",
    )
    parser.add_argument(
        "--months",
        type=int,
        default=12,
        help="Number of months of history to fetch (default: 12)",
    )
    parser.add_argument(
        "--max-snapshots",
        type=int,
        default=50,
        help="Maximum number of snapshots to retrieve (default: 50)",
    )
    parser.add_argument(
        "--delay",
        type=float,
        default=2.0,
        help="Delay in seconds between Wayback requests (default: 2.0)",
    )
    parser.add_argument(
        "-k", "--keywords",
        type=Path,
        help="Path to file with keywords (one per line) for batch mode",
    )
    parser.add_argument(
        "--cache-dir",
        type=Path,
        default=Path(".raptor-fossil-cache"),
        help="Directory for cached snapshots (default: .raptor-fossil-cache)",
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
    parser.add_argument(
        "--version",
        action="version",
        version=f"raptor-fossil {__version__}",
    )
    return parser


def main(argv=None):
    """Entry point for the CLI."""
    parser = build_parser()
    args = parser.parse_args(argv)

    no_color = args.no_color or os.environ.get("NO_COLOR", "") != ""
    console = RaptorConsole(quiet=args.quiet, no_color=no_color)

    # Validate that keyword or --keywords is provided
    if not args.keyword and not args.keywords:
        parser.error("Either a keyword argument or --keywords file is required")

    # Build list of keywords to process
    keywords = []
    if args.keywords:
        keywords_path = args.keywords
        if not keywords_path.exists():
            console.error(f"Keywords file not found: {keywords_path}")
            sys.exit(1)
        text = keywords_path.read_text(encoding="utf-8")
        for line in text.splitlines():
            line = line.strip()
            if line:
                keywords.append(line)
        if not keywords:
            console.error("Keywords file is empty")
            sys.exit(1)
    else:
        keywords.append(args.keyword)

    # Deferred imports
    from raptor_fossil.cdx_client import fetch_snapshots
    from raptor_fossil.serp_parser import parse_serp_html
    from raptor_fossil.report import generate_html_report

    results_summary = []

    try:
        for keyword in keywords:
            detail = (
                f"months={args.months}, max={args.max_snapshots}, "
                f"delay={args.delay}s"
            )
            console.header("fossil", f'Tracking: "{keyword}"', detail)

            with console.progress("Fetching snapshots") as progress:
                task = progress.add_task("Fetching snapshots", total=None)
                snapshots = fetch_snapshots(
                    keyword,
                    months=args.months,
                    max_snapshots=args.max_snapshots,
                    delay=args.delay,
                    cache_dir=args.cache_dir,
                )
                progress.update(task, total=len(snapshots), completed=len(snapshots))

            # Inline SERP parsing with progress tracking
            with console.progress("Parsing SERPs") as progress:
                task = progress.add_task("Parsing SERPs", total=len(snapshots))
                rankings = []
                all_domains = set()
                for snap in snapshots:
                    results = parse_serp_html(snap["html"])
                    for domain in (r.get("domain", "") for r in results):
                        if domain:
                            all_domains.add(domain)
                    rankings.append({
                        "date": snap["date"],
                        "timestamp": snap["timestamp"],
                        "results": results,
                        "result_count": len(results),
                    })
                    progress.advance(task)

            # Determine output path
            if args.output and len(keywords) == 1:
                output_path = args.output
            else:
                # Strip special chars, collapse whitespace to underscores
                safe_name = re.sub(r"[^\w\s-]", "", keyword)
                safe_name = re.sub(r"[\s]+", "_", safe_name.strip())
                if not safe_name:
                    safe_name = "unnamed"
                output_path = Path(f"raptor-fossil-{safe_name}.html")

            html = generate_html_report(keyword, rankings, snapshots)
            output_path.write_text(html, encoding="utf-8")

            console.success(
                f"{len(snapshots)} snapshots, {len(all_domains)} domains"
            )
            console.output({"HTML": str(output_path)})

            results_summary.append({
                "keyword": keyword,
                "snapshots": len(snapshots),
                "domains": len(all_domains),
                "output": str(output_path),
            })
    except KeyboardInterrupt:
        console.error("Interrupted. Partial results may have been saved.")
        sys.exit(130)

    # Batch summary
    if len(keywords) > 1:
        console.success(f"Batch complete: {len(keywords)} keywords processed")
        for entry in results_summary:
            console.info(
                f"  {entry['keyword']}: {entry['snapshots']} snapshots "
                f"-> {entry['output']}"
            )
