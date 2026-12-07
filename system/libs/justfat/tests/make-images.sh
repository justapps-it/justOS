#!/bin/sh
# Makes the test images in data/ with the tools of Linux (dosfstools,
# exfatprogs, exfat-fuse or the kernel's exfat): FAT12, FAT16, FAT32 and
# exFAT with the same files, gzipped. Run as root (it mounts them).
set -e
cd "$(dirname "$0")/data"
tmp=$(mktemp -d)
trap 'umount "$tmp/m" 2>/dev/null || fusermount -u "$tmp/m" 2>/dev/null || true; rm -rf "$tmp"' EXIT
mkdir "$tmp/m"
loop=

fill() {
    m=$1
    printf 'Ciao da Windows!\r\n' > "$m/LEGGIMI.TXT"
    printf 'lower\n' > "$m/lower.txt"
    mkdir -p "$m/Documenti/Lettere importanti"
    printf 'Cara nonna,\n' > "$m/Documenti/Lettere importanti/Lettera alla nonna del 2026.txt"
    printf 'accenti\n' > "$m/Documenti/perché così.txt"
    # A file over many clusters, written in pieces between others so that
    # its clusters are not in one run.
    i=0
    while [ $i -lt 40 ]; do
        printf 'riga %05d del file grande..........................................\n' $i >> "$m/grande.bin"
        printf 'x%d' $i > "$m/Documenti/piccolo$i.txt"
        i=$((i + 1))
    done
    j=0
    while [ $j -lt 60 ]; do
        cat "$m/grande.bin" >> "$m/grande2.bin"
        j=$((j + 1))
    done
    mv "$m/grande2.bin" "$m/grande.bin"
    mkdir "$m/Vuota"
    printf 'nascosto' > "$m/nascosto.txt"
}

mk() {
    name=$1 size=$2; shift 2
    rm -f "$tmp/$name.img"
    truncate -s "$size" "$tmp/$name.img"
    "$@" "$tmp/$name.img" >/dev/null
    if [ "${name#exfat}" != "$name" ]; then
        # exfat-fuse wants a block device: a loop device over the image.
        loop=$(losetup -f --show "$tmp/$name.img")
        mount -t exfat "$loop" "$tmp/m" 2>/dev/null || mount.exfat-fuse "$loop" "$tmp/m"
    else
        mount -o loop "$tmp/$name.img" "$tmp/m" 2>/dev/null || {
            # No loop devices: mtools.
            fill_mtools "$tmp/$name.img"
            gzip -9n < "$tmp/$name.img" > "$name.img.gz"
            return
        }
    fi
    fill "$tmp/m"
    umount "$tmp/m" 2>/dev/null || fusermount -u "$tmp/m"
    [ -n "$loop" ] && losetup -d "$loop"
    loop=
    gzip -9n < "$tmp/$name.img" > "$name.img.gz"
}

fill_mtools() {
    img=$1
    d=$(mktemp -d)
    fill "$d"
    export MTOOLS_SKIP_CHECK=1
    export LC_ALL=C.UTF-8
    (cd "$d" && mcopy -s -i "$img" -- * ::/)
    mattrib -i "$img" +h ::/nascosto.txt
    rm -rf "$d"
}

mk fat12 1M mkfs.fat -F 12 -n CHIAVETTA
mk fat16 8M mkfs.fat -F 16 -s 1 -n "SD CARD"
mk fat32 40M mkfs.fat -F 32 -s 1 -n USB32
mk exfat 4M mkfs.exfat -L "Disco exFAT"
ls -l
