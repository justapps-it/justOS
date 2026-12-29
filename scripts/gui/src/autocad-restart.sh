#!/bin/sh
# Beside AutoCAD's installer (autocadrestart.steps): its licensing service, as
# the installer starts it, answers "500 Internal Server Error" (bucket not
# found), and after a restart "[]" (autocad-svc.sh). Restarts it as soon as it
# is installed, long before the licence is registered, and waits for the end.
D=/home/.wine/drive_c
T=$D/users/root/AppData/Local/Temp
A="$D/Program Files/Autodesk/AutoCAD 2027/acad.exe"
cd /usr/lib/wine
export WINEDEBUG=-all
n=0
until grep -aqs 'analytics session end' $T/AdskLicensing-install.log; do
    n=$((n + 1)); [ $n -gt 720 ] && break; sleep 5
done
sleep 30
H=$(ls "$D/Program Files (x86)/Common Files/Autodesk Shared/AdskLicensing"/*/helper/AdskLicensingInstHelper.exe | head -n 1)
list() { timeout 90 ./wine64 "$H" list 2>&1 | head -n 1 | cut -c1-200; }
echo "restart waited $n, list before: $(list)"
# its installer waits for a helper it started, that holds its pipe
./wine64 tasklist | grep -a -q AdskLicensing-ins && ./wine64 taskkill /f /im ADPClientService.exe
sleep 15
./wine64 sc stop AdskLicensingService > /dev/null
sleep 15
./wine64 sc start AdskLicensingService > /dev/null
sleep 30
echo "restart done, list after: $(list)"
# the end: acad.exe there and nothing written for ten minutes, or a package
# that went back
n=0
while [ $n -lt 480 ]; do
    n=$((n + 1))
    sleep 30
    [ -f "$A" ] && [ -z "$(find $T -name '*_install.log' -mmin -10)" ] && break
    tr -d '\000' < $T/Autodesk_AutoCAD_Private_2027_install.log 2>/dev/null |
        grep -a -q -i 'returned 1603\|Uninstall.*is successful' && break
done
sleep 120
echo "end n=$n acad $([ -f "$A" ] && echo yes || echo no), list: $(list)"
tr -d '\000' < $T/Autodesk_AutoCAD_Private_2027_install.log 2>/dev/null | grep -a -i -e licRegister -e 'returned 1603' | tail -n 6 | cut -c1-200
ls -t $T/*_install.log | head -n 4 | while read l; do echo "== $l"; tr -d '\000' < "$l" | tail -n 3 | cut -c1-200; done
echo restart-$(echo over)
