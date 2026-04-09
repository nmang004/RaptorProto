"""Cross-page entity comparison within URL silos."""

from __future__ import annotations

from typing import Any
from urllib.parse import urlparse


def detect_silos(pages: list[dict[str, Any]]) -> dict[str, list[str]]:
    """Group page URLs by their first path segment (silo).

    Returns:
        Dict mapping silo name -> list of URLs in that silo.
    """
    silos: dict[str, list[str]] = {}
    for page in pages:
        url = page["url"]
        parsed = urlparse(url)
        parts = [p for p in parsed.path.strip("/").split("/") if p]
        silo = parts[0] if parts else "root"
        silos.setdefault(silo, []).append(url)
    return silos


def compare_silos(
    entity_results: list[dict[str, Any]],
    pages: list[dict[str, Any]],
) -> list[dict[str, Any]]:
    """Compare entity profiles across pages within the same silo.

    For each silo with 2+ pages, identifies pages that have significantly
    fewer entities in a category compared to their siblings.

    Args:
        entity_results: Output from process_pages().
        pages: Original page dicts (used for silo detection).

    Returns:
        List of gap dicts with: url, silo, gap_category, page_count,
        silo_avg, recommendation.
    """
    silos = detect_silos(pages)
    results_by_url = {r["url"]: r for r in entity_results}
    gaps = []

    for silo_name, silo_urls in silos.items():
        # Only compare silos with 2+ pages
        silo_results = [results_by_url[u] for u in silo_urls if u in results_by_url]
        if len(silo_results) < 2:
            continue

        # For each entity category, compute silo average and find gaps
        all_categories: set[str] = set()
        for r in silo_results:
            all_categories.update(r.get("entity_counts", {}).keys())

        for category in sorted(all_categories):
            counts = [
                r.get("entity_counts", {}).get(category, 0)
                for r in silo_results
            ]
            avg = sum(counts) / len(counts)

            if avg < 3:
                continue  # Skip categories with trivial presence

            for r in silo_results:
                page_count = r.get("entity_counts", {}).get(category, 0)
                # Flag if page has less than 50% of silo average
                if page_count < avg * 0.5:
                    url_path = urlparse(r["url"]).path or "/"
                    gaps.append({
                        "url": r["url"],
                        "url_path": url_path,
                        "silo": silo_name,
                        "gap_category": category,
                        "page_count": page_count,
                        "silo_avg": round(avg, 1),
                        "recommendation": (
                            f"Page '{url_path}' has {page_count} {category} entities "
                            f"vs silo avg of {avg:.1f}. "
                            f"Consider adding more {_category_description(category)} content."
                        ),
                    })

    return gaps


def _category_description(category: str) -> str:
    """Human-readable description for entity categories."""
    descriptions = {
        "GPE": "location/city/neighborhood",
        "ORG": "organization/company",
        "PERSON": "person name",
        "PEST": "pest type",
        "TREATMENT": "treatment method",
        "FAC": "facility/landmark",
        "PRODUCT": "product/service name",
        "DATE": "date/time reference",
        "MONEY": "pricing/cost",
    }
    return descriptions.get(category, category.lower())
