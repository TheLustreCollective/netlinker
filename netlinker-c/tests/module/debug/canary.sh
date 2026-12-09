#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail

if [ "$#" -ne 3 ]; then
	echo "usage: $0 <kernel tree> <work directory> <log file>" >&2
	exit 2
fi

tree=$1
work=$2/canary
log=$3
here=$(cd "$(dirname "$0")" && pwd)
failed=0

# Lockdep turns itself off after its own first report and after a KASAN or
# slab report, so it comes first and KASAN comes last.
faults=(lockdep leak sleep kasan)

declare -A fires=(
	[leak]='unreferenced object'
	[kasan]='KASAN'
	[sleep]='sleeping function called'
	[lockdep]='possible circular locking'
)

declare -A states=(
	[leak]=no_leaks
	[kasan]=taint_unchanged
	[sleep]=taint_unchanged
	[lockdep]=lock_checker_on
)

# shellcheck source=netlinker-c/tests/module/debug/lib.sh
. "$here/lib.sh"
# shellcheck source=netlinker-c/tests/module/debug/state.sh
. "$here/state.sh"

trap 'dmesg > "$log"' EXIT

# shellcheck disable=SC2329
fire() {
	local before
	local marker
	local found

	before=$(taint)
	forget_leaks
	"${states[$1]}" "$before" || return

	marker="netlinker canary $1 $(date +%s%N)"
	mark "$marker"
	insmod "$work/canary.ko" fault="$1" || return
	rmmod canary || return

	if "${states[$1]}" "$before"; then
		echo "the $1 checker left no state: ${states[$1]} passed"

		return 1
	fi

	if found=$("$here/../check-log.sh" "$marker" 2>&1); then
		echo "the $1 checker did not fire: the log check passed"

		return 1
	fi

	if ! printf '%s\n' "$found" | grep -E -- "${fires[$1]}"; then
		echo "the log check failed after the $1 fault, but with no line of '${fires[$1]}':"
		printf '%s\n' "$found"

		return 1
	fi
}

debugfs
mkdir -p "$work"
cp "$here"/canary/* "$work"
phase "canary build" make -C "$tree" M="$work" modules

for fault in "${faults[@]}"; do
	phase "$fault fires" fire "$fault" || failed=1
done

exit "$failed"
