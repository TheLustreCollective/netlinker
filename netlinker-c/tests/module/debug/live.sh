#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail

if [ "$#" -ne 5 ]; then
	echo "usage: $0 <kernel tree> <module directory> <nextest archive> <workspace> <log file>" >&2
	exit 2
fi

tree=$1
module=$2
archive=$3
workspace=$4
log=$5
here=$(cd "$(dirname "$0")" && pwd)
marker="netlinker module test $(date +%s%N)"
status=0

# shellcheck source=netlinker-c/tests/module/debug/lib.sh
. "$here/lib.sh"
# shellcheck source=netlinker-c/tests/module/debug/state.sh
. "$here/state.sh"

trap 'dmesg > "$log"' EXIT

echo "kernel $(uname -r), $(nproc) cpus, $(free -m | awk '/^Mem:/ { print $2 }') MiB"
debugfs
phase "module build" make -C "$tree" M="$module" modules
phase "kmemleak clear" forget_leaks
taint=$(taint)
warnings=$(warnings)
echo "taint $taint, warnings $warnings"
mark "$marker"
phase insmod insmod "$module/tally.ko"
cargo-nextest nextest list \
	--archive-file "$archive" \
	--workspace-remap "$workspace" \
	--extract-to "$(mktemp -d -p "$module")" \
	--run-ignored all \
	--message-format json > "$module/live-list.json"
phase "live tests" env INSTA_WORKSPACE_ROOT="$workspace" CI=true cargo-nextest nextest run \
	--archive-file "$archive" \
	--workspace-remap "$workspace" \
	--extract-to "$(mktemp -d -p "$module")" \
	--run-ignored only \
	--no-fail-fast \
	--color never 2>&1 | tee "$module/live-run.txt" || status=1
phase rmmod rmmod tally
phase taint taint_unchanged "$taint" || status=1
phase warnings warnings_unchanged "$warnings" || status=1
phase kmemleak no_leaks || status=1
phase lockdep lock_checker_on || status=1
phase "log check" "$here/../check-log.sh" "$marker" || status=1
phase "test count" "$here/../check-count.sh" "$module/live-list.json" "$module/live-run.txt" || status=1

exit "$status"
