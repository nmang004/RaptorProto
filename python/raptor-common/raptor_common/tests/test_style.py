"""Tests for raptor_common.style.RaptorConsole."""

from __future__ import annotations

import io

from raptor_common.style import RaptorConsole


def _make_console(**kwargs) -> tuple[RaptorConsole, io.StringIO]:
    """Create a RaptorConsole that writes to a StringIO buffer."""
    buf = io.StringIO()
    rc = RaptorConsole(file=buf, force_terminal=True, **kwargs)
    return rc, buf


# ---- 1. header basics ------------------------------------------------


def test_header_contains_raptor_version() -> None:
    rc, buf = _make_console()
    rc.header("crawl", "https://example.com", "depth 3")
    text = buf.getvalue()
    assert "Raptor" in text
    assert "crawl" in text
    assert "https://example.com" in text


def test_header_contains_detail() -> None:
    rc, buf = _make_console()
    rc.header("crawl", "https://example.com", "depth 3")
    text = buf.getvalue()
    assert "depth 3" in text


# ---- 2. success / error / output / next_steps -----------------------


def test_success_message() -> None:
    rc, buf = _make_console()
    rc.success("All pages crawled")
    text = buf.getvalue()
    assert "All pages crawled" in text


def test_output_paths() -> None:
    rc, buf = _make_console()
    rc.output({"JSON": "/tmp/out.json", "HTML": "/tmp/out.html"})
    text = buf.getvalue()
    assert "JSON" in text
    assert "/tmp/out.json" in text
    assert "HTML" in text
    assert "/tmp/out.html" in text


def test_next_steps() -> None:
    rc, buf = _make_console()
    rc.next_steps(["raptor report out.json", "raptor link out.json"])
    text = buf.getvalue()
    assert "Next" in text
    assert "raptor report out.json" in text
    assert "raptor link out.json" in text


def test_error_message() -> None:
    rc, buf = _make_console()
    rc.error("Connection failed", hint="Check your network")
    text = buf.getvalue()
    assert "Connection failed" in text
    assert "Check your network" in text


# ---- 3. quiet mode ---------------------------------------------------


def test_quiet_mode_suppresses_header() -> None:
    rc, buf = _make_console(quiet=True)
    rc.header("crawl", "https://example.com", "depth 3")
    assert buf.getvalue() == ""


def test_quiet_mode_allows_output_paths() -> None:
    rc, buf = _make_console(quiet=True)
    rc.output({"JSON": "/tmp/out.json"})
    text = buf.getvalue()
    assert "/tmp/out.json" in text


def test_quiet_mode_allows_errors() -> None:
    rc, buf = _make_console(quiet=True)
    rc.error("Something broke")
    text = buf.getvalue()
    assert "Something broke" in text
