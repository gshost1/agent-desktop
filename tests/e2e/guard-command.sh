#!/usr/bin/env bash
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
: "${DESKREF_E2E_BIN:?DESKREF_E2E_BIN is required}"

exec "${AGENT_DESKTOP_E2E_PYTHON:-python3}" "$here/bounded_process.py" "$DESKREF_E2E_BIN" "$@"
