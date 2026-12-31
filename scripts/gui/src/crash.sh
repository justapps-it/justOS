#!/bin/sh
# crash.sh EXE: runs the Windows program EXE with exceptions and loads traced,
# and says which exception sent it to the debugger and in which module.
cd /usr/lib/wine || exit 1
# justOS turns winedbg off (winelook.py): on again here, for its backtrace.
export WINEDLLOVERRIDES=winedbg.exe=b
./wineserver -k
sleep 3
# The crash is printed with its backtrace, not shown in a dialog.
./wine64 reg add 'HKCU\Software\Wine\WineDbg' /v ShowCrashDialog /t REG_DWORD /d 0 /f >/dev/null 2>&1
# RELAY_FROM=a.dll;b.dll with CRASH_DEBUG=+relay: only the calls those make.
[ -n "${RELAY_FROM:-}" ] && ./wine64 reg add 'HKCU\Software\Wine\Debug' /v RelayFromInclude /d "$RELAY_FROM" /f >/dev/null 2>&1
WINEDEBUG=err+all,+seh,+loaddll,${CRASH_DEBUG:-+combase,+ole,+module} ./wine64 "$1" > /home/crash.log 2>&1 &
sleep 200
n=$(grep -a -n -m1 'start_debugger' /home/crash.log | cut -d: -f1)
echo "debugger asked at line ${n:-never} of $(wc -l < /home/crash.log)"
head -n "${n:-999999999}" /home/crash.log > /home/crash.head
grep -a 'dispatch_exception code=' /home/crash.head | grep -a -v 'e06d7363\|406d1388\|40010006' | tail -n 6 | cut -c1-200
last=$(grep -a 'dispatch_exception code=' /home/crash.head | grep -a -v 'e06d7363\|406d1388\|40010006' | tail -n 1)
addr=$(printf '%s' "$last" | sed -n 's/.*addr=\([0-9A-F]*\).*/\1/p')
grep -a 'loaddll:.*Loaded L' /home/crash.log | sed -n 's/.*Loaded L"\(.*\)" at \([0-9A-Fa-f]*\): \([a-z]*\).*/\2 \3 \1/p' > /home/crash.mods
echo "== modules around $addr"
(cat /home/crash.mods; echo "$addr ===CRASH===") | awk '{ $1 = toupper($1); print }' | sort | grep -a -B2 -A1 '===CRASH' | cut -c1-200
m=$(grep -a -n 'dispatch_exception code=c0000005' /home/crash.head | tail -n 1 | cut -d: -f1)
if [ -n "$m" ]; then
    tid=$(sed -n "${m}p" /home/crash.head | cut -d: -f1)
    echo "== what thread $tid said before"
    head -n "$m" /home/crash.head | grep -a "^$tid:" | grep -a -v 'loaddll\|:seh:\|RtlReleaseSRW' | tail -n 45 | cut -c1-200
    echo "== the exception"
    sed -n "$m,$((m + 12))p" /home/crash.head | cut -c1-200
fi
echo "== functions not found, and the debugger's own backtrace"
grep -a 'warn:wgl\|warn:opengl\|err:wgl\|err:opengl\|Proc(.*not found' /home/crash.head | sed 's/^[0-9a-f]*://' | sort | uniq -c | sort -rn | head -n 15 | cut -c1-220
grep -a -A24 '^Backtrace:' /home/crash.log | head -n 30 | cut -c1-200
# WINEDBG_TOO=1: once more under winedbg, for the call stack of the crash.
if [ -n "${WINEDBG_TOO:-}" ]; then
    ./wineserver -k
    sleep 3
    printf 'set $BreakOnFirstChance = 0\ncont\nbt\ninfo share\nquit\n' > /home/dbg.cmds
    WINEDEBUG=-all timeout 250 ./wine64 winedbg --file 'Z:\home\dbg.cmds' "$1" > /home/dbg.log 2>&1
    echo '== under winedbg'
    grep -a -A24 'Backtrace\|Unhandled' /home/dbg.log | head -n 30 | cut -c1-220
    echo '== modules'
    grep -a '^ *\(PE\|ELF\)\|^[0-9a-fA-F]*-[0-9a-fA-F]*\|^ *\\-PE' /home/dbg.log | cut -c1-120 | head -n 220
    ./wineserver -k
fi
echo "== still running?"
./wine64 tasklist 2>/dev/null | grep -a -i "$(basename "$(echo "$1" | tr '\\' '/')" | cut -c1-12)\|OfficeC2R\|setup" | cut -c1-120
if [ -z "$m" ]; then
    echo '== the last lines'
    grep -a -v 'loaddll\|:seh:\|RtlReleaseSRW' /home/crash.log | tail -n 30 | cut -c1-200
fi
echo crash-done
