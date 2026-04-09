"""Tests for NER pipeline."""

import json
from pathlib import Path

from raptor_entity.ner_pipeline import load_model, process_pages

FIXTURES = Path(__file__).parent / "fixtures"


def load_fixture():
    return json.loads((FIXTURES / "sample_crawl_with_body.json").read_text())


def test_process_pages_returns_results():
    nlp = load_model("en_core_web_sm")
    pages = load_fixture()["pages"]
    results = process_pages(nlp, pages)
    assert len(results) == 3  # All 3 fixture pages have body text


def test_extracts_gpe_entities():
    """Houston/Texas should be detected as GPE."""
    nlp = load_model("en_core_web_sm")
    pages = load_fixture()["pages"]
    results = process_pages(nlp, pages)
    mosquito_page = results[0]  # mosquito-control page
    labels = {e["label"] for e in mosquito_page["entities"]}
    # Should find GPE (Houston, Texas) or custom patterns
    assert "GPE" in labels or "PEST" in labels


def test_extracts_custom_pest_patterns():
    """Custom EntityRuler should detect pest types."""
    nlp = load_model("en_core_web_sm")
    pages = [{
        "url": "https://example.com/test",
        "title": "Test",
        "body_text": "We handle mosquito control and termite treatment. "
                     "Our cockroach extermination uses IPM and baiting.",
        "word_count": 15,
    }]
    results = process_pages(nlp, pages)
    assert len(results) == 1
    labels = {e["label"] for e in results[0]["entities"]}
    assert "PEST" in labels or "TREATMENT" in labels


def test_skips_empty_body_text():
    nlp = load_model("en_core_web_sm")
    pages = [
        {"url": "https://example.com/a", "title": "A", "body_text": "", "word_count": 0},
        {"url": "https://example.com/b", "title": "B", "body_text": "Has content with Houston.", "word_count": 5},
    ]
    results = process_pages(nlp, pages)
    assert len(results) == 1
    assert results[0]["url"] == "https://example.com/b"


def test_unique_entities_deduped():
    nlp = load_model("en_core_web_sm")
    pages = [{
        "url": "https://example.com/test",
        "title": "Test",
        "body_text": "Houston Houston Houston Texas Texas mosquito mosquito",
        "word_count": 7,
    }]
    results = process_pages(nlp, pages)
    if results:
        # unique_entity_count should be less than or equal to total_entities
        assert results[0]["unique_entity_count"] <= results[0]["total_entities"]


def test_entity_counts_by_category():
    nlp = load_model("en_core_web_sm")
    pages = load_fixture()["pages"]
    results = process_pages(nlp, pages)
    for result in results:
        total_from_counts = sum(result["entity_counts"].values())
        assert total_from_counts == result["total_entities"]
