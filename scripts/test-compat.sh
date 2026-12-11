#!/bin/sh
# Builds a small Linux program and three Windows programs (scripts/compat:
# console, files and keyboard, and one with a window), puts them on a copy of
# the image together with the store programs and two Java programs (a DEX
# file and two Android apps, one with an XML layout, already built: system/libs/justdex/tests), boots
# justOS and checks that they run: the Linux ABI, the Windows loader (winrun),
# the Dalvik interpreter, `install` and the BusyBox applets.
#
# With the Linux program it also checks the .deb installer's dependencies
# (src/apt.rs): a small Debian archive (scripts/compat/aptarchive.py, signed
# with a test key that goes into the image's /etc/apt/trusted.gpg.d) is
# served from this machine, justOS reaches it at 10.0.2.2 through QEMU's user
# network; a .deb that depends on packages of it is installed, with them, and
# its program runs; a conflict, a corrupted download and an index signed by
# an unknown key are refused.
#
# Needs musl-gcc (musl-tools) and x86_64-w64-mingw32-gcc (mingw-w64), and gpg
# for the archive. If one is missing, that part is skipped (and noted), so the
# script still checks what it can.
#
# Usage: scripts/test-compat.sh <image>
# Prints the lines missing from the session and exits non-zero if any;
# VERBOSE=1 prints the whole session.
set -u
IMAGE=${1:?usage: test-compat.sh <image>}
HERE=$(dirname "$0")
JUSTTOOL=${JUSTTOOL:-$HERE/../tools/target/release/justtool}
WORK=$(mktemp -d)
PIDS=
trap 'for p in $PIDS; do kill "$p" 2>/dev/null; done; rm -rf "$WORK"' EXIT
cp --sparse=always "$IMAGE" "$WORK/justos.img" || exit 2
"$JUSTTOOL" fs "$WORK/justos.img" mkdir /home/compat >/dev/null 2>&1

have_linux=0
have_windows=0

if command -v musl-gcc >/dev/null 2>&1; then
    cat > "$WORK/hello.c" <<'EOF'
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
int main(int argc, char **argv) {
    printf("linux: argc=%d\n", argc);
    for (int i = 0; i < argc; i++) printf("linux: argv[%d]=%s\n", i, argv[i]);
    char *m = malloc(32);
    strcpy(m, "linux: heap ok");
    puts(m);
    free(m);
    printf("linux: float=%.3f\n", 3.14159);
    FILE *f = fopen("out.txt", "w");
    fputs("written by a linux program\n", f);
    fclose(f);
    f = fopen("out.txt", "r");
    char buf[64];
    if (fgets(buf, sizeof buf, f)) printf("linux: read back: %s", buf);
    fclose(f);
    return 0;
}
EOF
    if musl-gcc -static -Os -o "$WORK/lhello" "$WORK/hello.c" 2>/dev/null; then
        strip "$WORK/lhello" 2>/dev/null
        "$JUSTTOOL" fs "$WORK/justos.img" put "$WORK/lhello" /home/compat/lhello >/dev/null && have_linux=1
        # The same program in a Debian package, for `install <file>.deb`
        # (which dpkg installs into /usr/bin).
        mkdir -p "$WORK/deb/usr/bin" "$WORK/debctl" && cp "$WORK/lhello" "$WORK/deb/usr/bin/debhello"
        printf '2.0\n' > "$WORK/debian-binary"
        cat > "$WORK/debctl/control" <<'EOF'
Package: debhello
Version: 1.0
Architecture: amd64
Maintainer: justOS tests <tests@justos.invalid>
Installed-Size: 40
Section: misc
Priority: optional
Description: test program of justOS's compatibility tests
 A static Linux program that prints its arguments.
EOF
        tar -czf "$WORK/control.tar.gz" --owner=0 --group=0 -C "$WORK/debctl" ./control
        tar -czf "$WORK/data.tar.gz" --owner=0 --group=0 -C "$WORK/deb" ./usr
        (cd "$WORK" && ar rc debhello_1.0_amd64.deb debian-binary control.tar.gz data.tar.gz) &&
            "$JUSTTOOL" fs "$WORK/justos.img" put "$WORK/debhello_1.0_amd64.deb" /home/compat/debhello_1.0_amd64.deb >/dev/null
    fi
fi
[ $have_linux = 0 ] && echo "  note: musl-gcc not available, skipping the Linux program"

