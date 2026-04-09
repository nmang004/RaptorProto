"""Parse organic search results from archived Google SERP HTML."""

from __future__ import annotations

import re
from typing import Any
from urllib.parse import urlparse, parse_qs, unquote

from bs4 import BeautifulSoup


def parse_serp_html(html: str) -> list[dict[str, Any]]:
    """Extract organic search results from a Google SERP HTML page.

    Tries multiple parser strategies for different Google layouts:
    1. Modern (2024+): div.g with h3 and /url?q= links
    2. Legacy: div.rc, li.g patterns
    3. Wayback-wrapped: URL rewriting via /web/timestamp/

    Returns list of results with: position, url, title, snippet, displayed_url, domain.
    """
    soup = BeautifulSoup(html, "html.parser")

    results = _parse_modern(soup)
    if results:
        return results

    results = _parse_legacy(soup)
    if results:
        return results

    return _parse_wayback_wrapped(soup)


def _parse_modern(soup: BeautifulSoup) -> list[dict[str, Any]]:
    """Parse modern Google SERP layout (div.g containers)."""
    results = []
    position = 0

    for div in soup.select("div.g"):
        link = div.select_one("a[href]")
        if not link:
            continue

        href = link.get("href", "")
        url = _clean_google_url(href)
        if not url or not url.startswith("http"):
            continue

        parent_classes = " ".join(div.parent.get("class", []) if div.parent else [])
        if "ads" in parent_classes.lower():
            continue

        title_elem = link.select_one("h3")
        title = title_elem.get_text(strip=True) if title_elem else link.get_text(strip=True)

        snippet_elem = div.select_one("div.VwiC3b, span.st, div[data-sncf]")
        snippet = snippet_elem.get_text(strip=True) if snippet_elem else ""

        cite_elem = div.select_one("cite")
        displayed_url = cite_elem.get_text(strip=True) if cite_elem else ""

        position += 1
        results.append({
            "position": position,
            "url": url,
            "title": title,
            "snippet": snippet,
            "displayed_url": displayed_url,
            "domain": urlparse(url).netloc,
        })

    return results


def _parse_legacy(soup: BeautifulSoup) -> list[dict[str, Any]]:
    """Parse older Google SERP layouts."""
    results = []
    position = 0

    for div in soup.select("div.rc, li.g, div.srg div.g"):
        link = div.select_one("a[href]")
        if not link:
            continue

        url = _clean_google_url(link.get("href", ""))
        if not url or not url.startswith("http"):
            continue

        title = link.get_text(strip=True)
        position += 1
        results.append({
            "position": position,
            "url": url,
            "title": title,
            "snippet": "",
            "displayed_url": "",
            "domain": urlparse(url).netloc,
        })

    return results


def _parse_wayback_wrapped(soup: BeautifulSoup) -> list[dict[str, Any]]:
    """Handle Wayback Machine toolbar injection and URL rewriting."""
    results = []
    position = 0

    for link in soup.select("a[href]"):
        href = link.get("href", "")

        wayback_match = re.search(r"/web/\d+/(https?://[^\s\"']+)", href)
        if wayback_match:
            url = wayback_match.group(1)
            if "google.com" in url or "web.archive.org" in url:
                continue

            title = link.get_text(strip=True)
            if title and len(title) > 5:
                position += 1
                results.append({
                    "position": position,
                    "url": url,
                    "title": title,
                    "snippet": "",
                    "displayed_url": "",
                    "domain": urlparse(url).netloc,
                })

    return results


def _clean_google_url(href: str) -> str:
    """Extract actual URL from Google's /url?q= redirect wrapper."""
    if href.startswith("/url?"):
        parsed = parse_qs(urlparse(href).query)
        return unquote(parsed.get("q", [""])[0])

    wayback_match = re.search(r"/web/\d+/(https?://[^\s\"']+)", href)
    if wayback_match:
        return wayback_match.group(1)

    return href


def parse_serp_snapshots(
    snapshots: list[dict[str, Any]],
) -> list[dict[str, Any]]:
    """Parse all snapshots into a timeline of ranking data.

    Returns list of timeline entries with: date, timestamp, results, result_count.
    """
    timeline = []
    for snapshot in snapshots:
        results = parse_serp_html(snapshot["html"])
        timeline.append({
            "date": snapshot["date"],
            "timestamp": snapshot["timestamp"],
            "results": results,
            "result_count": len(results),
        })
    return timeline
