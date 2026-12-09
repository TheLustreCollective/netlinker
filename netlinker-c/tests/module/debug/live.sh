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
tests=0

# shellcheck source=netlinker-c/tests/module/debug/lib.sh
. "$here/lib.sh"

trap 'dmesg > "$log"' EXIT

echo "kernel $(uname -r), $(nproc) cpus, $(free -m | awk '/^Mem:/ { print $2 }') MiB"
debugfs
phase "module build" make -C "$tree" M="$module" modules
phase "kmemleak clear" forget_leaks
mark "$marker"
phase insmod insmod "$module/tally.ko"
phase "live tests" env INSTA_WORKSPACE_ROOT="$workspace" CI=true cargo-nextest nextest run \
	--archive-file "$archive" \
	--workspace-remap "$workspace" \
	--extract-to "$(mktemp -d -p "$module")" \
	--run-ignored only \
	--no-fail-fast || tests=$?
phase rmmod rmmod tally
phase "kmemleak scan" report_leaks
phase "log check" "$here/../check-log.sh" "$marker"

exit "$tests"
