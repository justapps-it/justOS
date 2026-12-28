#!/bin/sh
# justOS's Wine: the whole of it built from Wine's own sources with the
# patches in tools/linux/wine (its README.md says what each is for), in
# place of the files of Debian's Wine packages in the tree.
#
# Debian's packages (wine, wine64, libwine: an older Wine) stay in the
# tree's list of packages, for the Linux libraries they bring, which are
# those Wine needs, and because packages opened later may depend on them;
# their files go. fonts-wine stays as it is.
#
# Where things go, as Wine looks for them:
#   /usr/lib/x86_64-linux-gnu/wine/x86_64-unix     Wine's Unix side: its
#                              libraries, and the loader ("wine"), which
#                              looks for them in its own folder;
#   .../wine/x86_64-windows, .../wine/i386-windows
#                              the DLLs and programs for 64-bit and 32-bit
#                              programs: both run on the one 64-bit Unix
#                              side (Wine's "new WoW64" mode);
#   /usr/lib/wine              the server and the commands (winecfg, ...);
#   /usr/share/wine            wine.inf, code pages, typefaces.
# /usr/lib/wine/wine64 and wineserver64, as Debian's are called and the
# system starts them, are links to the loader and to the server.
#
# Without: X11 (justOS has Wayland only), ALSA and OSS (sound goes through
# PulseAudio, which the kernel answers), cameras and scanners by Linux's
# libraries, packet capture, CAPI, OpenCL, smart cards,
# USB devices by libusb: the image has none of those libraries. winscard.dll
# is there all the same (programs that can use a smart card do not start
# without it) and says that no reader is connected. GStreamer and FFmpeg,
# for films and music, are small ones of Wine's own (winemedia.sh).
#
# It needs some packages of Debian or Ubuntu (winebuild.sh --packages
# prints them all) and stops saying which are missing; make WINE=0 builds
# justOS without Wine. With ccache, only what a change touches is compiled
# again.
#
# The source comes from dl.winehq.org, checked against its SHA-256. The
# result is kept in the cache folder for these patches: a second run only
# copies.
#
# Usage: tools/linux/winebuild.sh <tree> [cache]   (default build/winebuild)
#        tools/linux/winebuild.sh --packages
set -eu
OUT=${1:?usage: winebuild.sh <tree> [cache], or --packages}
CACHE=${2:-build/winebuild}
HERE=$(cd "$(dirname "$0")" && pwd)
VERSION=11.23
SUM=b3eeee8837383b3eefb65e5b95851a2568d1dc54702cb100207dd0082b1a227f
LIB=usr/lib/x86_64-linux-gnu/wine
OPTIONS="--enable-win64 --enable-archs=i386,x86_64 --disable-tests
    --prefix=/usr --bindir=/usr/lib/wine --libdir=/usr/lib/x86_64-linux-gnu --datadir=/usr/share
    --with-freetype --with-fontconfig --with-gnutls --with-pulse --with-dbus --with-udev --with-cups --with-krb5
    --with-gssapi --with-wayland --with-vulkan --with-opengl --with-gettext
    --without-x --without-alsa --without-oss --with-gstreamer --with-ffmpeg --without-va --without-sdl
    --without-sane --without-gphoto --without-v4l2 --without-pcap --without-capi --without-opencl
    --without-pcsclite --enable-winscard --without-usb --without-netapi --without-hwloc"

# What it needs: a command or a pkg-config module, and the package with it.
# The C++ compilers are for ICU (icu.dll) and DirectMusic's synthesizer,
# msgfmt for Wine's own windows in the languages other than English.
NEEDS="gcc:gcc x86_64-w64-mingw32-g++:g++-mingw-w64-x86-64 i686-w64-mingw32-g++:g++-mingw-w64-i686
    nasm:nasm ninja:ninja-build glib-mkenums:libglib2.0-dev-bin flex:flex bison:bison msgfmt:gettext pkg-config:pkg-config wayland-scanner:libwayland-bin
    cups-config:libcups2-dev krb5-config:libkrb5-dev"
