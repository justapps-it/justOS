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

keep_pit() { [ -f $D/acad.pit ] || cp "$(find $T -iname AutoCADConfig.pit 2>/dev/null | head -n 1)" $D/acad.pit 2>/dev/null; }

{
n=0
until grep -aqs 'analytics session end' $T/installbuilder_installer*.log; do
    n=$((n + 1)); [ $n -gt 360 ] && break; keep_pit; sleep 20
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
until tr -d '\000' < $P 2>/dev/null | grep -aq licRegister; do
    n=$((n + 1)); [ $n -gt 3000 ] && break; keep_pit; sleep 1
    # the installer closed (or gave up) before
    [ $((n % 60)) = 0 ] && ! ./wine64 tasklist | grep -a -q '^Installer.exe' && break
done
sleep 20
echo "== private n=$n"
echo "== what runs, and what was last written"
./wine64 tasklist | tr -d '\r' | cut -c1-40
find $T $D/ProgramData/Autodesk -name '*.log' -mmin -15 2>/dev/null | head -n 20
ls -t $T/*_install.log | head -n 1 | while read l; do tail_of "$l" 15; done
echo "== the last of the custom action trace"
tail -n 40 /home/cust.txt | cut -c1-300
tr -d '\000' < $P | grep -a -n -i -A12 licRegister | cut -c1-600
echo "== the last packages"
ls -t $T/*_install.log | head -n 6
for l in $(ls -t $T/*_install.log | head -n 3); do tail_of $l 6; done
echo "== traces of the custom action"
wc -l /home/cust.txt
grep -a -n -e 'InstHelper' /home/cust.txt | cut -c1-900 | head -n 40
echo "-- its failures"
grep -a -n -i -e 'licRegister' -e 'err:' -e 'exit_code' -e 'exit code' -e 'ExitProcess' -e 'e06d7363' /home/cust.txt | cut -c1-400 | head -n 150
f=$(grep -a -n -m1 'Calling function L"licRegister"' /home/cust.txt | cut -d: -f1)
echo "-- the action itself, from ${f:-nowhere}"
[ -n "$f" ] && sed -n "$f,\$p" /home/cust.txt | grep -a -v -e waylanddrv -e msiobj -e 'info\[' -e 'dispatch_exception  *r' | cut -c1-700 | head -n 250
echo "== the registration by hand"
ls -l $D/acad.pit
WINEDEBUG=err+all,fixme+all,trace+seh,trace+winhttp timeout 200 ./wine64 "$H" register --pk 001S1 --pv 2027.0.0.F --cf 'C:\acad.pit' --el US > /home/reg.txt 2>&1
echo "register ended $?"
grep -a -v -e waylanddrv -e 'info\[' -e 'dispatch_exception r' /home/reg.txt | cut -c1-300 | tail -n 90
tr -d '\000' < $D/ProgramData/Autodesk/AdskLicensingService/Log/AdskLicensingService.log | grep -a -v -e 'bucket not found' -e ENCODED | tail -n 30 | cut -c1-300
echo "== helper after"
timeout 60 ./wine64 "$H" list 2>&1 | head -n 20 | cut -c1-300
timeout 60 ./wine64 "$H" register --help 2>&1 | head -n 40 | cut -c1-200
./wine64 tasklist | tr -d '\r' | grep -a -i -e licens -e adp -e msiexec
echo "== service"
tr -d '\000' < $D/ProgramData/Autodesk/AdskLicensingService/Log/AdskLicensingService.log | grep -a -v 'bucket not found' | tail -n 60 | cut -c1-260
echo "== the licensing service's errors"
L="$D/ProgramData/Autodesk/AdskLicensingService/Log/AdskLicensingService.log"
tr -d '\000' < "$L" | grep -a -v -e 'bucket not found' -e 'GetFeatures' |
    grep -a -i -B2 -e '\[E\]' -e '\[W\]' -e ' 500' -e 'fail' -e 'exception' | cut -c1-280 | tail -n 80
timeout 60 ./wine64 "$H" list 2>&1 | head -n 5 | cut -c1-300
echo "== and what it said then"
tr -d '\000' < "$L" | grep -a -v -e 'bucket not found' -e 'GetFeatures' | tail -n 30 | cut -c1-280
echo "== the agent's logs"
for f in $(find $D/users $D/ProgramData -iname '*agent*.log' -newer $T 2>/dev/null; find $D/users $D/ProgramData -path '*Licensing*' -iname '*.log' ! -name AdskLicensingService.log 2>/dev/null) ; do echo "-- $f"; tr -d '\000' < "$f" | cut -c1-280 | tail -n 40; done
echo "== the agent on its own"
A=$(ls "$I"/*/AdskLicensingAgent/AdskLicensingAgent.exe | head -n 1)
WINEDEBUG=err+all,warn+seh,trace+seh timeout 60 ./wine64 "$A" -i securesite-test > /home/agent.log 2>&1
echo "agent ended $?"
grep -a -i -e 'err:' -e 'unhandled' -e 'code=c' -e 'e06d7363' /home/agent.log | cut -c1-200 | sort | uniq -c | sort -rn | head -n 30
tail -n 20 /home/agent.log | cut -c1-200
echo "== the first action that failed, in every log"
for f in $(ls -tr $T/*.log 2>/dev/null); do
    n=$(tr -d '\000' < $f | grep -a -n -m1 'return value 3\|Error 1603\|error 1603' | cut -d: -f1)
    [ -n "$n" ] && { echo "-- $f"; tr -d '\000' < $f | sed -n "$((n > 25 ? n - 25 : 1)),$((n + 3))p" | cut -c1-280; }
done | head -n 150
echo "== the packages"
find $T/odis_download_dest -maxdepth 5 \( -iname '*private*' -o -iname '*.pit' \) | head -n 40
echo "== the installer's own errors"
for f in $(find $D/users/root/AppData/Local/Autodesk/ODIS $T -maxdepth 1 -iname '*.log' ! -name '*_install.log' 2>/dev/null); do
    n=$(tr -d '\000' < "$f" | grep -a -c -i -e '1603' -e '\[error\]' -e '<error>')
    [ "$n" -gt 0 ] && { echo "-- $f $n"; tr -d '\000' < "$f" | grep -a -i -B3 -e '1603' -e '\[error\]' -e '<error>' | cut -c1-280 | head -n 60; }
done
} > $O 2>&1
grep -a -v '^$' $O | tail -n 800
echo lic-$(echo done)
