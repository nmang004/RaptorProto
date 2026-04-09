"""Fetch archived Google SERP snapshots from the Wayback Machine CDX API."""

import re
import time
from datetime import datetime, timedelta, timezone
from pathlib import Path
from urllib.parse import quote_plus

import requests


CDX_API_URL = "https://web.archive.org/cdx/search/cdx"
WAYBACK_URL = "https://web.archive.org/web"
_HEADERS = {"User-Agent": "Raptor/0.1.0 (SEO audit tool; +https://codeberg.org/ZenithDevHQ/Raptor)"}


def _safe_keyword(keyword):
    """Convert keyword to a filesystem-safe string."""
    return re.sub(r"[^a-zA-Z0-9_-]", "_", keyword)


def fetch_snapshots(
    keyword,
    months=12,
    max_snapshots=50,
    delay=2.0,
    cache_dir=Path(".raptor-fossil-cache"),
):
    """Fetch archived SERP snapshots for a keyword from the Wayback Machine.

    Args:
        keyword: Search keyword to look up.
        months: Number of months of history to fetch.
        max_snapshots: Maximum number of CDX results to request.
        delay: Seconds to wait between Wayback fetch requests.
        cache_dir: Directory to cache fetched HTML files.

    Returns:
        List of dicts with keys: timestamp, date, html.
    """
    cache_dir = Path(cache_dir)
    cache_dir.mkdir(parents=True, exist_ok=True)

    encoded_keyword = keyword.replace(" ", "+")
    search_url = f"google.com/search?q={encoded_keyword}"

    now = datetime.now(timezone.utc)
    from_date = now - timedelta(days=months * 30)
    from_str = from_date.strftime("%Y%m%d")
    to_str = now.strftime("%Y%m%d")

    params = {
        "url": search_url,
        "output": "json",
        "filter": "statuscode:200",
        "limit": max_snapshots,
        "from": from_str,
        "to": to_str,
    }

    # Query CDX API for available snapshots
    try:
        resp = requests.get(CDX_API_URL, params=params, timeout=60, headers=_HEADERS)
        resp.raise_for_status()
        rows = resp.json()
    except (requests.RequestException, ValueError) as exc:
        print(f"  CDX API error for '{keyword}': {exc}")
        return []

    # First row is the header
    if len(rows) <= 1:
        return []

    data_rows = rows[1:]
    safe_kw = _safe_keyword(keyword)
    results = []

    for row in data_rows:
        timestamp = row[0]
        original_url = row[1]

        # Parse date from timestamp (YYYYMMDDHHmmss)
        try:
            dt = datetime.strptime(timestamp[:8], "%Y%m%d")
            date_str = dt.strftime("%Y-%m-%d")
        except ValueError:
            continue

        # Check cache first
        cache_file = cache_dir / f"{timestamp}-{safe_kw}.html"
        if cache_file.exists():
            html = cache_file.read_text(encoding="utf-8", errors="replace")
            results.append({
                "timestamp": timestamp,
                "date": date_str,
                "html": html,
            })
            continue

        # Fetch from Wayback Machine
        wayback_url = f"{WAYBACK_URL}/{timestamp}/{original_url}"
        try:
            page_resp = requests.get(wayback_url, timeout=60, headers=_HEADERS)
            page_resp.raise_for_status()
            html = page_resp.text
        except requests.RequestException as exc:
            print(f"  Failed to fetch snapshot {timestamp}: {exc}")
            continue

        # Save to cache
        try:
            cache_file.write_text(html, encoding="utf-8")
        except OSError as exc:
            print(f"  Warning: could not write cache file: {exc}")

        results.append({
            "timestamp": timestamp,
            "date": date_str,
            "html": html,
        })

        # Rate limiting
        if delay > 0:
            time.sleep(delay)

    return results