MODULES="freetype2:libfreetype-dev fontconfig:libfontconfig-dev gnutls:libgnutls28-dev libpulse:libpulse-dev
    dbus-1:libdbus-1-dev libudev:libudev-dev wayland-client:libwayland-dev wayland-egl:libwayland-dev
    xkbcommon:libxkbcommon-dev xkbregistry:libxkbregistry-dev glib-2.0:libglib2.0-dev zlib:zlib1g-dev dav1d:libdav1d-dev ogg:libogg-dev vorbis:libvorbis-dev vulkan:libvulkan-dev egl:libegl-dev"
if [ "$OUT" = --packages ]; then
    for n in $NEEDS $MODULES ccache:ccache; do echo "${n#*:}"; done | sort -u | tr '\n' ' '
    exit 0
fi

[ -d "$OUT/$LIB" ] || exit 0 # a tree without Wine

missing=
for n in $NEEDS; do command -v "${n%%:*}" > /dev/null 2>&1 || missing="$missing ${n#*:}"; done
for n in $MODULES; do pkg-config --exists "${n%%:*}" 2> /dev/null || missing="$missing ${n#*:}"; done
if [ -n "$missing" ]; then
    echo "winebuild: to build Wine these packages are missing:$missing" >&2
    echo "winebuild: install them (sudo apt-get install$missing), or build justOS without Wine (make WINE=0)" >&2
    exit 1
fi

