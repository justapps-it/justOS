#!/bin/sh
# Beside AutoCAD's installer (autocadbucket.steps): at the first "500" of its
# licensing service, prints that start's part of the service's log and its
# files, restarts the service once and prints the same for the second start.
D=/home/.wine/drive_c
S="$D/ProgramData/Autodesk/AdskLicensingService"
L="$S/Log/AdskLicensingService.log"
cd /usr/lib/wine
export WINEDEBUG=-all
list() {
    H=$(ls "$D/Program Files (x86)/Common Files/Autodesk Shared/AdskLicensing"/*/helper/AdskLicensingInstHelper.exe 2>/dev/null | head -n 1)
    [ -n "$H" ] && timeout 90 ./wine64 "$H" list 2>&1 | head -n 1 | cut -c1-200
}
n=0
out=
while [ $n -lt 400 ]; do
    n=$((n + 1))
    sleep 10
    out=$(list)
    case "$out" in
    *500*|'['*) break ;;
    esac
done
echo "at $n the first start answers: $out"
files() { ( cd "$S" && ls -laR . | head -n 60 ); }
text() { tr -d '\000' < "$L" | cut -c1-260; }
echo "== files at the first start"
files
echo "== log of the first start"
text | head -n 160
total=$(text | wc -l)
./wine64 sc stop AdskLicensingService > /dev/null
sleep 20
./wine64 sc start AdskLicensingService > /dev/null
sleep 45
echo "the second start answers: $(list)"
echo "== files at the second start"
files
echo "== log of the second start"
text | tail -n +$((total + 1)) | head -n 120
echo "== the installer on the service's files"
cat $D/users/root/AppData/Local/Temp/installbuilder_installer*.log $D/users/root/AppData/Local/Temp/AdskLicensing-install.log 2>/dev/null |
    tr -d '\000' | grep -a -i -e '\.sds' -e 'AdskLicensingService\.data' -e 'ProgramData.*AdskLicensingService' -e 'sc\.exe' -e 'sc start' -e 'sc stop' -e 'net start' |
    tail -n 40 | cut -c1-300
# Is the first start's failure only a start with no database? Without the
# installer: put the database aside and start the service, with Wine's trace.
./wine64 sc stop AdskLicensingService > /dev/null
sleep 20
./wineserver -k
./wineserver -w
mv "$S/AdskLicensingService.sds" "$S/sds.kept"
mv "$S/AdskLicensingService.data" "$S/data.kept"
WINEDEBUG=-all,trace+file,trace+virtual ./wine64 sc start AdskLicensingService > /home/svc.log 2>&1 &
sleep 120
echo "with no database the service answers: $(list)"
text | tail -n 6
echo "== the database in Wine's trace"
grep -a '\.sds' /home/svc.log | head -n 30 | cut -c1-250
t=$(grep -a -m1 '\.sds' /home/svc.log | cut -d: -f1)
echo "== the thread that opens it first"
grep -a "^$t:" /home/svc.log | grep -a -A60 -m1 '\.sds' | cut -c1-200
./wineserver -k
./wineserver -w
WINEDEBUG=-all ./wine64 sc start AdskLicensingService > /dev/null
sleep 45
echo "and after one more restart: $(list)"
echo bucket-$(echo over)
