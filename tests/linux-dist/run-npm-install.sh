#!/usr/bin/env bash
# Install the packed npm package the way a user does, then drive what it
# installed.
#
# Usage: run-npm-install.sh <archives-dir>
#
# The directory holds the dry-run CLI archive for this architecture
# (agent-desktop-v*-<target>.tar.gz). A PATH-first curl double serves it and a
# regenerated checksums.txt, so the run proves the postinstall downloaded and
# verified rather than finding a binary that was already there.
# AGENT_DESKTOP_BINARY_PATH is deliberately never set: it makes zero downloads.
set -euo pipefail

ARCHIVES=${1:?usage: run-npm-install.sh <archives-dir>}
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
SCRIPT_DIR="$ROOT/tests/linux-dist"

case "$(uname -m)" in
  x86_64)
    TARGET=x86_64-unknown-linux-gnu
    ARCH=x86_64
    ;;
  aarch64|arm64)
    TARGET=aarch64-unknown-linux-gnu
    ARCH=aarch64
    ;;
  *)
    echo "run-npm-install: unsupported architecture $(uname -m)" >&2
    exit 2
    ;;
esac

command -v node >/dev/null 2>&1 || { echo "run-npm-install: node is required" >&2; exit 2; }
command -v npm >/dev/null 2>&1 || { echo "run-npm-install: npm is required" >&2; exit 2; }
command -v python3 >/dev/null 2>&1 || { echo "run-npm-install: python3 is required" >&2; exit 2; }

VERSION=$(node -p "require('$ROOT/npm/package.json').version")

matches=("$ARCHIVES"/agent-desktop-v*-"$TARGET".tar.gz)
if [ "${#matches[@]}" -ne 1 ] || [ ! -f "${matches[0]}" ]; then
  echo "run-npm-install: expected one CLI archive for $TARGET in $ARCHIVES" >&2
  exit 2
fi
ARCHIVE=${matches[0]}

WORK=$(mktemp -d "${AGENT_DESKTOP_PRIVATE_SESSION:-${TMPDIR:-/tmp}}/ad-npm.XXXXXX")
export AGENT_DESKTOP_HOME="$WORK/state"
export npm_config_cache="$WORK/npm-cache"
export npm_config_update_notifier=false
PREFIX="$WORK/prefix"
SERVE="$WORK/serve"
DOUBLE="$WORK/double-bin"
LOG="$WORK/curl.log"
mkdir -m 700 "$AGENT_DESKTOP_HOME"
mkdir -p "$PREFIX" "$SERVE" "$DOUBLE"

cleanup() {
  rm -rf -- "$WORK"
}
trap cleanup EXIT

SERVED="agent-desktop-v$VERSION-$TARGET.tar.gz"
cp "$ARCHIVE" "$SERVE/$SERVED"
(cd "$SERVE" && sha256sum "$SERVED" > checksums.txt)
ln -s "$SCRIPT_DIR/curl-double.sh" "$DOUBLE/curl"
chmod +x "$SCRIPT_DIR/curl-double.sh"

echo "run-npm-install: packing $VERSION"
TGZ=$(cd "$ROOT/npm" && npm pack --pack-destination "$WORK" --silent)
TGZ="$WORK/$TGZ"
[ -f "$TGZ" ] || { echo "run-npm-install: npm pack produced no tarball" >&2; exit 1; }

install_package() {
  PATH="$DOUBLE:$PATH" \
    AD_CURL_DOUBLE_DIR="$SERVE" \
    AD_CURL_DOUBLE_LOG="$LOG" \
    npm install -g "$TGZ" --prefix "$PREFIX" --no-audit --no-fund --loglevel=error
}

echo "run-npm-install: first install"
: > "$LOG"
install_package
requests=$(wc -l < "$LOG" | tr -d ' ')
if [ "$requests" -ne 2 ]; then
  echo "run-npm-install: FAIL code=DOWNLOAD_COUNT requests=$requests expected=2" >&2
  exit 1
fi
grep -q "agent-desktop-v$VERSION-$TARGET.tar.gz$" "$LOG" || {
  echo "run-npm-install: FAIL code=ARCHIVE_NOT_REQUESTED" >&2
  exit 1
}
grep -q "/checksums.txt$" "$LOG" || {
  echo "run-npm-install: FAIL code=CHECKSUMS_NOT_REQUESTED" >&2
  exit 1
}

echo "run-npm-install: second install reuses the recorded digests"
: > "$LOG"
PATH="$DOUBLE:$PATH" \
  AD_CURL_DOUBLE_DIR="$SERVE" \
  AD_CURL_DOUBLE_LOG="$LOG" \
  node "$PREFIX/lib/node_modules/deskref/scripts/postinstall.js"
requests=$(wc -l < "$LOG" | tr -d ' ')
if [ "$requests" -ne 0 ]; then
  echo "run-npm-install: FAIL code=DIGEST_REUSE requests=$requests expected=0" >&2
  exit 1
fi

check_version() {
  local source=$1 text=$2
  case "$text" in
    "deskref "[0-9]*.[0-9]*.[0-9]*) ;;
    *) echo "run-npm-install: FAIL code=VERSION source=$source printed '$text'" >&2; exit 1 ;;
  esac
}

BIN="$PREFIX/bin/agent-desktop"
INSTALLED_BIN="$PREFIX/lib/node_modules/deskref/bin"
case "$ARCH" in
  x86_64) NATIVE="$INSTALLED_BIN/agent-desktop-linux-x64" ;;
  aarch64) NATIVE="$INSTALLED_BIN/agent-desktop-linux-arm64" ;;
esac
[ -x "$BIN" ] || { echo "run-npm-install: FAIL code=SYMLINK_MISSING $BIN" >&2; exit 1; }
[ "$INSTALLED_BIN/agent-desktop" -ef "$NATIVE" ] || { echo "run-npm-install: FAIL code=ENTRY_NOT_NATIVE $INSTALLED_BIN/agent-desktop" >&2; exit 1; }

version_text=$("$BIN" --version)
check_version symlink "$version_text"
[ -x "$PREFIX/bin/deskref" ] || { echo "run-npm-install: FAIL code=SYMLINK_MISSING $PREFIX/bin/deskref" >&2; exit 1; }
version_text=$("$PREFIX/bin/deskref" --version)
check_version deskref "$version_text"
version_text=$("$NATIVE" --version)
check_version native "$version_text"
echo "run-npm-install: symlink, deskref and native entry run the installed $ARCH binary"

mkdir "$WORK/nopath"
python3 "$ROOT/tests/ffi-python/linux_helper.py" "$INSTALLED_BIN/agent-desktop" "$WORK/nopath"

echo "run-npm-install: all legs passed"
