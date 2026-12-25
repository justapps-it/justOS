#!/bin/sh
# What Windows programs play films and music with: GStreamer and FFmpeg,
# that Wine's Media Foundation, DirectShow and Windows Media call, built
# small. Debian's packages with their needs take 220 MiB (speech, neural
# networks, encoders); these read files and decode, and take a tenth.
#
# They are Wine's own and live beside it (/usr/lib/x86_64-linux-gnu/wine/media,
# a path compiled in): Debian's packages, installed for a Linux program, do
# not touch them nor are touched. GLib and dav1d (AV1) are the tree's.
#
# FFmpeg under the LGPL: every decoder, parser and file format, and the
# encoders of AAC and PCM (programs that record). No network, devices,
# filters or programs. Of GStreamer's plugins those Wine asks for by name,
# the readers of MP4, Matroska, AVI, Windows Media and the like, and the parsers in between.
#
# Usage: tools/linux/winemedia.sh <folder> <cache>
#        builds into <folder>/usr/lib/x86_64-linux-gnu/wine/media, for
#        winebuild.sh, that asks which tools are needed too.
set -eu
OUT=${1:?usage: winemedia.sh <folder> <cache>}
CACHE=${2:?usage: winemedia.sh <folder> <cache>}
PREFIX=/usr/lib/x86_64-linux-gnu/wine/media
mkdir -p "$OUT" "$CACHE"
OUT=$(cd "$OUT" && pwd)
CACHE=$(cd "$CACHE" && pwd)
WORK=$CACHE/media
rm -rf "$WORK"
mkdir -p "$WORK"

# source <name-version.tar.?z> <SHA-256> <addresses...>: unpacked in $WORK.
fetch() {
    file=$CACHE/$1 sum=$2
    shift 2
    for url; do
        if [ -f "$file" ] && echo "$sum  $file" | sha256sum -c --status; then break; fi
        curl -sSfL --retry 3 -o "$file" "$url" || true
    done
    echo "$sum  $file" | sha256sum -c --status || { echo "winemedia: $(basename "$file") cannot be had, or its SHA-256 is wrong" >&2; exit 1; }
    tar -xf "$file" -C "$WORK"
}
DEBIAN=https://deb.debian.org/debian/pool/main
GST=1.26.2
fetch meson-1.7.0.tar.gz 08efbe84803eed07f863b05092d653a9d348f7038761d900412fddf56deb0284 \
    https://github.com/mesonbuild/meson/releases/download/1.7.0/meson-1.7.0.tar.gz $DEBIAN/m/meson/meson_1.7.0.orig.tar.gz
fetch ffmpeg-7.1.6.tar.xz d1406dea139dba8b99409d78222272fe25fe30cc5dad7e11c70874f45e4ed17f \
    https://ffmpeg.org/releases/ffmpeg-7.1.6.tar.xz $DEBIAN/f/ffmpeg/ffmpeg_7.1.6.orig.tar.xz
fetch orc-0.4.41.tar.xz cb1bfd4f655289cd39bc04642d597be9de5427623f0861c1fc19c08d98467fa2 \
    https://gstreamer.freedesktop.org/src/orc/orc-0.4.41.tar.xz $DEBIAN/o/orc/orc_0.4.41.orig.tar.xz
while read -r name debian sum; do
    fetch "$name-$GST.tar.xz" "$sum" "https://gstreamer.freedesktop.org/src/$name/$name-$GST.tar.xz" \
        "$DEBIAN/g/$debian/${debian}_$GST.orig.tar.xz"
done << LIST
gstreamer gstreamer1.0 f75334a3dff497c240844304a60015145792ecc3b6b213ac19841ccbd6fdf0ad
gst-plugins-base gst-plugins-base1.0 f4b9fc0be852fe5f65401d18ae6218e4aea3ff7a3c9f8d265939b9c4704915f7
gst-plugins-good gst-plugins-good1.0 d864b9aec28c3a80895468c909dd303e5f22f92d6e2b1137f80e2a1454584339
gst-plugins-bad gst-plugins-bad1.0 cb116bfc3722c2de53838899006cafdb3c7c0bc69cd769b33c992a8421a9d844
gst-libav gst-libav1.0 2eceba9cae4c495bb4ea134c27f010356036f1fa1972db5f54833f5f6c9f8db0
LIST

