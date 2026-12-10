#!/bin/sh
# Disks of other systems in justOS: a USB stick with a FAT16 partition that
# does not end on a 4 KiB block, a memory card with exFAT and no partition
# table, and an NTFS disk from Windows. justOS has to mount them by
# themselves, read them and write on them, and the checkers and tools of
# Linux (fsck.fat, fsck.exfat, ntfs-3g's) must find nothing wrong afterwards.
#
# Needs mkfs.fat, mtools and python3; fsck.fat, fsck.exfat and ntfs-3g's
# ntfsfix and ntfscat when installed.
# Usage: scripts/test-windisks.sh <image>   (DISK=cdrom with a live CD)
set -eu
IMAGE=${1:?usage: test-windisks.sh <image>}
HERE=$(cd "$(dirname "$0")" && pwd)
DATA=$HERE/../system/libs
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
export LC_ALL=C.UTF-8 MTOOLS_SKIP_CHECK=1

# The stick: an MBR, then FAT16 in 40001 sectors from sector 2048.
PART=40001
truncate -s $((PART * 512)) "$WORK/part.img"
mkfs.fat -F 16 -n CHIAVETTA "$WORK/part.img" >/dev/null
# mkfs.fat rounds to 1 KiB: the volume takes the partition's last sector too.
python3 -c 'import sys
with open(sys.argv[1], "r+b") as f:
    f.seek(19); f.write(int(sys.argv[2]).to_bytes(2, "little"))' "$WORK/part.img" $PART
printf 'Ciao da Windows!\r\n' > "$WORK/leggimi.txt"
mcopy -i "$WORK/part.img" "$WORK/leggimi.txt" ::/LEGGIMI.TXT
mmd -i "$WORK/part.img" "::/Documenti"
truncate -s 32M "$WORK/stick.img"
python3 -c 'import struct, sys
e = struct.pack("<B3sB3sII", 0, b"\0\0\0", 6, b"\0\0\0", 2048, int(sys.argv[2]))
with open(sys.argv[1], "r+b") as f:
    f.seek(446); f.write(e); f.seek(510); f.write(b"\x55\xaa")' "$WORK/stick.img" $PART
dd if="$WORK/part.img" of="$WORK/stick.img" bs=512 seek=2048 conv=notrunc status=none

# The card and the Windows disk: the images of the libraries' tests.
gzip -dc "$DATA/justfat/tests/data/exfat.img.gz" > "$WORK/card.img"
gzip -dc "$DATA/justntfs/tests/data/ntfs4k.img.gz" > "$WORK/windows.img"

cat > "$WORK/cmds.txt" <<'EOT'
@sleep 4
vol
ls chiavetta:/
cat chiavetta:/leggimi.txt
write "chiavetta:/Scritto da justOS.txt" Ciao Windows, sono justOS
cp sys:/home/welcome.txt chiavetta:/Documenti/benvenuto.txt
mkdir "chiavetta:/Una cartella nuova"
check chiavetta
cat "chiavetta:/Scritto da justOS.txt"
ls disco-exfat:/Documenti
cat "disco-exfat:/Documenti/Lettere importanti/Lettera alla nonna del 2026.txt"
write disco-exfat:/nuovo.txt sulla scheda
check disco-exfat
ls disco-windows:/
cat "disco-windows:/Documenti/Lettere importanti/Lettera alla nonna del 2026.txt"
hex disco-windows:/Compressa/testo.txt
write "disco-windows:/Scritto da justOS.txt" Ciao Windows, sono justOS su NTFS
cp sys:/home/welcome.txt disco-windows:/Documenti/benvenuto.txt
mkdir "disco-windows:/Una cartella nuova"
mv disco-windows:/nascosto.txt "disco-windows:/Una cartella nuova/spostato.txt"
rm disco-windows:/sparso.bin
cat "disco-windows:/Scritto da justOS.txt"
ls "disco-windows:/Una cartella nuova"
unmount disco-windows
unmount chiavetta
unmount disco-exfat
shutdown
EOT

