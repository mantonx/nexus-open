#!/usr/bin/env bash
# Builds the Arch package from this checkout, with no root: the source is
# `git archive HEAD` (committed files only) in place of the tag tarball.
#
# Usage: packaging/nexusd/arch/build-local.sh [OUTDIR]   (default target/dist)
# Extra makepkg flags go in MAKEPKG_FLAGS, e.g. MAKEPKG_FLAGS=--nocheck.
# With cargo from rustup's own installer rather than a pacman package,
# makepkg cannot see it: pass MAKEPKG_FLAGS=--nodeps.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
out="$(mkdir -p "${1:-$repo/target/dist}" && cd "${1:-$repo/target/dist}" && pwd)"
ver="$(sed -n 's/^pkgver=//p' "$here/PKGBUILD")"

# Under target/, not /tmp: a release build with makepkg's debug info takes
# several GB, more than a tmpfs /tmp may allow.
# One fixed folder, not a random one: its path is in every compile command
# (makepkg's --remap-path-prefix), so a compiler cache such as sccache only
# hits when it stays the same. One build at a time per checkout.
work="$repo/target/arch-build"
rm -rf "$work"
mkdir -p "$work"
trap 'rm -rf "$work"' EXIT
cp "$here/PKGBUILD" "$here/nexus-open.install" "$work/"
git -C "$repo" archive --format=tar.gz --prefix="nexus-open-$ver/" \
    -o "$work/nexus-open-$ver.tar.gz" HEAD

cd "$work"
# shellcheck disable=SC2086 # MAKEPKG_FLAGS is a list of flags
PKGDEST="$out" SRCDEST="$work" BUILDDIR="$work/build" makepkg -f ${MAKEPKG_FLAGS:-}
