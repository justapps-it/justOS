#!/bin/sh
# After AutoCAD's installer (autocadrestart.steps): acad.exe needs mfc140u.dll,
# of Microsoft's Visual C++ runtime, which Wine does not have. The installer
# runs Microsoft's redistributable when the version Wine claims is older than
# its own (zzz-wineinf-vcruntime-version): says whether it did.
cd /home/.wine/drive_c || exit 1
export WINEDEBUG=-all
echo "== Visual C++ runtime"
find . -iname 'mfc140*.dll' | head -n 6
find . -iname '*vc*redist*' | head -n 8
ls users/root/AppData/Local/Temp | grep -a -i '^dd_' | head -n 8
for x in $(find Autodesk/WI -name setup.xml 2>/dev/null | head -n 4); do
    echo "-- $x"
    tr -d '\000' < "$x" | grep -a -i -e redist -e 'Visual C' | head -n 6 | cut -c1-300
done
cd /usr/lib/wine
./wine64 reg query 'HKLM\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64' /v Version
# the installer asks to restart the computer to finish: every program of the
# installation goes away (they take most of the memory), and Wine starts again
echo "== restart"
./wineserver -k
sleep 10
timeout 300 ./wine64 wineboot --restart
sleep 60
grep -e MemTotal -e MemAvailable /proc/meminfo
echo vcredist-checked
