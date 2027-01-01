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
    WINEDEBUG=err+all,fixme-all timeout 2400 /usr/lib/wine/wine64 ./setup.exe /s '/v/qn /norestart /l*v Z:\home\rsmsi.log' > /home/rs.in 2>&1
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
    WINEDEBUG=err+all,fixme-all,+msgbox,+msi WINE_MONO_TRACE=N:System.Runtime.InteropServices,T:System.Variant,E:all timeout 1500 \
        ./wine64 msiexec /i "$(./winepath -w "$msi")" /qn /norestart /l*v 'Z:\home\rsmsi.log' > /home/rsw.log 2>&1
    echo "rs-msiexec $?"
    echo rs-crash:
    grep -a -m4 'c0000005\|Unhandled\|page fault\|Native stacktrace\|NULL reference' /home/rsw.log | cut -c1-200
    grep -a 'Could not interpret' /home/rsmsi.log | tr -d '\000' | head -n 1 | cut -c1-200
    grep -a -o 'ccw-class [^[]*\|ccw-itf [^[]*' /home/rsw.log | uniq | head -n 12
    grep -a -A3 'ENTER:.*Marshal:StructureToPtr<System.Variant>' /home/rsw.log | grep -a -m1 -o '(\[0[0-9a-f],00[^]]*\]'
    echo "rs-why-'end'" | tr -d "'"
    ;;
say)
    # What InstallShield said in its own log.
    tr -d '\000\r' < /home/rsmsi.log | grep -a -A8 'InstallShield: .*CLR\|Action start .*CaCheckRequirements' | cut -c1-200 | head -n 24
    grep -a 'err:\|Unhandled\|trace:msgbox' /home/rs.in /home/rs.log | grep -a -v 'winediag\|waylanddrv\|udev\|winebth' | cut -c1-220 | head -n 30
    ./wine64 tasklist | grep -i 'robot\|setup\|msiexec'
    ;;
esac
