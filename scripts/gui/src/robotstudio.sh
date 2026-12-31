#!/bin/sh
# ABB RobotStudio from its unpacked zip in /home/rs: install, open, say what
# went wrong. For "gui-test" only.
cd /usr/lib/wine || exit 1
export WINE_MSI_KEEP_UNPATCHED=1
case $1 in
install)
    ./wineserver -k
    sleep 3
    setup=$(find /home/rs -iname setup.exe | head -n 1)
    echo "rs-setup $setup"
    ls "$(dirname "$setup")" | head -n 30
    cd "$(dirname "$setup")" || exit 1
    WINEDEBUG=err+all,fixme-all timeout 2400 /usr/lib/wine/wine64 ./setup.exe /s '/v/qn /norestart' > /home/rs.in 2>&1
    echo "rs-'installed' $?" | tr -d "'"
    ;;
open)
    exe=$(find /home/.wine/drive_c/Program* -iname RobotStudio.exe | head -n 1)
    echo "rs-exe $exe"
    WINEDEBUG=err+all,fixme-all,warn+combase,+msgbox ./wine64 start /unix "$exe" > /home/rs.log 2>&1 &
    ;;
why)
    # The package's check of the requirements crashes: what it did last.
    ./wineserver -k
    sleep 3
    msi=$(find /home/rs -iname '*robotstudio*.msi' | head -n 1)
    echo "rs-msi $msi"
    cd "$(dirname "$msi")" || exit 1
    export WINE_MONO_TRACE=N:System.Management,N:System.Runtime.InteropServices,E:all
    WINEDEBUG=err+all,fixme+all,+seh timeout 1500 /usr/lib/wine/wine64 msiexec /i "$(basename "$msi")" /qn > /home/rsw.log 2>&1
    echo rs-why-done | tr a-z a-z
    grep -a -c 'ENTER:\|LEAVE:' /home/rsw.log
    grep -a 'ENTER:.*native-to-managed.*CreateInstance' /home/rsw.log | cut -c1-200 | head -n 2
    grep -a -m2 'ENTER:.*native-to-managed.*CreateInstance' /home/rsw.log | cut -c201-1400
    grep -a 'ENTER:.*native-to-managed' /home/rsw.log | sed 's/^\[[^]]*\] *//' | cut -c1-150 | tail -n 8
    echo "rs-why-'end'" | tr -d "'"
    ;;
say)
    grep -a 'err:\|Unhandled\|trace:msgbox' /home/rs.in /home/rs.log | grep -a -v 'winediag\|waylanddrv\|udev\|winebth' | cut -c1-220 | head -n 30
    ./wine64 tasklist | grep -i 'robot\|setup\|msiexec'
    ;;
esac
