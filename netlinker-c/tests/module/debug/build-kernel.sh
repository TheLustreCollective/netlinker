#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail

if [ "$#" -ne 3 ]; then
	echo "usage: $0 <version> <sha256 of linux-<version>.tar.xz> <directory>" >&2
	exit 2
fi

version=$1
sha256=$2
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$3"
dir=$(cd "$3" && pwd)
tarball=$dir/linux-$version.tar.xz
tree=$dir/linux-$version

# shellcheck source=netlinker-c/tests/module/debug/lib.sh
. "$here/lib.sh"

fetch() {
	curl -fsSL --retry 3 -o "$tarball" "https://cdn.kernel.org/pub/linux/kernel/v${version%%.*}.x/linux-$version.tar.xz"
	echo "$sha256  $tarball" | sha256sum --check --strict
	tar -xJf "$tarball" -C "$dir"
	rm "$tarball"
}

configure() (
	cd "$tree"
	vng --kconfig
	scripts/kconfig/merge_config.sh -m .config "$here/kernel.config"
	make olddefconfig
)

build() {
	make -C "$tree" -j "$(nproc)"
}

prune() {
	find "$tree" \( -name '*.o' -o -name '*.a' -o -name '.tmp_vmlinux*' \) -delete
	rm -f "$tree/vmlinux"
	du -sh "$tree"
}

external() {
	local work

	work=$(mktemp -d)
	cp "$here"/canary/* "$work"
	make -C "$tree" M="$work" modules
	rm -r "$work"
}

phase fetch fetch
phase configure configure
phase build build
phase "config check" "$here/check-config.sh" "$tree"
phase prune prune
phase "external module build" external