mkdir -p "$CACHE"
CACHE=$(cd "$CACHE" && pwd)
STAMP=$( (LC_ALL=C; cat "$HERE"/wine/*.patch "$HERE"/winemedia.sh; echo "$VERSION $OPTIONS"; sed -n '/^# What is kept/,$p' "$0") | sha256sum | cut -c1-16)
BUILT=$CACHE/wine-$VERSION-$STAMP
if [ ! -d "$BUILT" ]; then
    TAR=$CACHE/wine-$VERSION.tar.xz
    if [ ! -f "$TAR" ] || ! echo "$SUM  $TAR" | sha256sum -c --status; then
        echo "winebuild: downloading wine-$VERSION.tar.xz"
        case $VERSION in *.0) dir=$VERSION ;; *) dir=${VERSION%%.*}.x ;; esac
        curl -sSfL -o "$TAR.part" "https://dl.winehq.org/wine/source/$dir/wine-$VERSION.tar.xz"
        echo "$SUM  $TAR.part" | sha256sum -c --status || { echo "winebuild: wine-$VERSION.tar.xz: wrong SHA-256" >&2; rm -f "$TAR.part"; exit 1; }
        mv "$TAR.part" "$TAR"
    fi
    SRC=$CACHE/src
    BUILD=$CACHE/build
    LOG=$CACHE/build.log
    rm -rf "$SRC" "$BUILD" "$BUILT.part"
    mkdir -p "$SRC" "$BUILD"
    tar -xJf "$TAR" -C "$SRC" --strip-components=1
    n=0
    LC_ALL=C; export LC_ALL # the order of the patches
    for p in "$HERE"/wine/*.patch; do
        patch -d "$SRC" -p1 -s --no-backup-if-mismatch < "$p" || { echo "winebuild: $(basename "$p") does not apply" >&2; exit 1; }
        n=$((n + 1))
    done
    C=
    if command -v ccache > /dev/null; then
        C="ccache "
        # Kept in the cache folder; paths under it do not tell builds apart.
        export CCACHE_DIR="$CACHE/ccache" CCACHE_BASEDIR="$CACHE" CCACHE_NOHASHDIR=1 CCACHE_MAXSIZE=1500M
        ccache -z > /dev/null
    fi
    echo "winebuild: building what plays films and music (log: $LOG)"
    "$HERE"/winemedia.sh "$BUILT.part" "$CACHE" > "$LOG.media" 2>&1 ||
        { echo "winebuild: winemedia.sh failed, see $LOG.media:" >&2
          grep -a -B2 -A4 "rror:\|undefined reference" "$LOG.media" | head -60 >&2; tail -15 "$LOG.media" >&2; exit 1; }
    MEDIA=$BUILT.part/$LIB/media
    PKG_CONFIG_PATH=$MEDIA/lib/pkgconfig
    export PKG_CONFIG_PATH
    echo "winebuild: building Wine $VERSION with $n patches (log: $LOG)"
    # No debugging information: it would go from the image anyway
    # (pestrip.py), and takes four times the room and more time.
    # /dev/ntsync's header is a patch's (server-ntsync-header).
    # shellcheck disable=SC2086
    (cd "$BUILD" && ../src/configure $OPTIONS ac_cv_header_linux_ntsync_h=yes CC="${C}gcc" \
        x86_64_CC="${C}x86_64-w64-mingw32-gcc" x86_64_CXX="${C}x86_64-w64-mingw32-g++" \
        i386_CC="${C}i686-w64-mingw32-gcc" i386_CXX="${C}i686-w64-mingw32-g++" \
        CFLAGS=-O2 CROSSCFLAGS=-O2 > "$LOG" 2>&1 &&
        make -j"$(nproc)" >> "$LOG" 2>&1 && make install-lib DESTDIR="$BUILT.part" >> "$LOG" 2>&1) ||
        { echo "winebuild: the build failed, see $LOG; its errors:" >&2
          grep -a -A4 "error:\|undefined reference\|Error [0-9]" "$LOG" | head -80 >&2
          tail -15 "$LOG" >&2; exit 1; }
    # A WinRT library registers the classes its classes.idl names, if it also
    # imports what defines them: without, programs do not find them.
    empty=$(cd "$BUILD" && find dlls -name classes_r.res -path '*x86_64*' -exec grep -aL DllPath {} +)
    [ -z "$empty" ] || { echo "winebuild: these register no classes: $empty" >&2; exit 1; }
    ! command -v ccache > /dev/null || ccache -s | sed 's/^/winebuild: ccache: /' | head -6
    # What is kept: Wine's own files, the Unix ones without their symbols.
    rm -rf "$BUILT.part/usr/share/man" "$BUILT.part/usr/share/applications" "$BUILT.part/usr/include" \
        "${MEDIA:?}/bin" "${MEDIA:?}/include" "${MEDIA:?}/share" "${MEDIA:?}/libexec" "${MEDIA:?}/lib/pkgconfig"
    find "$BUILT.part/$LIB/x86_64-unix" "$MEDIA" "$BUILT.part/usr/lib/wine" -type f | while read -r f; do
        strip --strip-unneeded "$f" 2> /dev/null || true # the commands are scripts
    done
    mv "$BUILT.part" "$BUILT"
    rm -rf "$SRC" "$BUILD"
    # Only the last one stays.
    for old in "$CACHE"/wine-*-????????????????; do
        [ "$old" = "$BUILT" ] || [ ! -d "$old" ] || rm -rf "$old"
    done
fi

for d in "$LIB" usr/lib/wine usr/share/wine; do
    rm -rf "${OUT:?}/$d"
    mkdir -p "$OUT/$d"
    cp -a "$BUILT/$d/." "$OUT/$d/"
done
# The loader itself, not the small one among the commands that starts it:
# one program less at each start.
ln -sf ../x86_64-linux-gnu/wine/x86_64-unix/wine "$OUT/usr/lib/wine/wine64"
ln -sf wineserver "$OUT/usr/lib/wine/wineserver64"
# Debian's commands in /usr/bin (winecfg-stable, regedit-stable, ...) are
# links to this one.
cat > "$OUT/usr/lib/wine/wineapploader" <<'EOF'
#!/bin/sh -e
name=$(basename "$0" .exe)
exec /usr/lib/wine/wine "${name%%-*}.exe" "$@"
EOF
chmod 755 "$OUT/usr/lib/wine/wineapploader"
echo "winebuild: Wine $VERSION with justOS's patches in $OUT/$LIB"
