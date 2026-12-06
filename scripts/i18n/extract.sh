#!/usr/bin/env bash
# Extracts every string marked for translation into one gettext template,
# the catalogue of the domain "nexus-ui" (nexus_core::i18n::DOMAIN):
#
#   - the window's @tr() strings, from crates/nexus-ui/ui/*.slint, with
#     slint-tr-extractor (each has its component's name as its context);
#   - the strings written in Rust with tr!, trc!, trn! and tr_noop!, from
#     crates/*/src, with xgettext (GNU gettext 0.24 or later reads Rust).
#
# Usage: scripts/i18n/extract.sh [OUT]     (default: target/i18n/nexus-ui.pot)
#
# Needs: xgettext and msgcat (gettext), and slint-tr-extractor, the same
# version as Slint:  cargo install --locked slint-tr-extractor@1.18.1
# (or set SLINT_TR_EXTRACTOR to its path). They are tools run here, not
# linked into the app.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
out="${1:-$repo/target/i18n/nexus-ui.pot}"
extractor="${SLINT_TR_EXTRACTOR:-slint-tr-extractor}"

for tool in xgettext msgcat "$extractor"; do
    if ! command -v "$tool" >/dev/null; then
        echo "extract.sh: $tool not found; see the top of this script" >&2
        exit 1
    fi
done
if ! xgettext --help | grep -q 'Rust'; then
    echo "extract.sh: this xgettext cannot read Rust; it needs GNU gettext 0.24 or later" >&2
    exit 1
fi

version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$repo/Cargo.toml" | head -n 1)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cd "$repo"

# Paths relative to the repository, so the references read the same on
# every machine.
git ls-files 'crates/nexus-ui/ui/*.slint' >"$work/slint-files"
git ls-files 'crates/*/src/*.rs' 'crates/*/src/**/*.rs' >"$work/rust-files"

xargs "$extractor" --package-name "Nexus Open" --package-version "$version" \
    -o "$work/slint.pot" <"$work/slint-files"

# The keywords are the macros in crates/nexus-core/src/i18n.rs. A comment
# that starts "Translators:" goes into the catalogue with its string.
xgettext --language=Rust --from-code=UTF-8 \
    --package-name="Nexus Open" --package-version="$version" \
    --msgid-bugs-address="https://github.com/mantonx/nexus-open/issues" \
    --add-comments=Translators: --sort-by-file --force-po \
    --keyword= --keyword='tr!' --keyword='trc!:1c,2' --keyword='trn!:1,2' \
    --keyword='tr_noop!' \
    --files-from="$work/rust-files" -o "$work/rust.pot"

# The Rust template first: its header is xgettext's, which leaves the
# plural forms for each language to fill in.
mkdir -p "$(dirname "$out")"
msgcat --use-first -o "$out" "$work/rust.pot" "$work/slint.pot"

count() { grep -c '^msgid "' "$1" | awk '{ print $1 - 1 }'; }
echo "extract.sh: $(count "$work/rust.pot") from Rust, $(count "$work/slint.pot") from Slint, $(count "$out") in $out"
