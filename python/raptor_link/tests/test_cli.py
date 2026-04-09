"""Tests for raptor-link CLI output formatting."""

import subprocess
import sys
from pathlib import Path

FIXTURES = Path(__file__).parent / "fixtures"


def run_cli(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, "-m", "raptor_link", *args],
        capture_output=True,
        text=True,
    )


def test_help_output():
    result = subprocess.run(
        [sys.executable, "-m", "raptor_link", "--help"],
        capture_output=True, text=True,
    )
    assert result.returncode == 0
    assert "raptor-link" in result.stdout


def test_version_output():
    result = subprocess.run(
        [sys.executable, "-m", "raptor_link", "--version"],
        capture_output=True, text=True,
    )
    assert result.returncode == 0
    assert "0.1.0" in result.stdout


def test_missing_file_error():
    result = subprocess.run(
        [sys.executable, "-m", "raptor_link", "nonexistent.json"],
        capture_output=True, text=True,
    )
    assert result.returncode == 1


def test_quiet_flag_exists():
    result = subprocess.run(
        [sys.executable, "-m", "raptor_link", "--help"],
        capture_output=True, text=True,
    )
    assert "--quiet" in result.stdout or "-q" in result.stdout


def test_invalid_json(tmp_path):
    bad_file = tmp_path / "bad.json"
    bad_file.write_text("not json at all")
    result = run_cli(str(bad_file))
    assert result.returncode != 0


def test_empty_pages_json(tmp_path):
    empty = tmp_path / "empty.json"
    empty.write_text('{"pages": []}')
    result = run_cli(str(empty))
    assert result.returncode != 0


def test_successful_run(tmp_path):
    fixture = FIXTURES / "sample_crawl.json"
    output = tmp_path / "test-output.html"
    result = run_cli(str(fixture), "-o", str(output))
    assert result.returncode == 0
    assert output.exists()
    html = output.read_text()
    assert "<!DOCTYPE html>" in html
    assert "example-pest-control" in html
