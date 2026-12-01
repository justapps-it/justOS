#!/bin/sh
# The Android Translation Layer (ATL) as an archive for the store: Alpine
# Linux's package of it (edge/testing, GPL) and everything it needs, from
# musl to GTK 4, ART and Mesa's llvmpipe, unpacked into a tree of their own
# with atl-run (tools/linux/atl/atl-run.c) beside them. The store unpacks
# the archive into /opt/android; a double click on an .apk then opens it
# with `/opt/android/atl-run app.apk`, which enters the tree as a container
# (bind mounts and chroot).
#
# apk (Alpine's package tool, its static build) fetches the packages and
# checks each against Alpine's signing keys, which come from Alpine's own
# repository of them (aports, main/alpine-keys) over HTTPS. Absolute
# symbolic links in the tree are made relative, as justOS follows links
# from the root of the volume.
#
# Usage: tools/linux/atl.sh [out folder]   (default build/atl)
# Gives <out>/android-atl.tar.xz and its SHA-256 and size for the catalog.
set -eu
OUT=${1:-build/atl}
HERE=$(cd "$(dirname "$0")" && pwd)
MIRROR=https://dl-cdn.alpinelinux.org/alpine
KEYS=https://gitlab.alpinelinux.org/alpine/aports/-/raw/master/main/alpine-keys
mkdir -p "$OUT/keys"
OUT=$(cd "$OUT" && pwd)

# Alpine's keys for x86_64 packages.
for k in alpine-devel@lists.alpinelinux.org-4a6a0840.rsa.pub \
         alpine-devel@lists.alpinelinux.org-5261cecb.rsa.pub \
         alpine-devel@lists.alpinelinux.org-6165ee59.rsa.pub; do
    [ -s "$OUT/keys/$k" ] || curl -sSfo "$OUT/keys/$k" "$KEYS/$k"
done

# apk itself, its signature checked with openssl before it runs.
if [ ! -x "$OUT/apk.static" ]; then
    name=$(curl -sSf "$MIRROR/edge/main/x86_64/" | grep -o 'apk-tools-static-[0-9][^"]*\.apk' | sort -V | tail -n 1)
    curl -sSfo "$OUT/apk-tools.apk" "$MIRROR/edge/main/x86_64/$name"
    rm -rf "$OUT/apk-tools"; mkdir -p "$OUT/apk-tools"
    python3 "$HERE/atl/apkcheck.py" "$OUT/apk-tools.apk" "$OUT/keys" "$OUT/apk-tools"
    cp "$OUT/apk-tools/sbin/apk.static" "$OUT/apk.static"
    rm -rf "$OUT/apk-tools" "$OUT/apk-tools.apk"
fi

TREE=$OUT/tree
rm -rf "$TREE"; mkdir -p "$TREE"
"$OUT/apk.static" --arch x86_64 --root "$TREE" --usermode --initdb --keys-dir "$OUT/keys" \
    -X "$MIRROR/edge/main" -X "$MIRROR/edge/community" -X "$MIRROR/edge/testing" \
    --update-cache --no-scripts --no-progress \
    add alpine-baselayout-data musl android-translation-layer \
        mesa-dri-gallium mesa-egl font-dejavu adwaita-icon-theme
rm -rf "$TREE/var/cache/apk" "$TREE/etc/apk/keys"
mkdir -p "$TREE/etc/apk/keys" && cp "$OUT/keys"/*.pub "$TREE/etc/apk/keys/"

# Absolute links made relative to where they are.
find "$TREE" -type l | while read -r link; do
    to=$(readlink "$link")
    case $to in
        /*) rel=$(realpath -m --relative-to="$(dirname "$link")" "$TREE$to"); ln -sfn "$rel" "$link" ;;
    esac
done

# Android's typefaces by name (Roboto…) as the tree's DejaVu.
cp "$HERE/atl/fonts-local.conf" "$TREE/etc/fonts/local.conf"
musl-gcc -static -O2 -o "$TREE/atl-run" "$HERE/atl/atl-run.c"
strip "$TREE/atl-run"
# Under a top folder of its own, which the store leaves out as it unpacks
# into /opt/android. S: not the targets of symbolic links, which would
# turn ../x into android./x.
tar -C "$TREE" --transform 's,^\.,android,S' -cJf "$OUT/android-atl.tar.xz" .
echo "sha256 $(sha256sum "$OUT/android-atl.tar.xz" | cut -d' ' -f1)"
echo "bytes $(stat -c %s "$OUT/android-atl.tar.xz")"
"$OUT/apk.static" --root "$TREE" info -v 2>/dev/null | grep -E '^(android-translation-layer|art_standalone)-' || true
