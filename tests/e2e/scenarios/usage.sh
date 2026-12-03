#!/usr/bin/env bash
# fixture: none
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

step ok
usage_file="$step_out"
check "usage byte-for-byte" cmp "$repo/src/cli/usage.txt" "$usage_file"
usage_bytes() { local bytes; bytes="$(wc -c < "$1")" && [ "$bytes" -le 1500 ]; }
check "usage at most 1500 bytes" usage_bytes "$usage_file"
step ok help more
expect_line "$step_out" '^--pointer +Let this command move the real pointer'
step ok --version
expect_line "$step_out" '^deskref [0-9]+\.[0-9]+\.[0-9]+([+-][^ ]+)?$'
step usage not-a-deskref-verb
expect_line "$step_out" '^error usage: '
