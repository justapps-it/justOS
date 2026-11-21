#!/bin/sh
# Wine Mono (.NET programs, mscoree) and Wine Gecko (HTML in programs,
# mshtml) for justOS's Wine, in the shared form Wine looks for first in
# its data folder: /usr/share/wine/mono/wine-mono-<v> and
# /usr/share/wine/gecko/wine-gecko-<v>-<arch>. Wine uses them from there
# without copying them into each C: drive; wineboot only installs Mono's
# small support package.
#
# The versions are the ones Wine 10.0 asks for (appwiz.cpl: Mono 9.4.0,
# Gecko 2.47.4). The archives come from dl.winehq.org, are kept in the
# cache folder, and are checked against the SHA-256 sums below (taken when
# they were added; the .msi packages of the same release match the sums
# built into Wine's appwiz.cpl).
#
# Licences: Wine Mono is LGPL or MIT X11 (Mono), MIT (WinForms, WPF and
# Wine Mono's own code), MS-PL and zlib (FNA and its libraries), GPL with
# the linking exception (SharpZipLib); Wine Gecko is Mozilla's code, MPL
# 2.0. Both allow redistribution; their sources are at the same address
# (wine-mono-9.4.0-src.tar.xz, wine-gecko-2.47.4-src.tar.xz), as the
# ADDONS file put next to them says.
#
# Usage: tools/linux/wineaddons.sh <tree> [cache]   (default build/wineaddons)
set -eu
OUT=${1:?usage: wineaddons.sh <tree> [cache]}
CACHE=${2:-build/wineaddons}
URL=https://dl.winehq.org/wine
mkdir -p "$CACHE"
get() { # <path under $URL> <sha256>
    f=$CACHE/$(basename "$1")
    if [ ! -f "$f" ] || ! echo "$2  $f" | sha256sum -c --status; then
        echo "wineaddons: downloading $1"
        curl -sSfL -o "$f.part" "$URL/$1"
        echo "$2  $f.part" | sha256sum -c --status || { echo "wineaddons: $1: wrong SHA-256" >&2; rm -f "$f.part"; exit 1; }
        mv "$f.part" "$f"
    fi
}
get wine-mono/9.4.0/wine-mono-9.4.0-x86.tar.xz fd772219aacf46b825fa891a647af4a9ddf8439320101c231918b2037bf13858
get wine-gecko/2.47.4/wine-gecko-2.47.4-x86_64.tar.xz fd88fc7e537d058d7a8abf0c1ebc90c574892a466de86706a26d254710a82814
get wine-gecko/2.47.4/wine-gecko-2.47.4-x86.tar.xz 2cfc8d5c948602e21eff8a78613e1826f2d033df9672cace87fed56e8310afb6
D=$OUT/usr/share/wine
rm -rf "$D/mono" "$D/gecko"
mkdir -p "$D/mono" "$D/gecko"
tar -xJf "$CACHE/wine-mono-9.4.0-x86.tar.xz" -C "$D/mono"
tar -xJf "$CACHE/wine-gecko-2.47.4-x86_64.tar.xz" -C "$D/gecko"
tar -xJf "$CACHE/wine-gecko-2.47.4-x86.tar.xz" -C "$D/gecko"
# JustFS keeps names of up to 56 bytes: one of Mono's facades
# (System.Security.Cryptography.Encryption.ECDiffieHellman.dll, for an API
# Mono does not have) is longer, and is left out.
find "$D/mono" "$D/gecko" -depth -regextype posix-extended -regex '.*/[^/]{57,}' -print -exec rm -rf {} + |
    sed 's|^|wineaddons: left out (name longer than 56 bytes) |'
cat > "$D/ADDONS" <<'EOF'
Wine Mono 9.4.0 (mono/) and Wine Gecko 2.47.4 (gecko/), from
https://dl.winehq.org/wine/wine-mono/9.4.0/ and
https://dl.winehq.org/wine/wine-gecko/2.47.4/, unchanged.

Wine Mono: Mono (LGPL or MIT X11), mono-basic (MIT X11, compiler LGPL 2),
WinForms and WPF (MIT), FNA (MS-PL and MIT) with FAudio, MojoShader,
Theorafile and SDL2 (zlib), SharpZipLib (GPL with linking exception),
Wine Mono's own code (MIT, Copyright 2012 Vincent Povirk for CodeWeavers).
Source: https://dl.winehq.org/wine/wine-mono/9.4.0/wine-mono-9.4.0-src.tar.xz
and https://github.com/madewokherd/wine-mono (COPYING lists the licences).

Wine Gecko: Mozilla Gecko, Mozilla Public License 2.0 (some parts LGPL).
Source: https://dl.winehq.org/wine/wine-gecko/2.47.4/wine-gecko-2.47.4-src.tar.xz
EOF
echo "wineaddons: Wine Mono 9.4.0 and Wine Gecko 2.47.4 (x86_64, x86) in $D"
