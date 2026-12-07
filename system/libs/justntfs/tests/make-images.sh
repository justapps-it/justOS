#!/bin/sh
# Makes the NTFS images the tests read, with Linux's tools: mkntfs and
# ntfs-3g (run as root, for FUSE). Two volumes: clusters of 4 KiB (with a
# folder Windows compresses) and of 512 bytes (with files so fragmented
# that their runs spill into other records, through an attribute list).
set -e
cd "$(dirname "$0")/data"
export LC_ALL=C.UTF-8
tmp=$(mktemp -d)
trap 'umount "$tmp/m" 2>/dev/null || true; rm -rf "$tmp"' EXIT
mkdir "$tmp/m"

attrib() { # path, attributes as hex (FILE_ATTRIBUTE_*)
    python3 -c 'import os,sys; os.setxattr(sys.argv[1], "system.ntfs_attrib_be", int(sys.argv[2],16).to_bytes(4,"big"))' "$1" "$2"
}

common() {
    m=$1
    printf 'Ciao da Windows!\r\n' > "$m/LEGGIMI.TXT"
    mkdir -p "$m/Documenti/Lettere importanti"
    printf 'Cara nonna,\n' > "$m/Documenti/Lettere importanti/Lettera alla nonna del 2026.txt"
    printf 'accenti\n' > "$m/Documenti/perché così.txt"
    ln "$m/LEGGIMI.TXT" "$m/Documenti/collegamento.txt"
    printf 'nascosto' > "$m/nascosto.txt"
    attrib "$m/nascosto.txt" 2
    mkdir "$m/Vuota"
    # Enough names for the folder's index to need blocks and subnodes.
    mkdir "$m/Molti"
    i=0
    while [ $i -lt 300 ]; do
        printf '%d' $i > "$m/Molti/file numero $i.txt"
        i=$((i + 1))
    done
    # A sparse file: 10 MiB of nothing between two words.
    printf 'inizio' > "$m/sparso.bin"
    printf 'fine' | dd of="$m/sparso.bin" bs=1 seek=10485760 conv=notrunc 2>/dev/null
}

lines() { # count
    i=0
    while [ $i -lt "$1" ]; do
        printf 'riga %05d del file grande..........................................\n' $i
        i=$((i + 1))
    done
}

# A file that has to go in the holes left between many small ones: so
# many runs that they spill into other records, through an attribute list.
fragmented() { # dir
    python3 - "$1" <<'PY'
import os, sys
d = sys.argv[1]
os.mkdir(os.path.join(d, "Buchi"))
for i in range(1400):
    with open(os.path.join(d, "Buchi", "b%d" % i), "wb") as f:
        f.write(bytes([i % 256]) * 1536)
# The rest of the space, but for a little.
st = os.statvfs(d)
with open(os.path.join(d, "riempitivo.bin"), "wb") as f:
    f.write(b"\0" * (st.f_bavail * st.f_frsize - 256 * 1024))
for i in range(0, 1400, 2):
    os.remove(os.path.join(d, "Buchi", "b%d" % i))
st = os.statvfs(d)
n = st.f_bavail * st.f_frsize * 9 // 10
with open(os.path.join(d, "frammentato.bin"), "wb") as f:
    f.write(bytes((k * 7 + k // 512) % 251 for k in range(n)))
PY
}

make() { # name, cluster size, label, extra
    name=$1
    rm -f "$tmp/$name.img"
    truncate -s 48M "$tmp/$name.img"
    mkntfs -F -Q -q -c "$2" -L "$3" "$tmp/$name.img" 2>/dev/null
    ntfs-3g -o big_writes "$tmp/$name.img" "$tmp/m"
    common "$tmp/m"
    lines 2400 > "$tmp/m/grande.bin"
    $4 "$tmp/m"
    umount "$tmp/m"
    gzip -9n < "$tmp/$name.img" > "$name.img.gz"
}

compressed() {
    m=$1
    mkdir "$m/Compressa"
    attrib "$m/Compressa" 800
    lines 4000 > "$m/Compressa/testo.txt"
    # Bytes that do not compress: units stored as they are.
    python3 -c 'import sys
x = 7
out = bytearray()
for _ in range(70000):
    x = (x * 1103515245 + 12345) & 0x7FFFFFFF
    out.append((x >> 16) & 0xFF)
sys.stdout.buffer.write(out)' > "$m/Compressa/casuale.bin"
    # A compressed file with a hole.
    printf 'testa' > "$m/Compressa/buco.bin"
    printf 'coda' | dd of="$m/Compressa/buco.bin" bs=1 seek=300000 conv=notrunc 2>/dev/null
}

small() {
    # One file with so many names that they do not fit in its record.
    mkdir "$1/Nomi"
    lines 300 > "$1/Nomi/originale.txt"
    i=0
    while [ $i -lt 40 ]; do
        ln "$1/Nomi/originale.txt" "$1/Nomi/un altro nome piuttosto lungo per lo stesso file $i.txt"
        i=$((i + 1))
    done
    fragmented "$1"
}

make ntfs4k 4096 "Disco Windows" compressed
make ntfs512 512 "Piccoli cluster" small
ls -l
