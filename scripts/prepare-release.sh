#!/usr/bin/env bash
set -euo pipefail
bash scripts/check-release-consistency.sh
VERSION=$(node "$(dirname "${BASH_SOURCE[0]}")/release-version.js")
TAG_NAME="v${VERSION}"
NPM_ERR=$(mktemp)
trap 'rm -f "$NPM_ERR"' EXIT
if ! PUBLISHED=$(npm view "deskref@${VERSION}" version 2>"$NPM_ERR"); then
  if ! grep -q E404 "$NPM_ERR"; then
    cat "$NPM_ERR" >&2
    echo "npm lookup of deskref@${VERSION} failed; refusing to guess whether it is published" >&2
    exit 1
  fi
  PUBLISHED=""
fi
if ! LATEST=$(npm view deskref@latest version 2>"$NPM_ERR"); then
  cat "$NPM_ERR" >&2
  echo "npm lookup of deskref@latest failed; refusing to pick a dist-tag" >&2
  exit 1
fi
NPM_TAG=latest
if [ "${LATEST%%.*}" -gt "${VERSION%%.*}" ] 2>/dev/null; then
  NPM_TAG=release-1x
fi
SHOULD_RELEASE=false
NEEDS_GITHUB_RELEASE=false
if [ "$VERSION" != "$PUBLISHED" ]; then
  SHOULD_RELEASE=true
  NEEDS_GITHUB_RELEASE=true
elif ! gh release view "$TAG_NAME" >/dev/null 2>&1; then
  NEEDS_GITHUB_RELEASE=true
fi
SOURCE_SHA=$(git rev-parse HEAD)
if [ "$SHOULD_RELEASE" = true ] || [ "$NEEDS_GITHUB_RELEASE" = true ]; then
  if git rev-parse --verify "refs/tags/${TAG_NAME}" >/dev/null 2>&1; then
    SOURCE_SHA=$(git rev-parse "refs/tags/${TAG_NAME}^{commit}")
    TAG_VERSION=$(git show "${SOURCE_SHA}:Cargo.toml" | node "$(dirname "${BASH_SOURCE[0]}")/release-version.js" -)
    if [ "$TAG_VERSION" != "$VERSION" ]; then
      echo "Existing tag ${TAG_NAME} has inconsistent version metadata" >&2
      exit 1
    fi
  else
    gh api "repos/${GH_REPO}/git/refs" -f "ref=refs/tags/${TAG_NAME}" -f "sha=${SOURCE_SHA}"
  fi
fi
{
  echo "tag_name=${TAG_NAME}"
  echo "version=${VERSION}"
  echo "source_sha=${SOURCE_SHA}"
  echo "should_release=${SHOULD_RELEASE}"
  echo "needs_github_release=${NEEDS_GITHUB_RELEASE}"
  echo "npm_tag=${NPM_TAG}"
} >> "$GITHUB_OUTPUT"
