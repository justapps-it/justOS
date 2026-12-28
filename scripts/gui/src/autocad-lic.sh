#!/bin/sh
# Beside AutoCAD's installer (autocadlic.steps): what its licensing service's
# installer waits for once it is done, and why the package that registers the
# licence fails. All of it goes to /home/lic.txt, printed at the end.
D=/home/.wine/drive_c
T=$D/users/root/AppData/Local/Temp
O=/home/lic.txt
cd /usr/lib/wine
export WINEDEBUG=-all
tail_of() { echo "== $1"; tr -d '\000' < "$1" | grep -a -v -i -e unpacking -e 'Env. var' | tail -n "$2" | cut -c1-260; }

{
n=0
until grep -aqs 'analytics session end' $T/installbuilder_installer_*.log; do
    n=$((n + 1)); [ $n -gt 360 ] && break; sleep 20
done
sleep 60
echo "== waiting n=$n"
./wine64 tasklist | tr -d '\r' | cut -c1-40
p=$(./wine64 tasklist | grep -a AdskLicensing-ins | tr -s ' ' | cut -d' ' -f2)
if [ "${p:-0}" -gt 0 ]; then
    ./wine64 winedbg --command 'bt all' $p 2>&1 | cut -c1-150 | grep -a -v '^$' | head -n 60
    # a helper it started may still hold the pipe it reads
    ./wine64 taskkill /f /im ADPClientService.exe
    sleep 30
    ./wine64 tasklist | grep -a -i -e licens -e adp
fi
I="$D/Program Files (x86)/Common Files/Autodesk Shared/AdskLicensing"
ls "$I" "$I"/*/helper 2>&1 | head -n 40
H=$(ls "$I"/*/helper/AdskLicensingInstHelper.exe | head -n 1)
echo "== helper before: $H"
timeout 60 ./wine64 "$H" list 2>&1 | head -n 20 | cut -c1-300

P=$T/Autodesk_AutoCAD_Private_2027_install.log
n=0
until tr -d '\000' < $P 2>/dev/null | grep -aq UnpublishProduct; do
    n=$((n + 1)); [ $n -gt 900 ] && break; sleep 2
done
echo "== private n=$n"
tr -d '\000' < $P | sed -n '26,33p;70p;92,99p' | cut -c1-900
echo "== helper after"
timeout 60 ./wine64 "$H" list 2>&1 | head -n 20 | cut -c1-300
./wine64 tasklist | tr -d '\r' | grep -a -i -e licens -e adp -e msiexec
find $D/ProgramData/Autodesk $D/users $D/windows/Temp -type f \( -iname '*licens*.log' -o -iname '*licens*.txt' -o -ipath '*licensing*log*' \) 2>/dev/null | while read -r f; do tail_of "$f" 40; done
tail_of $T/AdskLicensing-install.log 40
} > $O 2>&1
grep -a -v '^$' $O | tail -n 700
echo lic-$(echo done)
