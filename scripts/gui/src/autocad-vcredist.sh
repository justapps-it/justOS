#!/bin/sh
# After AutoCAD's installer (autocadrestart.steps): acad.exe needs mfc140u.dll,
# of Microsoft's Visual C++ runtime, which Wine does not have. Says what the
# installer did about it, and installs Microsoft's own redistributable.
cd /home/.wine/drive_c || exit 1
export WINEDEBUG=-all
echo "== Visual C++ runtime before"
find . -iname 'mfc140*.dll' | head -n 6
find . -iname '*vc*redist*' | head -n 8
ls users/root/AppData/Local/Temp | grep -a -i '^dd_' | head -n 8
for x in $(find Autodesk/WI -name setup.xml 2>/dev/null | head -n 4); do
    echo "-- $x"
    tr -d '\000' < "$x" | grep -a -i -e redist -e 'Visual C' | head -n 6 | cut -c1-300
done
# when does AutoCAD's installer think it has nothing to do?
for x in $(find Autodesk/WI -name 'pkg.vcredist*.xml' 2>/dev/null | head -n 2); do
    echo "-- $x"
    tr -d '\000\r' < "$x" | head -c 2500
    echo
done
cd /usr/lib/wine
./wine64 /home/vc_redist.exe /install /quiet /norestart
echo vcredist-exit $?
find /home/.wine/drive_c/windows/system32 -iname 'mfc140*.dll' | head -n 4
