"""Tests for raptor-entity CLI output formatting."""

import subprocess
import sys


def test_help_output():
    result = subprocess.run(
        [sys.executable, "-m", "raptor_entity", "--help"],
        capture_output=True, text=True,
    )
    assert result.returncode == 0
    assert "raptor-entity" in result.stdout


def test_version_output():
    result = subprocess.run(
        [sys.executable, "-m", "raptor_entity", "--version"],
        capture_output=True, text=True,
    )
    assert result.returncode == 0
    assert "0.1.0" in result.stdout


def test_missing_file_error():
    result = subprocess.run(
        [sys.executable, "-m", "raptor_entity", "nonexistent.json"],
        capture_output=True, text=True,
    )
    assert result.returncode == 1
    assert "not found" in (result.stderr + result.stdout).lower()


def test_quiet_flag_exists():
    result = subprocess.run(
        [sys.executable, "-m", "raptor_entity", "--help"],
        capture_output=True, text=True,
    )
    assert "--quiet" in result.stdout or "-q" in result.stdout
