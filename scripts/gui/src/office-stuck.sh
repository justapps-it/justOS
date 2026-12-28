#!/bin/sh
# Office's installer (office24.steps) when it is still there after its files
# stopped growing: what its service waits for.
cd /usr/lib/wine
export WINEDEBUG=-all
./wine64 tasklist | tr -d '\r' | grep -a -i office
if ./wine64 tasklist | grep -a -q OfficeC2RClient; then
    for p in $(./wine64 tasklist | grep -a OfficeClickToRun | tr -s ' ' | cut -d' ' -f2); do
        echo "== threads of $p"
        timeout 240 ./wine64 winedbg --command 'bt all' $p 2>&1 | cut -c1-110 | grep -a -E '^Backtracing|^(=>)?[0-9]+ ' | awk '/^Backtracing/ { n = 0 } n++ < 9' | head -n 260
    done
    echo "== its log"
    f=$(ls -t /home/.wine/drive_c/windows/Temp/*.log /home/.wine/drive_c/users/root/AppData/Local/Temp/*.log 2>/dev/null | head -n 4)
    for l in $f; do echo "-- $l"; tr -d '\000' < "$l" | tail -n 25 | cut -c1-300; done
fi
echo stuck-$(echo done)
