"""Tests for cross-page entity gap analysis."""

from raptor_entity.comparison import compare_silos, detect_silos


def test_detect_silos_groups_by_first_path():
    pages = [
        {"url": "https://example.com/services/a"},
        {"url": "https://example.com/services/b"},
        {"url": "https://example.com/locations/houston"},
        {"url": "https://example.com/"},
    ]
    silos = detect_silos(pages)
    assert silos["services"] == [
        "https://example.com/services/a",
        "https://example.com/services/b",
    ]
    assert silos["locations"] == ["https://example.com/locations/houston"]
    assert silos["root"] == ["https://example.com/"]


def test_compare_finds_entity_count_gap():
    entity_results = [
        {
            "url": "https://example.com/locations/houston",
            "entity_counts": {"GPE": 6, "ORG": 2},
            "unique_entities": {"GPE": ["houston", "midtown", "the heights", "river oaks", "sugar land", "katy"]},
            "total_entities": 8,
        },
        {
            "url": "https://example.com/locations/dallas",
            "entity_counts": {"GPE": 1, "ORG": 2},
            "unique_entities": {"GPE": ["dallas"]},
            "total_entities": 3,
        },
    ]
    pages = [
        {"url": "https://example.com/locations/houston"},
        {"url": "https://example.com/locations/dallas"},
    ]
    gaps = compare_silos(entity_results, pages)
    assert len(gaps) > 0
    dallas_gaps = [g for g in gaps if "dallas" in g["url"]]
    assert len(dallas_gaps) > 0
    # Dallas should be flagged for fewer GPE entities
    assert any("GPE" in g.get("gap_category", "") for g in dallas_gaps)


def test_compare_no_gaps_when_equal():
    entity_results = [
        {
            "url": "https://example.com/services/a",
            "entity_counts": {"PEST": 3},
            "unique_entities": {"PEST": ["mosquito", "termite", "ant"]},
            "total_entities": 3,
        },
        {
            "url": "https://example.com/services/b",
            "entity_counts": {"PEST": 3},
            "unique_entities": {"PEST": ["mosquito", "termite", "ant"]},
            "total_entities": 3,
        },
    ]
    pages = [
        {"url": "https://example.com/services/a"},
        {"url": "https://example.com/services/b"},
    ]
    gaps = compare_silos(entity_results, pages)
    # No significant gaps when counts are equal
    assert len(gaps) == 0


def test_compare_single_page_silo_no_gaps():
    """A silo with only one page can't have gaps."""
    entity_results = [
        {
            "url": "https://example.com/about",
            "entity_counts": {"ORG": 1},
            "unique_entities": {"ORG": ["example co"]},
            "total_entities": 1,
        },
    ]
    pages = [{"url": "https://example.com/about"}]
    gaps = compare_silos(entity_results, pages)
    assert len(gaps) == 0
