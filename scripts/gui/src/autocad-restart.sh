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
P=$T/Autodesk_AutoCAD_Private_2027_install.log
# The installer has finished when the last package (the one that registers the
# licence) is in and it says so: acad.exe is there long before, and the message
# alone also ends the installation of Autodesk Access at the start. Stalled:
# no package has installed for three quarters of an hour (downloads are slow).
L="$D/users/root/AppData/Local/Autodesk/ODIS"
finished() {
    tr -d '\000' < $T/Autodesk_AutoCAD_Private_2027_install.log 2>/dev/null |
        grep -a -q InstallFinalize && grep -a -q POST_INSTALL_COMPLETE "$L/DDA.log" 2>/dev/null
}
stalled() {
    finished || { [ -f "$A" ] && [ -z "$(find $T -name '*_install.log' -mmin -45)" ]; }
}
list() {
    H=$(ls "$D/Program Files (x86)/Common Files/Autodesk Shared/AdskLicensing"/*/helper/AdskLicensingInstHelper.exe 2>/dev/null | head -n 1)
    [ -n "$H" ] && timeout 90 ./wine64 "$H" list 2>&1 | head -n 1 | cut -c1-200
}
# Restarts the service while it answers 500, but never once the package that
# registers the licence has begun: a restart under it leaves it waiting for ever.
n=0
busy=0
while [ $n -lt 360 ] && [ ! -f $P ] && ! stalled; do
    n=$((n + 1))
    sleep 20
    out=$(list)
    case "$out" in
    *500*)
        [ -f $P ] && break
        echo "at $n the service answers: $out"
        ./wine64 sc stop AdskLicensingService > /dev/null
        sleep 15
        ./wine64 sc start AdskLicensingService > /dev/null
        sleep 30
        echo "after the restart: $(list)"
        ;;
    esac
    # its installer can wait for ever for a helper it started, that holds its pipe
    if ./wine64 tasklist 2>/dev/null | grep -a -q AdskLicensing-ins; then
        busy=$((busy + 1))
        if [ $busy -ge 30 ] || grep -aqs 'analytics session end' $T/AdskLicensing-install.log; then
            echo "at $n ending ADPClientService"
            ./wine64 taskkill /f /im ADPClientService.exe
        fi
    fi
done
echo "restart done at $n, the licence package $([ -f $P ] && echo began || echo did not begin), list: $(list)"
# the end: the installer finished, or stalled, or a package went back, or two
# hours and a half; every ten minutes, where it is
text() { tr -d '\000' < "$1"; }
state() {
    echo "== state at $n: acad $([ -f "$A" ] && echo yes || echo no)"
    f=$(ls -t $T/*.log "$L"/*.log 2>/dev/null | head -n 2)
    echo "$f" | while read l; do echo "-- $l"; text "$l" | tail -n 3 | cut -c1-220; done
    ./wine64 tasklist 2>/dev/null | grep -a -i -e msiexec -e adsk -e install -e adp | cut -c1-60
    [ -f $P ] && { echo "-- the licence package"; text $P | grep -a -e '^Action' -e 'licRegister' -e 'returned' | tail -n 4 | cut -c1-200; }
}
n=0
while [ $n -lt 300 ]; do
    n=$((n + 1))
    sleep 30
    [ $((n % 20)) = 0 ] && state
    stalled && break
    text $T/Autodesk_AutoCAD_Private_2027_install.log 2>/dev/null |
        grep -a -q -i 'returned 1603\|Uninstall.*is successful' && break
done
sleep 60
state
echo "== installer finished: $(finished && echo yes || echo no)"
# what a stalled installation waits for
echo "== processes"
./wine64 tasklist 2>/dev/null | grep -a '\.exe' | awk '{print $1":"$2}' | tr '\n' ' '
echo
./wine64 wmic process get ProcessId,CommandLine 2>&1 | tr -d '\r' | cut -c1-300
for f in Install DDA DLM ProcessManager; do
    echo "== the end of $f.log"
    text "$L/$f.log" | grep -a -v -e SmoothProgress -e 'network speed' -e 'CPU utilization' | tail -n 50 | cut -c1-400
done
for id in $(text "$L/DDA.log" | grep -a SmoothProgressUpdate | tail -n 40 | grep -a -o '{[0-9A-F-]*}' | sort -u); do
    echo "== package $id"
    cat "$L"/Install.log "$L"/DDA.log | tr -d '\000' | grep -a -F "$id" | grep -a -v SmoothProgress | head -n 3 | cut -c1-600
done
echo "list: $(list)"
echo "== licRegister"
text $T/Autodesk_AutoCAD_Private_2027_install.log | grep -a -i -e licRegister -e 'returned 1603' -e 'MainEngineThread' | tail -n 8 | cut -c1-220
echo "== the installer's own errors"
for f in "$L"/*.log; do
    echo "-- $f"
    text "$f" | grep -a -i -e '1603' -e '\[error\]' -e '<error>' -e 'rollback' -e 'roll back' | tail -n 15 | cut -c1-260
done
echo restart-$(echo over)