fetch gst-plugins-ugly-1.26.3.tar.xz 417f5ee895f734ac0341b3719c175fff16b4c8eae8806e29e170b3bcb3d9dba5 \
    https://gstreamer.freedesktop.org/src/gst-plugins-ugly/gst-plugins-ugly-1.26.3.tar.xz \
    $DEBIAN/g/gst-plugins-ugly1.0/gst-plugins-ugly1.0_1.26.3.orig.tar.xz

# Built for $PREFIX and put in $OUT, where pkg-config is told they are.
STAGE=$OUT$PREFIX
CC=gcc
! command -v ccache > /dev/null || CC="ccache gcc"
export CC
export PATH="$STAGE/bin:$PATH" LD_LIBRARY_PATH="$STAGE/lib" PKG_CONFIG_PATH="$STAGE/lib/pkgconfig"
RPATH="-Wl,-rpath,$PREFIX/lib"
# What links to them (Wine too) finds them where they will be.
staged() {
    sed -i "s|^\\([a-z]*\\)=$PREFIX|\\1=$STAGE|; /rpath/!s|^Libs: |Libs: $RPATH -Wl,-rpath-link,$STAGE/lib |" "$STAGE"/lib/pkgconfig/*.pc
}

echo "winemedia: building FFmpeg"
(cd "$WORK/ffmpeg-7.1.6" && ./configure --prefix="$PREFIX" --cc="$CC" --extra-ldflags="$RPATH" \
    --enable-shared --disable-static --disable-programs --disable-doc --disable-debug --disable-autodetect \
    --disable-network --disable-avdevice --disable-filters --disable-postproc --disable-swscale \
    --disable-encoders --enable-encoder=aac,pcm_s16le --disable-muxers --disable-hwaccels --disable-indevs --disable-outdevs \
    --enable-zlib --enable-libdav1d &&
    make -j"$(nproc)" && make install DESTDIR="$OUT")
staged

# meson <folder> <options...>
build() {
    dir=$WORK/$1
    shift
    echo "winemedia: building $(basename "$dir")"
    (cd "$dir" && LDFLAGS="$RPATH -L$STAGE/lib -Wl,-rpath-link,$STAGE/lib" python3 -I "$WORK/meson-1.7.0/meson.py" setup b \
        --prefix="$PREFIX" --libdir=lib --buildtype=release --wrap-mode=nodownload -Dauto_features=disabled "$@" &&
        ninja -C b && DESTDIR="$OUT" python3 -I "$WORK/meson-1.7.0/meson.py" install -C b --no-rebuild)
    staged
}
build orc-0.4.41 -Dtools=enabled
build gstreamer-$GST -Dgst_parse=false -Dregistry=true -Dtracer_hooks=false -Dtools=enabled -Dcheck=disabled \
    -Dptp-helper=disabled -Dpackage-origin=justOS
build gst-plugins-base-$GST -Dorc=enabled -Dapp=enabled -Daudioconvert=enabled -Daudioresample=enabled -Dplayback=enabled \
    -Drawparse=enabled -Dtypefind=enabled -Dvideoconvertscale=enabled -Dvolume=enabled -Dogg=enabled \
    -Dvorbis=enabled
build gst-plugins-good-$GST -Dorc=enabled -Dasm=disabled -Disomp4=enabled -Dmatroska=enabled -Davi=enabled -Daudioparsers=enabled \
    -Ddeinterlace=enabled -Dvideofilter=enabled -Dwavparse=enabled -Dflv=enabled -Did3demux=enabled -Dapetag=enabled \
    -Dicydemux=enabled -Dautodetect=enabled
build gst-plugins-bad-$GST -Dorc=enabled -Dvideoparsers=enabled -Dasfmux=enabled -Dmpegdemux=enabled -Dmpegtsdemux=enabled -Dgpl=disabled
build gst-plugins-ugly-1.26.3 -Dasfdemux=enabled -Drealmedia=enabled -Dgpl=disabled
# It leaves FFmpeg's decoders made of other libraries to GStreamer's own
# plugins, and dav1d's is written in Rust: AV1 through FFmpeg's.
sed -i 's/if (!strncmp (in_plugin->name, "lib", 3)) {/if (!strncmp (in_plugin->name, "lib", 3) \&\& strcmp (in_plugin->name, "libdav1d")) {/' \
    "$WORK/gst-libav-$GST/ext/libav/gstavviddec.c"
build gst-libav-$GST

echo "winemedia: $(du -sm "$STAGE" | cut -f1) MiB with headers"
