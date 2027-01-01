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
        # The WinRT classes it asked for before the "no interface" exception.
        l=$(grep -a -n -m1 'hresult_no_interface' /home/affinity.run | cut -d: -f1)
        th=$(sed -n "${l:-1}p" /home/affinity.run | cut -d: -f1)
        echo "line $l thread $th"
        head -n "${l:-1}" /home/affinity.run | grep -a "^$th:" |
            grep -a 'RoGetActivationFactory\|RoActivateInstance\|fixme:\|err:\|E_NOINTERFACE\|0x80004002\|not implemented\|QueryInterface' |
            sed 's/^[0-9a-f]*://' | cut -c1-200 | tail -n 14
        echo af-missing
        grep -a 'not implemented\|E_NOINTERFACE\|RoGetActivationFactory.*fail\|Failed to find library\|class not registered' /home/affinity.run |
            sed 's/^[0-9a-f]*://' | cut -c1-200 | awk '!seen[$0]++' | tail -n 12
        echo af-logs
        d=/home/.wine/drive_c/users/root/AppData/Roaming/Affinity/Affinity/3.0
        for f in Log.txt cs.log; do
            echo "== $f"
            tr -d '\000\r' < $d/$f | tail -n 8 | cut -c1-200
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
