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
    WINEDEBUG=err+all,fixme-all WINE_MONO_TRACE=E:all timeout 2400 /usr/lib/wine/wine64 ./setup.exe /s '/v/qn /norestart /l*v Z:\home\rsmsi.log' > /home/rs.in 2>&1
    echo "rs-'installed' $?" | tr -d "'"
    ;;
open)
    exe=$(find /home/.wine/drive_c/Program* -iname RobotStudio.exe | head -n 1)
    echo "rs-exe $exe"
    WINEDEBUG=err+all,fixme-all,warn+combase,+msgbox ./wine64 start /unix "$exe" > /home/rs.log 2>&1 &
    ;;
probe)
    # The registry paths InstallShield's managed helper names (its text sits
    # in the .msi), and what Wine's registry has there.
    msi=$(find /home/rs -name 'ABB RobotStudio*.msi' | head -n 1)
    echo rs-names:
    tr -d '\000' < "$msi" | tr -c '[:print:]' '\n' |
        grep -a -i 'SOFTWARE\\Microsoft\\\(NET\|\.NET\|PowerShell\)\|PowerShellVersion\|PowerShellEngine\|NetFrameworkVersion\|System\.Management\.Automation' |
        cut -c1-180 | awk '!seen[$0]++' | head -n 16
    for k in 'NET Framework Setup\NDP\v4\Full' 'PowerShell\3\PowerShellEngine' 'PowerShell\1\PowerShellEngine'; do
        for view in 32 64; do
            echo "== $view $k"
            ./wine64 reg query "HKLM\\Software\\Microsoft\\$k" /reg:$view 2>/dev/null | head -n 10
        done
    done
    echo "rs-probe-'end'" | tr -d "'"
    ;;
say)
    # What InstallShield said in its own log.
    tr -d '\000\r' < /home/rsmsi.log | grep -a -A14 'InstallShield: Exception' | cut -c1-200 | head -n 16
    grep -a -A10 'EXCEPTION handling: System.ArgumentNullException' /home/rs.in | cut -c1-200 | head -n 14
    grep -a 'err:\|Unhandled\|trace:msgbox' /home/rs.in /home/rs.log | grep -a -v 'winediag\|waylanddrv\|udev\|winebth' | cut -c1-220 | head -n 30
    ./wine64 tasklist | grep -i 'robot\|setup\|msiexec'
    ;;
esac
