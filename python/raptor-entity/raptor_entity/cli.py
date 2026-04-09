"""CLI entry point for raptor-entity."""

from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path

from raptor_common.style import RaptorConsole
from raptor_entity.validator import validate_crawl_json, ValidationError, get_domain


def main() -> None:
    parser = argparse.ArgumentParser(
        prog="raptor-entity",
        description="NER + semantic density analysis from Raptor crawl data",
    )
    parser.add_argument(
        "--version",
        action="version",
        version="%(prog)s 0.1.0",
    )
    parser.add_argument(
        "crawl_json",
        type=Path,
        help="Path to crawl JSON file (must include body text: raptor crawl --include-body-text)",
    )
    parser.add_argument("-o", "--output", type=Path, default=None)
    parser.add_argument(
        "--model",
        default="en_core_web_sm",
        help="spaCy model name [default: en_core_web_sm]",
    )
    parser.add_argument(
        "--min-words",
        type=int,
        default=100,
        help="Skip pages with fewer than N words [default: 100]",
    )
    parser.add_argument(
        "--compare",
        action="store_true",
        help="Enable cross-page entity comparison by silo",
    )
    parser.add_argument(
        "--sdi",
        action="store_true",
        help="Include Semantic Density Index scores",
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

    # --- Load and validate ---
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
        console.error(str(e))
        sys.exit(1)

    domain = get_domain(crawl_data)
    if args.output is None:
        args.output = Path(f"entities-{domain}.html")

    pages = crawl_data.get("pages", [])

    # Filter by min words AND non-empty body text
    eligible_pages = [
        p for p in pages
        if p.get("word_count", 0) >= args.min_words
        and p.get("body_text", "").strip()
    ]

    if not eligible_pages:
        console.error(
            f"No pages with >= {args.min_words} words and non-empty body text."
        )
        sys.exit(1)

    detail = (
        f"{len(eligible_pages)}/{len(pages)} pages "
        f"(>= {args.min_words} words with body text)"
    )
    console.header("entity", domain, detail)

    # --- Process ---
    # Deferred imports so validation errors surface before heavy spaCy load
    from raptor_entity.ner_pipeline import load_model
    from raptor_entity.sdi import compute_sdi_scores
    from raptor_entity.comparison import compare_silos
    from raptor_entity.report import generate_html_report

    with console.status("Loading spaCy model..."):
        nlp = load_model(args.model)

    # Inline NER loop with progress bar
    with console.progress("Processing pages") as progress:
        task = progress.add_task("Processing pages", total=len(eligible_pages))
        entity_results = []
        for page in eligible_pages:
            body_text = page.get("body_text", "")
            if not body_text.strip():
                progress.advance(task)
                continue
            doc = nlp(body_text[:100_000])
            entities: dict[str, list[str]] = {}
            for ent in doc.ents:
                label = ent.label_
                entities.setdefault(label, [])
                entities[label].append(ent.text)
            entity_results.append({
                "url": page["url"],
                "word_count": page.get("word_count", 0),
                "entities": entities,
                "entity_count": sum(len(v) for v in entities.values()),
            })
            progress.advance(task)

    # Build report-compatible results with full entity metadata
    report_results = []
    for r in entity_results:
        entity_counts: dict[str, int] = {}
        entity_list: list[dict[str, str]] = []
        unique_entities: dict[str, set[str]] = {}
        for label, texts in r["entities"].items():
            entity_counts[label] = len(texts)
            for text in texts:
                entity_list.append({"text": text, "label": label})
                unique_entities.setdefault(label, set()).add(text.lower())
        report_results.append({
            "url": r["url"],
            "title": "",
            "word_count": r["word_count"],
            "depth": 0,
            "entity_counts": entity_counts,
            "entities": entity_list,
            "unique_entities": {k: sorted(v) for k, v in unique_entities.items()},
            "total_entities": len(entity_list),
            "unique_entity_count": sum(len(v) for v in unique_entities.values()),
        })

    if args.sdi:
        with console.status("Computing SDI scores..."):
            sdi_scores = compute_sdi_scores(report_results)
    else:
        sdi_scores = None

    if args.compare:
        with console.status("Comparing entity silos..."):
            comparison = compare_silos(report_results, eligible_pages)
    else:
        comparison = None

    html = generate_html_report(report_results, sdi_scores, comparison, domain)
    args.output.write_text(html, encoding="utf-8")

    total_entities = sum(r.get("entity_count", 0) for r in entity_results)
    console.success(
        f"Found {total_entities} entities across {len(entity_results)} pages"
    )
    console.output({"HTML": str(args.output)})

    json_name = args.crawl_json.stem
    console.next_steps([f"raptor link {json_name}"])
