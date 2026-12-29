#!/bin/sh
# Beside AutoCAD's installer (autocadsvc.steps): once its licensing service is
# installed, stops the installer and starts the service a few times, asking it
# the same thing each time. It answers "[]" or "500 Internal Server Error";
# what Wine says of one start of each kind is printed.
D=/home/.wine/drive_c
T=$D/users/root/AppData/Local/Temp
cd /usr/lib/wine
export WINEDEBUG=-all
n=0
until grep -aqs 'analytics session end' $T/installbuilder_installer*.log; do
    n=$((n + 1)); [ $n -gt 360 ] && break; sleep 10
done
sleep 60
echo "svc waited $n"
./wine64 taskkill /f /im ADPClientService.exe
H=$(ls "$D/Program Files (x86)/Common Files/Autodesk Shared/AdskLicensing"/*/helper/AdskLicensingInstHelper.exe | head -n 1)
echo "installer's own: $(timeout 90 ./wine64 "$H" list 2>&1 | head -n 1 | cut -c1-200)"
good=
bad=
for i in 1 2 3 4 5 6; do
    ./wineserver -k
    ./wineserver -w
    WINEDEBUG=err+all,fixme+all,trace+seh ./wine64 sc start AdskLicensingService > /home/svc$i.log 2>&1 &
    sleep 60
    a=$(timeout 90 ./wine64 "$H" list 2>&1 | head -n 1 | cut -c1-200)
    echo "start $i: $a"
    sleep 5
    case "$a" in
    *500*) bad=${bad:-$i} ;;
    '[]'*) good=${good:-$i} ;;
    esac
done
for k in $good $bad; do
    f=/home/svc$k.log
    echo "== start $k: $([ $k = "$good" ] && echo good || echo bad)"
    grep -a -e 'err:' -e 'fixme:' $f | sed 's/^[0-9a-f]*://; s/[0-9A-F]\{8,\}/N/g' | grep -a -v -e waylanddrv -e WNetGetUniversalName | cut -c1-200 | sort | uniq -c | sort -rn | head -n 30
    echo "-- thrown"
    grep -a -o -e '\.?AV[A-Za-z0-9_@?$]*' $f | sort | uniq -c | sort -rn | head -n 20
    echo "-- faults"
    grep -a -e 'dispatch_exception code' $f | sed 's/^[0-9a-f]*://' | grep -a -o 'code=.*' | sort | uniq -c | sort -rn | head -n 12
done
tr -d '\000' < $D/ProgramData/Autodesk/AdskLicensingService/Log/AdskLicensingService.log | grep -a -i -e '\[E\]' -e '\[W\]' -e 'fail' -e 'exception' | cut -c1-260 | tail -n 30
echo svc-$(echo done)
