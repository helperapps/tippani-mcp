#!/bin/sh
# Installs tippani-mcp on macOS or Linux: downloads this computer's build from the latest GitHub release, checks it
# against SHA256SUMS, then runs `tippani-mcp install`.
#   curl -fsSL https://github.com/helperapps/tippani-mcp/releases/latest/download/install.sh | sh
set -eu
BASE="${TIPPANI_MCP_BASE:-https://github.com/helperapps/tippani-mcp/releases/latest/download}"
fail() { echo "tippani-mcp: $*" >&2; exit 1; }
case "$(uname -s)" in Darwin) os=macos ;; Linux) os=linux ;; *) fail "$(uname -s) isn't supported" ;; esac
case "$(uname -m)" in arm64 | aarch64) arch=arm64 ;; x86_64 | amd64) arch=x64 ;; *) fail "$(uname -m) isn't supported" ;; esac
# A shell running under Rosetta says x86_64 on an Apple Silicon Mac: take the native build.
if [ "$os" = macos ] && [ "$arch" = x64 ] && [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || true)" = 1 ]; then arch=arm64; fi
name="tippani-mcp-$os-$arch"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -fsSL "$BASE/$name" -o "$tmp/tippani-mcp" || fail "couldn't download $name"
curl -fsSL "$BASE/SHA256SUMS" -o "$tmp/SHA256SUMS" || fail "couldn't download SHA256SUMS"
want="$(awk -v n="$name" '$2 == n { print $1 }' "$tmp/SHA256SUMS")"
if command -v sha256sum >/dev/null 2>&1; then got="$(sha256sum "$tmp/tippani-mcp" | cut -d' ' -f1)"
else got="$(shasum -a 256 "$tmp/tippani-mcp" | cut -d' ' -f1)"; fi
[ -n "$want" ] && [ "$want" = "$got" ] || fail "the download doesn't match SHA256SUMS"
chmod +x "$tmp/tippani-mcp"
"$tmp/tippani-mcp" install
