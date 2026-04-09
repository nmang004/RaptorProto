#!/bin/sh
# Raptor SEO toolkit installer
# Usage: curl -fsSL https://codeberg.org/ZenithDevHQ/Raptor/raw/branch/main/install.sh | sh

set -e

REPO="ZenithDevHQ/Raptor"
RELEASE_URL="https://codeberg.org/${REPO}/releases"
VERSION="0.1.0"

# Detect OS
case "$(uname -s)" in
    Linux*)  OS="linux" ;;
    Darwin*) OS="macos" ;;
    MINGW*|MSYS*|CYGWIN*) OS="windows" ;;
    *)
        echo "Error: Unsupported operating system: $(uname -s)"
        echo "Install manually: cargo install raptor-cli"
        exit 1
        ;;
esac

# Detect architecture
case "$(uname -m)" in
    x86_64|amd64)  ARCH="x86_64" ;;
    aarch64|arm64)  ARCH="aarch64" ;;
    *)
        echo "Error: Unsupported architecture: $(uname -m)"
        echo "Install manually: cargo install raptor-cli"
        exit 1
        ;;
esac

# Build download URL
if [ "$OS" = "windows" ]; then
    FILENAME="raptor-${VERSION}-${OS}-${ARCH}.exe"
else
    FILENAME="raptor-${VERSION}-${OS}-${ARCH}"
fi
URL="${RELEASE_URL}/download/v${VERSION}/${FILENAME}"

# Determine install directory
if [ "$OS" = "windows" ]; then
    INSTALL_DIR="${LOCALAPPDATA:-$HOME/AppData/Local}/raptor/bin"
else
    INSTALL_DIR="${HOME}/.local/bin"
fi

echo "Raptor installer"
echo ""
echo "  Platform:  ${OS}-${ARCH}"
echo "  Version:   ${VERSION}"
echo "  Install:   ${INSTALL_DIR}/raptor"
echo ""

# Create install directory
mkdir -p "$INSTALL_DIR"

# Download
echo "Downloading..."
if command -v curl > /dev/null 2>&1; then
    curl -fSL "$URL" -o "${INSTALL_DIR}/raptor"
elif command -v wget > /dev/null 2>&1; then
    wget -q "$URL" -O "${INSTALL_DIR}/raptor"
else
    echo "Error: curl or wget is required"
    exit 1
fi

# Make executable
chmod +x "${INSTALL_DIR}/raptor"

echo ""
echo "Installed raptor to ${INSTALL_DIR}/raptor"
echo ""

# Check PATH
case ":${PATH}:" in
    *":${INSTALL_DIR}:"*)
        echo "Run 'raptor' to get started."
        echo "Run 'raptor setup' to install Python analysis tools."
        ;;
    *)
        echo "Add to your PATH:"
        echo ""
        echo "  export PATH=\"${INSTALL_DIR}:\$PATH\""
        echo ""
        echo "Then run 'raptor setup' to install Python analysis tools."
        ;;
esac
