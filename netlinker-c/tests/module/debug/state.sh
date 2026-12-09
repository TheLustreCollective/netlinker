# SPDX-License-Identifier: MIT
# shellcheck shell=bash

kmemleak=/sys/kernel/debug/kmemleak

taint_names=(
	PROPRIETARY_MODULE FORCED_MODULE CPU_OUT_OF_SPEC FORCED_RMMOD
	MACHINE_CHECK BAD_PAGE USER DIE OVERRIDDEN_ACPI_TABLE WARN CRAP
	FIRMWARE_WORKAROUND OOT_MODULE UNSIGNED_MODULE SOFTLOCKUP LIVEPATCH AUX
	RANDSTRUCT TEST FWCTL
)

allowed_taint=$((1 << 12 | 1 << 13))

mark() {
	echo "$1" > /dev/kmsg
}

debugfs() {
	mountpoint -q /sys/kernel/debug || mount -t debugfs debugfs /sys/kernel/debug
}

taint() {
	cat /proc/sys/kernel/tainted
}

warnings() {
	cat /sys/kernel/warn_count
}

forget_leaks() {
	echo scan > "$kmemleak"
	echo clear > "$kmemleak"
}

taint_unchanged() {
	local new
	local bit

	new=$(($(taint) & ~$1 & ~allowed_taint))

	for ((bit = 0; bit < 64; bit++)); do
		if (((new >> bit) & 1)); then
			echo "new taint: ${taint_names[bit]:-bit $bit}"
		fi
	done

	((new == 0))
}

warnings_unchanged() {
	local now

	now=$(warnings)
	((now == $1)) && return

	echo "warnings: $1 before, $now now"

	return 1
}

# kmemleak reports an object only when it is older than five seconds.
no_leaks() {
	local report
	local line

	sleep 6
	echo scan > "$kmemleak"
	echo scan > "$kmemleak"
	report=$(cat "$kmemleak")

	[ -z "$report" ] && return

	while IFS= read -r line; do
		printf 'kmemleak: %s\n' "$line" > /dev/kmsg
	done <<< "$report"

	echo "kmemleak reports $(grep -c '^unreferenced object' <<< "$report") objects"

	return 1
}

lock_checker_on() {
	grep -Eq '^ *debug_locks: +1$' /proc/lockdep_stats && return

	echo "lockdep is off: $(grep debug_locks /proc/lockdep_stats)"

	return 1
}