# The archive for `deb install` with dependencies and `deb get`.
have_apt=0
if [ $have_linux = 1 ] && command -v gpg >/dev/null 2>&1; then
    mkdir -p "$WORK/aptbin"
    printf '#include <stdio.h>\nint main(void) { char b[128]; FILE *f = fopen("/usr/share/aptlib/greeting.txt", "r");\n if (!f) { puts("aptapp: no aptlib"); return 1; }\n if (fgets(b, sizeof b, f)) printf("aptapp: %%s", b); return 0; }\n' > "$WORK/aptapp.c"
    printf '#include <stdio.h>\nint main(void) { puts("aptother: runs"); return 0; }\n' > "$WORK/aptother.c"
    P_APT=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
    if musl-gcc -static -Os -o "$WORK/aptbin/aptapp" "$WORK/aptapp.c" && musl-gcc -static -Os -o "$WORK/aptbin/aptother" "$WORK/aptother.c" &&
        python3 "$HERE/compat/aptarchive.py" "$WORK/www" "$WORK/aptbin" "$WORK/aptlocal" "$WORK/apt-test.asc"; then
        (cd "$WORK/www" && exec python3 -m http.server "$P_APT" --bind 127.0.0.1 >/dev/null 2>&1) & PIDS="$PIDS $!"
        echo "deb http://10.0.2.2:$P_APT/debian test main" > "$WORK/sources.list"
        "$JUSTTOOL" fs "$WORK/justos.img" put "$WORK/sources.list" /etc/apt/sources.list >/dev/null &&
            "$JUSTTOOL" fs "$WORK/justos.img" mkdir /etc/apt/trusted.gpg.d >/dev/null 2>&1
        "$JUSTTOOL" fs "$WORK/justos.img" put "$WORK/apt-test.asc" /etc/apt/trusted.gpg.d/justos-test.asc >/dev/null &&
            "$JUSTTOOL" fs "$WORK/justos.img" put "$WORK/aptlocal/aptapp_1.0_amd64.deb" /home/compat/aptapp_1.0_amd64.deb >/dev/null &&
            "$JUSTTOOL" fs "$WORK/justos.img" put "$WORK/aptlocal/aptbad_1.0_amd64.deb" /home/compat/aptbad_1.0_amd64.deb >/dev/null &&
            have_apt=1
    fi
fi
[ $have_linux = 1 ] && [ $have_apt = 0 ] && echo "  note: gpg not available (or the archive failed), skipping the .deb dependencies"

if command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
    cat > "$WORK/whello.c" <<'EOF'
#include <stdio.h>
#include <stdlib.h>
int main(int argc, char **argv) {
    printf("windows: argc=%d\n", argc);
    for (int i = 0; i < argc; i++) printf("windows: argv[%d]=%s\n", i, argv[i]);
    int *m = malloc(4 * sizeof(int));
    for (int i = 0; i < 4; i++) m[i] = i * i;
    printf("windows: squares %d %d %d %d\n", m[0], m[1], m[2], m[3]);
    free(m);
    printf("windows: float=%.3f\n", 2.71828);
    return 0;
}
EOF
    if x86_64-w64-mingw32-gcc -O2 -o "$WORK/whello.exe" "$WORK/whello.c" 2>/dev/null &&
        x86_64-w64-mingw32-gcc -O2 -o "$WORK/wtest.exe" "$HERE/compat/wtest.c" 2>/dev/null &&
        x86_64-w64-mingw32-gcc -O2 -mwindows -o "$WORK/wgui.exe" "$HERE/compat/wgui.c" 2>/dev/null; then
        for p in whello wtest wgui; do
            "$JUSTTOOL" fs "$WORK/justos.img" put "$WORK/$p.exe" /home/compat/$p.exe >/dev/null || break
        done && have_windows=1
    fi
fi
[ $have_windows = 0 ] && echo "  note: x86_64-w64-mingw32-gcc not available, skipping the Windows program"

cat > "$WORK/t.lua" <<'EOF'
print("lua: " .. _VERSION)
local s = 0
for i = 1, 100 do s = s + i end
print("lua: sum 1..100 = " .. s)
print(string.format("lua: float=%.3f", 1.0 / 3.0))
EOF
"$JUSTTOOL" fs "$WORK/justos.img" put "$WORK/t.lua" /home/compat/t.lua >/dev/null
DEX=$HERE/../system/libs/justdex/tests
"$JUSTTOOL" fs "$WORK/justos.img" put "$DEX/Basics.dex" /home/compat/Basics.dex >/dev/null
"$JUSTTOOL" fs "$WORK/justos.img" put "$DEX/SelfTest.apk" /home/compat/SelfTest.apk >/dev/null
"$JUSTTOOL" fs "$WORK/justos.img" put "$DEX/Layout.apk" /home/compat/Layout.apk >/dev/null

