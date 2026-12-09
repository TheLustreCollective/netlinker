# SPDX-License-Identifier: MIT
# shellcheck shell=bash

kmemleak=/sys/kernel/debug/kmemleak

phase() {
	local start=$SECONDS
	local status=0

	echo "== $1"
	"${@:2}" || status=$?
	echo "== $1: $((SECONDS - start)) s, exit $status"

	return "$status"
}

mark() {
	echo "$1" > /dev/kmsg
}

debugfs() {
	mountpoint -q /sys/kernel/debug || mount -t debugfs debugfs /sys/kernel/debug
}

forget_leaks() {
	echo scan > "$kmemleak"
	echo clear > "$kmemleak"
}

# kmemleak reports an object only when it is older than one second.
report_leaks() {
	local line

	sleep 2
	echo scan > "$kmemleak"
	echo scan > "$kmemleak"

	while IFS= read -r line; do
		printf 'kmemleak: %s\n' "$line" > /dev/kmsg
	done < "$kmemleak"
}
