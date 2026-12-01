#!/usr/bin/env bash
# fixture: none
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

resident_start
start_status=$?
if [ "$start_status" -eq 2 ]; then return 0; fi
[ "$start_status" -eq 0 ] || return 1
step ok --stop-resident
oracle_resident_stopped
