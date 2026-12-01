#!/usr/bin/env bash
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
: "${DESKREF_E2E_BIN:?DESKREF_E2E_BIN is required}"

export AGENT_DESKTOP_E2E_INHERIT_LEASE=1
exec "${AGENT_DESKTOP_E2E_PYTHON:-python3}" "$here/bounded_process.py" "$DESKREF_E2E_BIN" "$@"
