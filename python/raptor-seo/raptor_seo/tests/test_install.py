"""Tests for binary download logic."""

from unittest.mock import patch

from raptor_seo.install import get_platform_tag, get_download_url, RELEASE_BASE_URL


def test_get_platform_tag_linux_x86():
    with patch("platform.system", return_value="Linux"), \
         patch("platform.machine", return_value="x86_64"):
        tag = get_platform_tag()
        assert tag == "linux-x86_64"


def test_get_platform_tag_macos_arm():
    with patch("platform.system", return_value="Darwin"), \
         patch("platform.machine", return_value="arm64"):
        tag = get_platform_tag()
        assert tag == "macos-aarch64"


def test_get_platform_tag_windows():
    with patch("platform.system", return_value="Windows"), \
         patch("platform.machine", return_value="AMD64"):
        tag = get_platform_tag()
        assert tag == "windows-x86_64"


def test_get_platform_tag_unsupported():
    with patch("platform.system", return_value="FreeBSD"), \
         patch("platform.machine", return_value="x86_64"):
        tag = get_platform_tag()
        assert tag is None


def test_get_download_url():
    url = get_download_url("0.1.0", "linux-x86_64")
    assert "raptor-0.1.0-linux-x86_64" in url
    assert url.startswith(RELEASE_BASE_URL)


def test_get_download_url_windows_has_exe():
    url = get_download_url("0.1.0", "windows-x86_64")
    assert url.endswith(".exe")