# The BIOS would boot from the stick before a CD: the CD first (DISK=cdrom
# runs this on the live CD, which needs no Linux packages to build).
BOOT=
[ "${DISK:-ide}" = cdrom ] && BOOT="-boot order=d"
QEMU_TIMEOUT=${QEMU_TIMEOUT:-150} "$HERE/test.sh" "$IMAGE" "$WORK/cmds.txt" $BOOT \
    -device qemu-xhci,id=u -drive if=none,id=stick,format=raw,file="$WORK/stick.img" \
    -device usb-storage,bus=u.0,port=1,drive=stick \
    -drive if=none,id=card,format=raw,file="$WORK/card.img" -device usb-storage,bus=u.0,port=2,drive=card \
    -drive if=none,id=win,format=raw,file="$WORK/windows.img" -device usb-storage,bus=u.0,port=3,drive=win \
    > "$WORK/out.txt" 2>&1 || { cat "$WORK/out.txt"; echo "FAIL: the kernel stopped"; exit 1; }

FAILED=0
expect() {
    if grep -q -- "$1" "$WORK/out.txt"; then
        printf '  ok    %s\n' "$1"
    else
        printf '  FAIL  no "%s"\n' "$1"
        FAILED=1
    fi
}
expect "mounted chiavetta: (CHIAVETTA, FAT16"
expect "mounted disco-exfat: (Disco exFAT, exFAT"
expect "mounted disco-windows: (Disco Windows, NTFS"
expect "Ciao da Windows!"
expect "Ciao Windows, sono justOS"
expect "chiavetta: no problems found"
expect "perché così.txt"  # typed on the serial console, accents do not arrive: listed
expect "disco-exfat: no problems found"
expect "Cara nonna,"
expect "riga 00000 del f"
expect "Ciao Windows, sono justOS su NTFS"
expect "spostato.txt"
expect "disco-windows: unmounted"

# What justOS wrote, as Linux sees it.
dd if="$WORK/stick.img" of="$WORK/part.img" bs=512 skip=2048 count=$PART status=none
if command -v fsck.fat >/dev/null; then
    if fsck.fat -n "$WORK/part.img" > "$WORK/fsck.txt" 2>&1; then echo "  ok    fsck.fat"; else cat "$WORK/fsck.txt"; FAILED=1; fi
fi
if command -v fsck.exfat >/dev/null; then
    if fsck.exfat -n "$WORK/card.img" > "$WORK/fsck.txt" 2>&1; then echo "  ok    fsck.exfat"; else cat "$WORK/fsck.txt"; FAILED=1; fi
fi
if mtype -i "$WORK/part.img" "::/Scritto da justOS.txt" | grep -q "sono justOS"; then
    echo "  ok    mtools reads the file justOS wrote"
else
    echo "  FAIL  mtools does not read the file justOS wrote"; FAILED=1
fi
mdir -i "$WORK/part.img" ::/Documenti | grep -q benvenuto || { echo "  FAIL  no benvenuto.txt"; FAILED=1; }
if command -v ntfsfix >/dev/null; then
    if ntfsfix -n "$WORK/windows.img" > "$WORK/fsck.txt" 2>&1; then echo "  ok    ntfsfix"; else cat "$WORK/fsck.txt"; FAILED=1; fi
fi
if command -v ntfscat >/dev/null; then
    if ntfscat "$WORK/windows.img" "/Scritto da justOS.txt" | grep -q "su NTFS" &&
        ntfscat "$WORK/windows.img" "/Documenti/benvenuto.txt" | grep -q . &&
        ntfscat "$WORK/windows.img" "/Una cartella nuova/spostato.txt" >/dev/null; then
        echo "  ok    ntfs-3g reads the files justOS wrote"
    else
        echo "  FAIL  ntfs-3g does not read the files justOS wrote"; FAILED=1
    fi
    if ntfscat "$WORK/windows.img" /sparso.bin >/dev/null 2>&1; then echo "  FAIL  sparso.bin still there"; FAILED=1; fi
fi
[ $FAILED = 0 ] || { [ "${VERBOSE:-0}" = 1 ] && cat "$WORK/out.txt"; }
exit $FAILED