# Build the session depending on what is available.
{
    echo '@sleep 1'
    echo 'cd sys:/home/compat'
    echo 'install busybox'
    echo 'install lua'
    echo 'echo busybox-echo-works'
    echo 'seq 1 3'
    echo 'grep linux t.lua'
    [ $have_linux = 1 ] && { echo './lhello one two'; echo 'install debhello_1.0_amd64.deb'; echo 'debhello from-deb'; }
    # The question before the download is answered with "s".
    [ $have_apt = 1 ] && cat <<EOF
deb install aptapp_1.0_amd64.deb
s
aptapp
deb get -y aptother
aptother
deb install -y aptbad_1.0_amd64.deb
deb get -y aptcorrupt
write sys:/etc/apt/sources.list deb http://10.0.2.2:$P_APT/debian untrusted main
deb update
EOF
    # wtest reads a number from the keyboard: the line after it.
    [ $have_windows = 1 ] && { echo 'whello.exe alpha beta'; echo 'wtest.exe'; echo '21'; echo 'wgui.exe'; echo '@sleep 2'; }
    echo 'lua t.lua'
    echo 'Basics.dex'
    echo '@sleep 2'
    echo 'SelfTest.apk'
    echo '@sleep 2'
    echo 'Layout.apk'
    echo '@sleep 2'
    echo 'shutdown'
} > "$WORK/session.txt"

{
    echo 'busybox-echo-works'
    echo 'lua: sum 1..100 = 5050'
    echo 'lua: float=0.333'
    echo 'Ciao da Java! args=0'
    echo '0.30000000000000004'
    echo '[cerchio(3.14), quadrato(4.00), rettangolo(6.00)] made=3'
    echo '{la=3, neve=2, roccia=1} la 2 false'
    echo '30 63 -1360544799 false 0.30871945533265976'
    echo 'I/selftest: window open'
    echo 'I/selftest: label clic 2'
    echo 'I/selftest: destroyed after 2 clicks'
    echo 'D/Layout: Premi Ciao dal layout! 3 ff6200ee true'
    echo 'D/Layout: piè di pagina lun,mar,Layout'
    echo 'D/Layout: label Premuto 2 volte'
    echo 'D/Layout: closed after 2'
    [ $have_linux = 1 ] && { echo 'linux: heap ok'; echo 'linux: float=3.142'; echo 'linux: read back: written by a linux program'; echo 'linux: argv[1]=from-deb'; }
    [ $have_apt = 1 ] && cat <<EOF
Servono anche 3 pacchetti
aptpre, aptlib, aptprov
aptapp: greeting from aptlib 1.2
«aptother» è installato
aptother: runs
«aptbad» non va d'accordo con «debhello», che è installato
«aptcorrupt» scaricato non corrisponde all'indice firmato
l'indice di 10.0.2.2:$P_APT untrusted non ha una firma valida di Debian
EOF
    [ $have_windows = 1 ] && cat <<'EOF'
windows: squares 0 1 4 9
windows: float=2.718
wtest: first line 'line one'
wtest: scanned 42 word 3.50
wtest: size 22
wtest: sorted 1 3 5 7 9
wtest: HELLO, JUSTOS 13
wtest: sqrt2=1.4142 sin1=0.841 pow=1024 neg=-17
wtest: strtol 31 atoi -250
wtest: 00042|ab  |ff
wtest: sscanf 46
wtest: win32 read 10 'win32 file' size 10
wtest: missing file error 2
wtest: you typed 21, doubled 42
wgui: create
wgui: user message 42
wgui: painted 1 pixel 0000ff
wgui: quit 7
EOF
} > "$WORK/expect.txt"

# The archive's packages take a few more dpkg runs.
[ $have_apt = 1 ] && export QEMU_TIMEOUT=${QEMU_TIMEOUT:-300}
STEP_WAIT=${STEP_WAIT:-2} "$HERE/test.sh" "$WORK/justos.img" "$WORK/session.txt" > "$WORK/out.txt" 2>&1
STATUS=$?
FAILED=0
while IFS= read -r pattern; do
    [ -z "$pattern" ] && continue
    if ! grep -Fq -- "$pattern" "$WORK/out.txt"; then
        printf '  missing: %s\n' "$pattern"
        FAILED=1
    fi
done < "$WORK/expect.txt"
[ $STATUS -ne 0 ] && { echo "  the kernel stopped"; FAILED=1; }
if [ "${VERBOSE:-0}" = 1 ]; then
    cat "$WORK/out.txt"
elif [ $FAILED = 1 ]; then
    # Where it went wrong, for a run whose files are gone (CI).
    echo "  the session, from the first program on:"
    sed -n '/cd sys:\/home\/compat/,$p' "$WORK/out.txt" | tail -n 150 | sed 's/^/    | /'
fi
if [ $FAILED = 0 ]; then
    echo "  ok    compat ($(grep -c . "$WORK/expect.txt") checks, linux=$have_linux windows=$have_windows apt=$have_apt)"
fi
exit $FAILED
