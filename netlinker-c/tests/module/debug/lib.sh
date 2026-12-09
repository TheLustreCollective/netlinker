# SPDX-License-Identifier: MIT
# shellcheck shell=bash

phase() {
	local start=$SECONDS
	local status=0

	echo "== $1"
	"${@:2}" || status=$?
	echo "== $1: $((SECONDS - start)) s, exit $status"

	return "$status"
}
