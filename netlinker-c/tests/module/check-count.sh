#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail

if [ "$#" -ne 2 ]; then
	echo "usage: $0 <nextest list JSON> <nextest run output>" >&2
	exit 2
fi

held=$(jq '[.["rust-suites"][].testcases | length] | add // 0' "$1")
summary=$(grep -oE '[0-9]+ tests? run: [0-9]+ passed' "$2" | tail -n 1 || true)
passed=${summary##*: }
passed=${passed%% *}

if ! [[ $held =~ ^[0-9]+$ ]]; then
	echo "$1 is not a test list of nextest" >&2
	exit 1
fi

echo "the test binary holds $held tests; ${passed:-0} ran and passed"

if [ "$held" -eq 0 ] || [ "${passed:-0}" -ne "$held" ]; then
	echo "each test of the binary must run and pass" >&2
	exit 1
fi
