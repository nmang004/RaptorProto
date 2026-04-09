"""Semantic Density Index scoring for crawl pages."""

from __future__ import annotations

from typing import Any


def compute_sdi_scores(entity_results: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Compute Semantic Density Index per page.

    SDI = total_entities / word_count

    Thresholds (based on empirical GEO research):
    - High:   > 0.06 (green) -- entity-rich, well-optimized content
    - Medium: 0.03 - 0.06 (yellow) -- adequate entity coverage
    - Low:    < 0.03 (red) -- thin on entities, may lack topical depth

    Args:
        entity_results: Output from process_pages().

    Returns:
        List of score dicts sorted by SDI descending.
    """
    scores = []
    for result in entity_results:
        word_count = result.get("word_count", 0)
        total_entities = result.get("total_entities", 0)

        sdi = round(total_entities / word_count, 4) if word_count > 0 else 0.0

        if sdi > 0.06:
            rating = "high"
        elif sdi >= 0.03:
            rating = "medium"
        else:
            rating = "low"

        scores.append({
            "url": result["url"],
            "word_count": word_count,
            "total_entities": total_entities,
            "sdi": sdi,
            "rating": rating,
        })

    scores.sort(key=lambda x: x["sdi"], reverse=True)
    return scores
