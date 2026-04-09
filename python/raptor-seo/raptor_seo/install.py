"""Download pre-built Raptor binary for the current platform."""

from __future__ import annotations

import os
import platform
import shutil
import stat
import sys
import tempfile
import urllib.request
import urllib.error
from pathlib import Path

RELEASE_BASE_URL = "https://codeberg.org/ZenithDevHQ/Raptor/releases/download"
VERSION = "0.1.0"


def get_platform_tag() -> str | None:
    """Return a platform tag like 'linux-x86_64' or None if unsupported."""
    system = platform.system()
    machine = platform.machine()

    os_map = {
        "Linux": "linux",
        "Darwin": "macos",
        "Windows": "windows",
    }
    arch_map = {
        "x86_64": "x86_64",
        "AMD64": "x86_64",
        "aarch64": "aarch64",
        "arm64": "aarch64",
    }

    os_name = os_map.get(system)
    arch_name = arch_map.get(machine)

    if os_name is None or arch_name is None:
        return None

    return f"{os_name}-{arch_name}"


def get_download_url(version: str, platform_tag: str) -> str:
    """Build the download URL for a given version and platform."""
    ext = ".exe" if platform_tag.startswith("windows") else ""
    filename = f"raptor-{version}-{platform_tag}{ext}"
    return f"{RELEASE_BASE_URL}/v{version}/{filename}"


def find_bin_dir() -> Path:
    """Find the best bin directory to install the binary into."""
    pip_bin = Path(sys.executable).parent
    if platform.system() != "Windows":
        pip_bin = pip_bin.parent / "bin"

    if pip_bin.exists() and os.access(str(pip_bin), os.W_OK):
        return pip_bin

    local_bin = Path.home() / ".local" / "bin"
    local_bin.mkdir(parents=True, exist_ok=True)
    return local_bin


def download_binary() -> bool:
    """Download the Raptor binary for this platform. Returns True on success."""
    if shutil.which("raptor") is not None:
        print("  raptor binary already installed, skipping download.")
        return True

    tag = get_platform_tag()
    if tag is None:
        print(
            f"  Unsupported platform: {platform.system()} {platform.machine()}\n"
            f"  Install the Rust binary manually: cargo install raptor-cli"
        )
        return False

    url = get_download_url(VERSION, tag)
    bin_dir = find_bin_dir()
    ext = ".exe" if tag.startswith("windows") else ""
    dest = bin_dir / f"raptor{ext}"

    print(f"  Downloading raptor binary from {url}...")

    try:
        with tempfile.NamedTemporaryFile(delete=False, suffix=ext) as tmp:
            urllib.request.urlretrieve(url, tmp.name)
            tmp_path = Path(tmp.name)

        if not ext:
            tmp_path.chmod(tmp_path.stat().st_mode | stat.S_IEXEC | stat.S_IXGRP | stat.S_IXOTH)

        shutil.move(str(tmp_path), str(dest))
        print(f"  Installed raptor to {dest}")
        return True

    except (urllib.error.URLError, OSError) as exc:
        print(
            f"  Could not download raptor binary: {exc}\n"
            f"  Install manually: cargo install raptor-cli\n"
            f"  Or download from: https://codeberg.org/ZenithDevHQ/Raptor/releases"
        )
        return False


def main():
    """Entry point for the raptor-install-binary script."""
    success = download_binary()
    sys.exit(0 if success else 1)
