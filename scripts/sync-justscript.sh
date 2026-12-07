#!/bin/sh
# Copies justScript's compiler (arcc-core) and runtime (arc-vm) into
# system/libs, from a checkout of github.com/justapps-it/justScript:
#
#     scripts/sync-justscript.sh ../justScript
#
# Only the sources that build without Rust's standard library come over:
# the egui window (gui/), the launcher of the desktop stubs and the stub
# itself stay behind. The Cargo.toml files here are justOS's own (no
# dependencies, no default features); UPSTREAM records the commit.
set -eu

src=${1:?usage: $0 <justScript checkout>}
here=$(cd "$(dirname "$0")/.." && pwd)
libs=$here/system/libs

[ -f "$src/crates/arcc-core/src/lib.rs" ] && [ -f "$src/crates/arc-vm/src/lib.rs" ] || {
    echo "$src: not a justScript checkout" >&2
    exit 1
}

copy() { # <crate> [excluded paths…]
    crate=$1
    shift
    rm -rf "$libs/$crate/src"
    mkdir -p "$libs/$crate/src"
    (cd "$src/crates/$crate/src" && find . -type f -name '*.rs') | while read -r f; do
        for x in "$@"; do
            case $f in ./$x | ./$x/*) continue 2 ;; esac
        done
        mkdir -p "$libs/$crate/src/$(dirname "$f")"
        cp "$src/crates/$crate/src/$f" "$libs/$crate/src/$f"
    done
}

copy arcc-core
copy arc-vm gui launcher.rs bin

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$src/Cargo.toml" | head -1)
for crate in arcc-core arc-vm; do
    sed -i "s/^version = \".*\"/version = \"$version\"/" "$libs/$crate/Cargo.toml"
done
commit=$(git -C "$src" rev-parse HEAD 2>/dev/null || echo unknown)
printf 'github.com/justapps-it/justScript %s (%s)\n' "$commit" "$version" >"$libs/arc-vm/UPSTREAM"
cp "$libs/arc-vm/UPSTREAM" "$libs/arcc-core/UPSTREAM"
echo "justScript $version ($commit) -> system/libs/arcc-core, system/libs/arc-vm"
