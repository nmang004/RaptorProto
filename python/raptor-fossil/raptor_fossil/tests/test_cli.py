"""Tests for CLI argument parsing and error handling."""

import subprocess
import sys


def run_cli(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, "-m", "raptor_fossil", *args],
        capture_output=True,
        text=True,
    )


def test_help_flag():
    result = run_cli("--help")
    assert result.returncode == 0
    assert "raptor-fossil" in result.stdout or "keyword" in result.stdout


def test_version_flag():
    result = run_cli("--version")
    assert result.returncode == 0
    assert "0.1.0" in result.stdout


def test_no_args():
    result = run_cli()
    assert result.returncode != 0
    assert "error" in result.stderr.lower() or "keyword" in result.stderr.lower()


def test_missing_keywords_file():
    result = run_cli("-k", "nonexistent.txt")
    assert result.returncode != 0
    assert "not found" in result.stderr.lower()
