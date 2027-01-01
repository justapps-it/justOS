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
        line=$(grep -a -n -m1 'CorExitProcess\|NtTerminateProcess\|RtlExitUserProcess' /home/affinity.run)
        echo "$line" | cut -c1-200
        tid=$(echo "$line" | sed 's/^[0-9]*://;s/:.*//')
        head -n "${line%%:*}" /home/affinity.run | grep -a "^$tid:" |
            grep -a -v 'unwind\|RtlVirtualUnwind\|: *r[a-z0-9]*=' | cut -c1-200 | tail -n 22
        echo af-crash
        # The exceptions of the thread that asked to exit, and its last words.
        th=$(grep -a -m1 'CorExitProcess' /home/affinity.run | cut -d: -f1)
        head -n "${line%%:*}" /home/affinity.run | grep -a "^$th:" |
            grep -a 'dispatch_exception code=\|\.?A[VU]\|Unhandled\|:err:\|:fixme:' |
            grep -a -v '406d1388\|4001000[6a]\|waylanddrv' | sed 's/^[0-9a-f]*://' | cut -c1-200 | uniq | tail -n 16
        echo af-types
        grep -a -o '\.?A[VU][A-Za-z0-9_@?$]*' /home/affinity.run | awk '!seen[$0]++' | head -n 8
        echo af-logs
        find /home/.wine/drive_c/users/root/.affinity /home/.wine/drive_c/users/root/AppData/Roaming/Affinity -type f \( -iname '*log*' -o -iname '*.dmp' \) | head -n 6
        for f in $(find /home/.wine/drive_c/users/root/.affinity /home/.wine/drive_c/users/root/AppData -type f -iname 'Log.txt' -ipath '*affinity*'); do
            tr -d '\000\r' < "$f" | grep -a -i 'error\|exception\|fail\|warn' | tail -n 8 | cut -c1-200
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
./wineserver -k
sleep 3
export WINEDEBUG=err+all,fixme+all,warn+combase
[ "$1" = fl ] && export WINEDEBUG=err+all,fixme+all,+loaddll,+module
if [ "$1" = affinity ]; then
    export WINEDEBUG=err+all,fixme+all,warn+all,+msgbox,+mscoree,+process,+seh,+combase
    export WINE_MONO_TRACE=E:all
fi
{ ./wine64 "$exe"; echo "ended $?"; } >"/home/$1.run" 2>&1 &
