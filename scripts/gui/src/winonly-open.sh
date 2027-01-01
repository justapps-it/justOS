#!/bin/sh
# winonly-open.sh fl|affinity: opens what winonly.steps installed, and keeps
# what it says in /home/NAME.run; winonly-open.sh say NAME shows the errors,
# the exit and whether it still runs.
cd /usr/lib/wine || exit 1
if [ "$1" = say ]; then
    grep -a 'err:\|Unhandled\|unimplemented\|ended ' "/home/$2.run" |
        grep -a -v 'winediag\|waylanddrv\|udev\|winebth' | cut -c1-220 | head -n 16
    if [ "$2" = affinity ]; then
        grep -a 'EXCEPTION handling\|trace:msgbox' /home/affinity.run | sed 's/^\[[0-9a-f:]*\] //' | cut -c1-220 | sort | uniq -c | sort -rn | head -n 12
        # Who asked to exit: the thread's last words before it did.
        echo af-exit
        line=$(grep -a -n -m1 'CorExitProcess' /home/affinity.run)
        th=$(echo "$line" | cut -d: -f2)
        head -n "${line%%:*}" /home/affinity.run | grep -a "^$th:" > /home/af.main
        wc -l < /home/af.main
        # What the thread did last, each kind of line once.
        grep -a -v 'trace:seh\|unwind\|GetProcedureAddress\|_QueryInterface\|_AddRef\|_Release\|:rpc:' /home/af.main |
            sed 's/^[0-9a-f]*://' | awk '{k=$1 $2; if (k!=p) print; p=k}' | cut -c1-190 | tail -n 34
        echo af-faults
        grep -a 'dispatch_exception code=' /home/affinity.run | grep -a -v '406d1388\|4001000[6a]\|=e0434352' |
            sed 's/^[0-9a-f]*:trace:seh://' | cut -c1-200 | awk '!seen[$0]++' | tail -n 8
        # What the program's own start did last, and who left.
        # What the thread that ends it with a failure did and wrote before.
        echo af-quit
        line=$(grep -a -n -m1 ':Call msvcrt.exit(00000001)' /home/affinity.run | cut -d: -f1)
        th=$(sed -n "${line}p" /home/affinity.run | cut -d: -f1)
        echo "thread $th"
        head -n "${line:-0}" /home/affinity.run > /home/quit.txt
        echo -- threw, any thread:
        grep -a 'EXCEPTION handling\|Unhandled' /home/quit.txt | grep -a -v 'Pkcs12\|private key' |
            sed 's/^\[[^]]*\] *//' | uniq | tail -n 6 | cut -c1-260
        echo -- reports:
        d=/home/.wine/drive_c/users/root/.affinity/Affinity/3.0
        find $d -newer /home/open.sh -type f | grep -a -i 'crash\|report\|log' | head -n 8
        for f in $(find $d/CrashReports -newer /home/open.sh -type f | head -n 12); do
            grep -a -o '"\(message\|classifiers\|error.message\|stack\)"[^]}]\{0,300\}\|[A-Za-z.]*Exception[:"][^"\\]\{0,200\}' $f | head -n 6
        done | awk '!s[$0]++' | head -n 14 | cut -c1-300
        echo af-logs
        d=/home/.wine/drive_c/users/root/.affinity/Affinity/3.0
        for f in Log.txt cs.log; do
            echo "== $f"
            tr -d '\000\r' < $d/$f | grep -a -v '^[[:space:]]' | tail -n 10 | cut -c1-200
        done
    fi
    if [ "$2" = fl ]; then
        # the thread the others wait for: its last libraries and DllMain calls
        w=$(grep -a -m1 -o 'blocked by [0-9a-f]*' /home/fl.run | cut -d' ' -f3)
        echo "waited for: $w"
        grep -a "^$w:" /home/fl.run | grep -a -v 'GetProcAddress\|get_load_order\|find_\|search' | cut -c1-200 | tail -n 40
    fi
    ./wine64 tasklist 2>/dev/null | grep -a -i 'affinity\|FL64\|FL\.exe'
    exit 0
fi
case $1 in
fl) exe=$(find '/home/.wine/drive_c/Program Files/Image-Line' -name FL64.exe | head -n 1) ;;
affinity) exe=$(find '/home/.wine/drive_c/Program Files/WindowsApps' -name Affinity.exe | head -n 1) ;;
esac
echo "$1 is $exe"
# Only the calls that end a process, to see who makes one quit.
[ "$1" = affinity ] && ./wine64 reg add 'HKCU\Software\Wine\Debug' /v RelayInclude /f \
    /d 'ucrtbase.exit;ucrtbase._exit;ucrtbase.abort;ucrtbase.terminate;msvcrt.exit;msvcrt._exit;kernel32.ExitProcess;kernel32.TerminateProcess;mscoree.CorExitProcess;msvcrt.fputs;msvcrt.fwrite;msvcrt.fprintf;msvcrt.vfprintf;msvcrt.__stdio_common_vfprintf;kernel32.WriteFile;kernel32.WriteConsoleW' >/dev/null 2>&1
./wineserver -k
sleep 3
export WINEDEBUG=err+all,fixme+all,warn+combase
[ "$1" = fl ] && export WINEDEBUG=err+all,fixme+all,+loaddll,+module
if [ "$1" = affinity ]; then
    export WINEDEBUG=err+all,fixme+all,+msgbox,+mscoree,+loaddll,+relay,+seh
    export WINE_MONO_TRACE=E:all
fi
{ ./wine64 "$exe"; echo "ended $?"; } >"/home/$1.run" 2>&1 &
