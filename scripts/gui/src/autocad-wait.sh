#!/bin/sh
# Waits for AutoCAD's installation to end: acad.exe there and no package log
# written for ten minutes. Says if the licensing service's installer had to be
# freed from a helper still holding its pipe, as autocad-lic.sh does.
D=/home/.wine/drive_c
T=$D/users/root/AppData/Local/Temp
A="$D/Program Files/Autodesk/AutoCAD 2027/acad.exe"
cd /usr/lib/wine
export WINEDEBUG=-all
n=0
adp=0
while [ $n -lt 480 ]; do
    n=$((n + 1))
    sleep 30
    if ./wine64 tasklist | grep -a -q AdskLicensing-ins &&
       grep -aqs 'analytics session end' $T/installbuilder_installer*.log; then
        adp=$((adp + 1))
        [ $adp = 20 ] && { ./wine64 taskkill /f /im ADPClientService.exe; echo KILLED-ADP; }
    fi
    [ -f "$A" ] && [ -z "$(find $T -name '*_install.log' -mmin -10)" ] && break
done
echo "install-$(echo waited) $n acad $([ -f "$A" ] && echo yes || echo no) adp $adp"
tail -n 4 $T/*Private*_install.log | tr -d '\000' | cut -c1-200
