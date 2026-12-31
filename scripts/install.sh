#!/bin/sh
# Install codeagentlog from GitHub Releases (macOS arm64, Linux x86_64/arm64).
set -eu

REPO="lakshyaag/codeagentlog"
INSTALL_DIR="${CODEAGENTLOG_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${CODEAGENTLOG_VERSION:-latest}"

os="$(uname -s)"
arch="$(uname -m)"

case "$os:$arch" in
  Darwin:arm64|Darwin:aarch64)
    target="aarch64-apple-darwin"
    ;;
  Linux:x86_64|Linux:amd64)
    target="x86_64-unknown-linux-gnu"
    ;;
  Linux:aarch64|Linux:arm64)
    target="aarch64-unknown-linux-gnu"
    ;;
  *)
    echo "codeagentlog installer: unsupported platform ($os $arch)." >&2
    echo "Build from source instead: https://github.com/$REPO#development" >&2
    exit 1
    ;;
esac

archive="codeagentlog-$target.tar.gz"
if [ "$VERSION" = "latest" ]; then
  base_url="https://github.com/$REPO/releases/latest/download"
else
  base_url="https://github.com/$REPO/releases/download/$VERSION"
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT INT TERM

echo "Downloading $archive ($VERSION)..."
curl -fsSL --retry 3 -o "$tmp/$archive" "$base_url/$archive"
curl -fsSL --retry 3 -o "$tmp/$archive.sha256" "$base_url/$archive.sha256"

(
  cd "$tmp"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum -c "$archive.sha256" >/dev/null
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 -c "$archive.sha256" >/dev/null
  else
    echo "Warning: sha256sum/shasum not found; skipping checksum verification." >&2
  fi
)

tar -xzf "$tmp/$archive" -C "$tmp"
mkdir -p "$INSTALL_DIR"
install -m 755 "$tmp/codeagentlog" "$INSTALL_DIR/codeagentlog"

echo "Installed $("$INSTALL_DIR/codeagentlog" --version) to $INSTALL_DIR/codeagentlog"
case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *) echo "Add $INSTALL_DIR to your PATH to run 'codeagentlog' directly." ;;
esac
