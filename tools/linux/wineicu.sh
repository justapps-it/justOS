#!/bin/sh
# ICU, the Unicode library Windows 10 and later have in system32 (icuuc.dll,
# icuin.dll, icu.dll), for Wine, which has none: programs built on Qt 6
# (KeePassXC, Audacity 4, ...) import it and stopped before their first
# window. ICU's own build for 64-bit Windows (icu4c 77.1, Unicode licence,
# which allows redistribution: LICENSE goes with it) is put among Wine's
# DLLs with Windows's names forwarded to its versioned ones
# (tools/linux/icufwd.py); Wine copies them into each C: drive.
#
# The archive comes from ICU's releases on GitHub, is kept in the cache
# folder and checked against its SHA-256 (taken when it was added).
#
# Usage: tools/linux/wineicu.sh <tree> [cache]   (default build/wineicu)
set -eu
OUT=${1:?usage: wineicu.sh <tree> [cache]}
CACHE=${2:-build/wineicu}
HERE=$(cd "$(dirname "$0")" && pwd)
V=77
ZIP=icu4c-${V}_1-Win64-MSVC2022.zip
SUM=6b62471ed2895959d6a85c64c58572ac677734547fe8383e6e3fd706a06dc3fa
WIN=$OUT/usr/lib/x86_64-linux-gnu/wine/x86_64-windows
[ -d "$WIN" ] || exit 0
mkdir -p "$CACHE"
if [ ! -f "$CACHE/$ZIP" ] || ! echo "$SUM  $CACHE/$ZIP" | sha256sum -c --status; then
    echo "wineicu: downloading $ZIP"
    curl -sSfL -o "$CACHE/$ZIP.part" "https://github.com/unicode-org/icu/releases/download/release-$V-1/$ZIP"
    echo "$SUM  $CACHE/$ZIP.part" | sha256sum -c --status || { echo "wineicu: $ZIP: wrong SHA-256" >&2; rm -f "$CACHE/$ZIP.part"; exit 1; }
    mv "$CACHE/$ZIP.part" "$CACHE/$ZIP"
fi
rm -rf "$CACHE/x"
mkdir -p "$CACHE/x"
unzip -q -o "$CACHE/$ZIP" "bin64/icuuc$V.dll" "bin64/icuin$V.dll" "bin64/icudt$V.dll" LICENSE -d "$CACHE/x"
for d in uc in dt; do cp "$CACHE/x/bin64/icu$d$V.dll" "$WIN/"; done
"$HERE/icufwd.py" mark "$WIN/icuuc$V.dll" "$WIN/icuin$V.dll" "$WIN/icudt$V.dll"
# Windows's icuuc.dll and icuin.dll forward to icu.dll; each here has all
# of ICU's C functions, as programs may take one from either.
for d in icuuc icuin icu; do
    "$HERE/icufwd.py" forward "$WIN/$d.dll" "$WIN/icuuc$V.dll" $V "$WIN/icuin$V.dll" $V
done
mkdir -p "$OUT/usr/share/doc/icu"
cp "$CACHE/x/LICENSE" "$OUT/usr/share/doc/icu/LICENSE"
echo "wineicu: ICU $V.1 in $WIN"
