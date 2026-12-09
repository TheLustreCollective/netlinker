#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail

if [ "$#" -ne 1 ]; then
	echo "usage: $0 <kernel tree>" >&2
	exit 2
fi

fragment=$(dirname "$0")/kernel.config
missing=0

while IFS= read -r want; do
	name=$(printf '%s' "$want" | grep -oE 'CONFIG_[A-Z0-9_]+')
	have=$(grep -E "^(# )?${name}[= ]" "$1/.config" || echo "$name is absent")

	if [ "$have" = "$want" ]; then
		echo "ok      $have"
	else
		echo "WRONG   $have (asked: $want)"
		missing=1
	fi
done < <(grep -E '^(CONFIG_|# CONFIG_.* is not set$)' "$fragment")

exit "$missing"
