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
echo bucket-$(echo over)
