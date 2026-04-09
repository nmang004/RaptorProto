"""Tests for Semantic Density Index scoring."""

from raptor_entity.sdi import compute_sdi_scores


def test_sdi_high_density():
    results = [{"url": "/a", "word_count": 1000, "total_entities": 80}]
    scores = compute_sdi_scores(results)
    assert scores[0]["sdi"] == 0.08
    assert scores[0]["rating"] == "high"


def test_sdi_medium_density():
    results = [{"url": "/a", "word_count": 1000, "total_entities": 40}]
    scores = compute_sdi_scores(results)
    assert scores[0]["sdi"] == 0.04
    assert scores[0]["rating"] == "medium"


def test_sdi_low_density():
    results = [{"url": "/a", "word_count": 500, "total_entities": 10}]
    scores = compute_sdi_scores(results)
    assert scores[0]["sdi"] == 0.02
    assert scores[0]["rating"] == "low"


def test_sdi_zero_words():
    results = [{"url": "/x", "word_count": 0, "total_entities": 5}]
    scores = compute_sdi_scores(results)
    assert scores[0]["sdi"] == 0.0
    assert scores[0]["rating"] == "low"


def test_sdi_sorted_descending():
    results = [
        {"url": "/low", "word_count": 1000, "total_entities": 10},
        {"url": "/high", "word_count": 1000, "total_entities": 80},
        {"url": "/mid", "word_count": 1000, "total_entities": 40},
    ]
    scores = compute_sdi_scores(results)
    assert scores[0]["url"] == "/high"
    assert scores[1]["url"] == "/mid"
    assert scores[2]["url"] == "/low"


def test_sdi_empty_input():
    scores = compute_sdi_scores([])
    assert scores == []


def test_sdi_includes_all_fields():
    results = [{"url": "/a", "word_count": 500, "total_entities": 30}]
    scores = compute_sdi_scores(results)
    score = scores[0]
    assert "url" in score
    assert "word_count" in score
    assert "total_entities" in score
    assert "sdi" in score
    assert "rating" in score
