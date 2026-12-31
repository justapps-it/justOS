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
    WINEDEBUG=err+all,warn+all,fixme+all,+seh,+loaddll,-heap,-font,-ver,-reg,-ntdll,-file,-sync,-msg,-win,-module timeout 1500 /usr/lib/wine/wine64 msiexec /i "$(basename "$msi")" /qn > /home/rsw.log 2>&1
    t=$(grep -a 'caused an exception' /home/rsw.log | head -n 1 | cut -d: -f1)
    echo "rs-why-thread $t"
    grep -a "^$t:" /home/rsw.log | sed '/code=c0000005/q' | grep -a -v 'THREAD_' | cut -c1-220 | tail -n 40
    grep -a 'loaddll.*msi[0-9A-F]*[.]tmp' /home/rsw.log | cut -c1-200 | head -n 6
    ;;
say)
    grep -a 'err:\|Unhandled\|trace:msgbox' /home/rs.in /home/rs.log | grep -a -v 'winediag\|waylanddrv\|udev\|winebth' | cut -c1-220 | head -n 30
    ./wine64 tasklist | grep -i 'robot\|setup\|msiexec'
    ;;
esac
