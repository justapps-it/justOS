#!/bin/sh
# Opens the PDF in Acrobat Reader with the exceptions and the libraries
# traced, and prints what came before the crash (why-acrobat.steps).
cd /usr/lib/wine || exit 1
exe='C:\Program Files\Adobe\Acrobat DC\Acrobat\Acrobat.exe'
[ -f '/home/.wine/drive_c/Program Files/Adobe/Acrobat DC/Acrobat/Acrobat.exe' ] ||
    exe='C:\Program Files\Adobe\Acrobat Reader DC\Reader\AcroRd32.exe'
# Only what Annots.api itself calls is traced by +relay.
./wine64 reg add 'HKCU\Software\Wine\Debug' /v RelayFromInclude /d Annots.api /f
WINEDEBUG=err+all,fixme+all,+loaddll,+seh,+relay ./wine64 "$exe" 'Z:\home\paper.pdf' > /home/acro.log 2>&1 &
sleep 200
log=/home/acro.log
line=$(grep -a -n -m1 'dispatch_exception code=c0000005' $log | cut -d: -f1)
last=$(grep -a -n 'dispatch_exception code=c0000005' $log | tail -n 1 | cut -d: -f1)
echo "faults: $(grep -a -c 'dispatch_exception code=c0000005' $log) first at ${line:-none} last at ${last:-none}"
line=${last:-1}
th=$(sed -n "${line}p" $log | cut -d: -f1)
echo fault:
sed -n "${line},$((line + 40))p" $log | grep -a "^$th:" | grep -a 'code=\|info\[\|rip=\|rax=\|rcx=\|rsi=\|r8=' | head -n 10 | sed 's/^[0-9a-f]*:trace:seh://' | cut -c1-180
addr=$(sed -n "${line}p" $log | sed -n 's/.*addr=\([0-9A-F]*\).*/\1/p')
echo "module of $addr:"
head -n "$line" $log | grep -a 'trace:loaddll:.*Loaded L' |
    sed -n 's/.*Loaded L"\(.*\)" at \([0-9A-F]*\): \([a-z]*\)/\2 \3 \1/p' |
    awk -v a="$addr" '{ b = $1; while (length(b) < 16) b = "0" b; while (length(a) < 16) a = "0" a; if (b <= a && b > best) { best = b; s = $0 } } END { print s }'
echo calls:
# Annots.api's calls on that thread just before.
head -n "$line" $log | grep -a "^$th:\(Call\|Ret \)" |
    grep -a -v 'CriticalSection\|SRWLock\|Interlocked\|Fls\|Tls\|LastError\|Heap\|free\|alloc\|memcpy\|memset\|memmove\|memcmp\|strlen\|wcslen\|_lock\|Pointer' |
    sed 's/^[0-9a-f]*://;s/ ret=[0-9a-f]*$//' > /home/acro.calls
tail -n 30 /home/acro.calls | cut -c1-190
# What it asked for and did not get, each function once, the last ones.
echo nothing:
grep -a '^Ret .*retval=00000000$' /home/acro.calls | awk '{ a[$0] = NR } END { for (k in a) print a[k] " " k }' |
    sort -n | tail -n 24 | cut -c1-150
echo functions:
grep -a '^Call ' /home/acro.calls | sed 's/^Call //;s/(.*//' | tail -n 3000 | awk '{ a[$0] = NR } END { for (k in a) print a[k] " " k }' |
    sort -n | cut -d' ' -f2 | tail -n 40 | tr '\n' ' '
echo
echo a-'end'
