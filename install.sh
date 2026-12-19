#!/bin/sh
set -eu

repo="mati9012/blocky"
base="${BLOCKY_DOWNLOAD:-https://github.com/$repo/releases/latest/download}"
dir="${BLOCKY_INSTALL_DIR:-}"
releases="https://github.com/$repo/releases/latest"

fail() {
    echo "error: $1" >&2
    exit 1
}

case "$(uname -s)" in
    Linux) os=linux ;;
    Darwin) os=macos ;;
    *) fail "this installer supports Linux and macOS; on Windows download blocky-windows-x86_64.exe from $releases" ;;
esac

case "$(uname -m)" in
    x86_64 | amd64) arch=x86_64 ;;
    arm64 | aarch64) arch=aarch64 ;;
    *) fail "there is no Blocky build for $(uname -m); build it from source with cargo" ;;
esac

if [ "$os" = macos ] && [ "$arch" = x86_64 ]; then
    fail "there is no Blocky build for Intel Macs yet; build it from source with cargo"
fi

download() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$1" -o "$2"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$2" "$1"
    else
        fail "install curl or wget first"
    fi
}

asset="blocky-$os-$arch"
temporary=$(mktemp -d)
trap 'rm -rf "$temporary"' EXIT

echo "Downloading $asset"
download "$base/$asset" "$temporary/blocky" || fail "cannot download $base/$asset"
download "$base/SHA256SUMS" "$temporary/SHA256SUMS" || fail "cannot download $base/SHA256SUMS"

expected=$(awk -v name="$asset" '$2 == name { print $1 }' "$temporary/SHA256SUMS")
[ -n "$expected" ] || fail "SHA256SUMS lists no checksum for $asset"
if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$temporary/blocky" | awk '{ print $1 }')
else
    actual=$(shasum -a 256 "$temporary/blocky" | awk '{ print $1 }')
fi
[ "$actual" = "$expected" ] || fail "the download does not match its SHA-256 checksum; nothing was installed"

if [ -z "$dir" ]; then
    if [ -w /usr/local/bin ]; then
        dir=/usr/local/bin
    else
        dir="$HOME/.local/bin"
    fi
fi
mkdir -p "$dir"
chmod 755 "$temporary/blocky"
mv "$temporary/blocky" "$dir/blocky"

echo "Installed Blocky to $dir/blocky"
case ":$PATH:" in
    *":$dir:"*) ;;
    *) echo "Add it to your PATH: export PATH=\"$dir:\$PATH\"" ;;
esac
command -v java >/dev/null 2>&1 || echo "Minecraft needs Java: install Java 21 (for example Temurin) before starting a server"
echo "Start the web panel with: blocky web"
