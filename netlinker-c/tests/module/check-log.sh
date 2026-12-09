#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail

if [ "$#" -ne 1 ]; then
	echo "usage: $0 <marker>" >&2
	exit 2
fi

since=$(dmesg | awk -v marker="$1" 'index($0, marker) { found = 1; lines = ""; next } found { lines = lines $0 "\n" } END { if (!found) exit 1; printf "%s", lines }') || {
	echo "the kernel log has no line with the marker: $1" >&2
	exit 1
}

bad=$(printf '%s' "$since" | grep -E '\b(WARNING|BUG|Oops|KASAN|UBSAN|refcount_t)\b|possible circular locking|suspicious RCU|sleeping function called' || true)

if [ -n "$bad" ]; then
	echo "the kernel log since the marker has these problems:" >&2
	printf '%s\n' "$bad" >&2
	exit 1
fi

echo "the kernel log since the marker has no problems ($(printf '%s' "$since" | grep -c '' || true) lines)"
