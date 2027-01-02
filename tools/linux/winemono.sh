#!/bin/sh
# Wine Mono's runtime (libmono-2.0-x86.dll and -x86_64.dll), built from the
# source of the release wineaddons.sh puts in the image, with justOS's changes
# (tools/linux/winemono/*.patch), in place of the two DLLs of that release.
# The rest of Wine Mono stays as released. Mono is LGPL or MIT X11.
# Added to it: the assemblies of winemono/winrt/, compiled with mcs.
#
# The source archive (293 MiB) comes from dl.winehq.org and is checked against
# its SHA-256. The two DLLs are kept in the cache folder until this script or a
# patch changes.
#
# Usage: tools/linux/winemono.sh <tree> [cache]   (default build/winemono)
#        tools/linux/winemono.sh --packages       the Debian packages needed
set -eu
if [ "${1:-}" = --packages ]; then
    echo gcc-mingw-w64-x86-64 gcc-mingw-w64-i686 g++-mingw-w64-x86-64 g++-mingw-w64-i686 autoconf automake libtool gettext make python3 mono-mcs
    exit 0
fi
OUT=${1:?usage: winemono.sh <tree> [cache], or --packages}
CACHE=${2:-build/winemono}
HERE=$(cd "$(dirname "$0")" && pwd)
VERSION=11.3.0
TAR=wine-mono-$VERSION-src.tar.xz
SUM=9f4f03285fbeed484980efbb1eba1c19069244aea401d2ff1585e3990782edf7
DEST=$OUT/usr/share/wine/mono/wine-mono-$VERSION/bin
[ -d "$DEST" ] || { echo "winemono: no Wine Mono $VERSION in $OUT (wineaddons.sh first)" >&2; exit 1; }
mkdir -p "$CACHE"
CACHE=$(cd "$CACHE" && pwd)
STAMP=$(cat "$0" "$HERE"/winemono/*.patch | sha256sum | cut -c1-16)
if [ ! -f "$CACHE/out/$STAMP" ]; then
    if [ ! -f "$CACHE/$TAR" ] || ! echo "$SUM  $CACHE/$TAR" | sha256sum -c --status; then
        echo "winemono: downloading $TAR"
        curl -sSfL -o "$CACHE/$TAR.part" "https://dl.winehq.org/wine/wine-mono/$VERSION/$TAR"
        echo "$SUM  $CACHE/$TAR.part" | sha256sum -c --status || { echo "winemono: $TAR: wrong SHA-256" >&2; rm -f "$CACHE/$TAR.part"; exit 1; }
        mv "$CACHE/$TAR.part" "$CACHE/$TAR"
    fi
    rm -rf "$CACHE/build" "$CACHE/out"
    mkdir -p "$CACHE/build" "$CACHE/out"
    SRC=$CACHE/build/wine-mono-$VERSION/mono
    tar -xJf "$CACHE/$TAR" -C "$CACHE/build" --exclude='*/mono/external/boringssl/*' \
        --exclude='*/mono/mcs/class/*' "wine-mono-$VERSION/mono"
    for p in "$HERE"/winemono/*.patch; do patch -s -d "$SRC" -p2 < "$p"; done
    echo "winemono: building (log: $CACHE/build.log)"
    # Not "( ... ) || ...": the shell ignores set -e in there, and a failed
    # build went on to leave empty DLLs in the image.
    set +e
    (
        set -e
        export WINEPREFIX=/dev/null
        cd "$SRC"
        NOCONFIGURE=1 ./autogen.sh
        for arch in x86_64 x86; do
            case $arch in x86_64) host=x86_64-w64-mingw32 ;; x86) host=i686-w64-mingw32 ;; esac
            mkdir -p "$CACHE/build/$arch"
            cd "$CACHE/build/$arch"
            # The options of wine-mono's mono.make.
            CFLAGS="-g0 -O2" CXXFLAGS="-g0 -O2" "$SRC/configure" --build="$("$SRC/config.guess")" \
                --target=$host --host=$host --with-tls=none --disable-mcs-build --enable-win32-dllmain=yes \
                --with-libgc-threads=win32 PKG_CONFIG=false mono_cv_clang=no --disable-boehm \
                mono_feature_disable_cleanup=yes
            sed -i 's/-lgcc_s//g' libtool
            for d in eglib culture zlib utils sgen metadata; do make -j"$(nproc)" -C mono/$d; done
            make -j"$(nproc)" -C mono/mini built_sources
            # gcc's own support code goes inside the DLL: there is no
            # libgcc_s_dw2-1.dll in Windows. (libtool passes a flag on to
            # gcc only with -XCClinker.)
            make -j"$(nproc)" -C mono/mini LDFLAGS="-XCClinker -static-libgcc" libmonosgen-2.0.la
            dll=$CACHE/out/libmono-2.0-$arch.dll
            cp mono/mini/.libs/libmonosgen-2.0.dll "$dll"
            $host-strip "$dll"
            if $host-objdump -p "$dll" | grep -i -E 'DLL Name: lib(gcc|stdc|winpthread)'; then
                echo "winemono: $arch: the DLL needs a library Windows has not" >&2; exit 1
            fi
            # Wine's mark of a DLL of its own (wine-mono's mark-wine-builtin.sh).
            printf 'Wine builtin DLL\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0' | dd of="$dll" bs=1 seek=64 count=32 conv=notrunc status=none
        done
    ) > "$CACHE/build.log" 2>&1
    status=$?
    set -e
    [ $status = 0 ] || { echo "winemono: the build failed; the end of $CACHE/build.log:" >&2; grep -m5 ' error' "$CACHE/build.log" >&2; tail -n 40 "$CACHE/build.log" >&2; exit 1; }
    rm -rf "$CACHE/build" "$CACHE/$TAR"
    touch "$CACHE/out/$STAMP"
fi
# The Windows Runtime contract assemblies, and what awaits their operations.
# Signed with the ECMA public key (token b77a5c561934e089), as Mono's own
# framework assemblies are: System.Runtime.WindowsRuntime is referenced with
# it, and what it references must be signed too. A reference without a key
# takes them all the same.
W=$HERE/winemono/winrt
LIB=$DEST/../lib/mono/4.5
printf '\0\0\0\0\0\0\0\0\4\0\0\0\0\0\0\0' > "$CACHE/ecma.pub"
set --
for NAME in Windows.Foundation.FoundationContract Windows.Foundation.UniversalApiContract System.Runtime.WindowsRuntime; do
    mcs -nologo -target:library -optimize -delaysign -keyfile:"$CACHE/ecma.pub" "$@" -out:"$LIB/$NAME.dll" "$W/$NAME.cs"
    set -- "$@" -r:"$LIB/$NAME.dll"
done
cp "$CACHE"/out/libmono-2.0-x86.dll "$CACHE"/out/libmono-2.0-x86_64.dll "$DEST/"
cat >> "$OUT/usr/share/wine/ADDONS" <<'ADDONS'

justOS builds Wine Mono's libmono-2.0-x86.dll and libmono-2.0-x86_64.dll again
from that source archive, with the changes in justOS's tools/linux/winemono/, and
adds to lib/mono/4.5 the assemblies built from its winrt/ folder.
ADDONS
