"""Tests for CDX API client (unit tests with mocked HTTP)."""

from unittest.mock import patch, MagicMock
from raptor_fossil.cdx_client import fetch_snapshots


def test_fetch_snapshots_empty_response(tmp_path):
    """CDX API returning no results should return empty list."""
    mock_response = MagicMock()
    mock_response.status_code = 200
    mock_response.json.return_value = [["timestamp", "original", "statuscode", "length"]]
    mock_response.raise_for_status = MagicMock()

    with patch("raptor_fossil.cdx_client.requests.get", return_value=mock_response):
        result = fetch_snapshots("test query", cache_dir=tmp_path)
    assert result == []


def test_fetch_snapshots_api_error(tmp_path):
    """CDX API error should return empty list, not crash."""
    import requests as req
    with patch("raptor_fossil.cdx_client.requests.get", side_effect=req.ConnectionError("timeout")):
        result = fetch_snapshots("test query", cache_dir=tmp_path)
    assert result == []


def test_fetch_snapshots_uses_cache(tmp_path):
    """Cached snapshots should not trigger HTTP requests."""
    cache_file = tmp_path / "20260101120000-test_query.html"
    cache_file.write_text("<html>cached</html>")

    mock_cdx_response = MagicMock()
    mock_cdx_response.status_code = 200
    mock_cdx_response.json.return_value = [
        ["timestamp", "original", "statuscode", "length"],
        ["20260101120000", "https://google.com/search?q=test+query", "200", "12345"],
    ]
    mock_cdx_response.raise_for_status = MagicMock()

    with patch("raptor_fossil.cdx_client.requests.get", return_value=mock_cdx_response):
        result = fetch_snapshots("test query", cache_dir=tmp_path)

    assert len(result) == 1
    assert result[0]["html"] == "<html>cached</html>"
    assert result[0]["date"] == "2026-01-01"
