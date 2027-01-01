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
    # The requirements check alone, with the installer's own log.
    ./wineserver -k
    sleep 3
    msi=$(find /home/rs -name 'ABB RobotStudio*.msi' | head -n 1)
    echo "rs-msi $msi"
    WINEDEBUG=err+all,fixme-all,+msgbox,+msi WINE_MONO_TRACE=E:all timeout 1500 \
        ./wine64 msiexec /i "$(./winepath -w "$msi")" /qn /norestart /l*v 'Z:\home\rsmsi.log' > /home/rsw.log 2>&1
    echo "rs-msiexec $?"
    echo rs-crash:
    grep -a -m4 'c0000005\|Unhandled\|page fault\|Native stacktrace\|NULL reference' /home/rsw.log | cut -c1-200
    echo rs-exceptions:
    grep -a 'EXCEPTION handling\|trace:msgbox' /home/rsw.log | sed 's/^\[[^]]*\] //' | cut -c1-220 | awk '!seen[$0]++' | tail -n 8
    echo rs-msilog:
    # What the check said and did, from Wine's msi trace.
    wc -c /home/rsw.log /home/rsmsi.log
    line=$(grep -a -n -m1 'CaCheckRequirements.*returned' /home/rsw.log)
    echo "$line" | cut -c1-200
    head -n "${line%%:*}" /home/rsw.log |
        grep -a 'MSI_ProcessMessage\|ProcessMessage.*L"\|HANDLE_CustomType\|ACTION_CallDllFunction\|custom_action\|MsiSetProperty.*\(Require\|Error\|ERR\)\|err:' |
        grep -a -i -B4 -A2 'requirement\|error\|err:\|fail' | sed 's/^[0-9a-f]*://' | cut -c1-220 | tail -n 30
    echo "rs-why-'end'" | tr -d "'"
    ;;
say)
    grep -a 'err:\|Unhandled\|trace:msgbox' /home/rs.in /home/rs.log | grep -a -v 'winediag\|waylanddrv\|udev\|winebth' | cut -c1-220 | head -n 30
    ./wine64 tasklist | grep -i 'robot\|setup\|msiexec'
    ;;
esac
