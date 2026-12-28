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
    for l in $f; do echo "-- $l"; tr -d '\000' < "$l" | grep -a -v UpdateScenarioProgress | tail -n 12 | cut -c1-300; done
    # A download asked again and again says why in what it sends with the request.
    for l in $f; do
        tr -d '\000' < "$l" | grep -a 'MakeConfigServiceRequest' | tail -n 2 | cut -c1-2500 | fold -w 900
        tr -d '\000' < "$l" | grep -a -i 'error\|fail\|0x8' | grep -a -v 'RequestMsaDeviceToken' | tail -n 8 | cut -c1-900
    done
    echo "== what Wine says"
    tail -n 4000 /home/all.log | cut -c1-200 | sed 's/^[0-9a-f]*://; s/fixme/fxm/; s/[0-9A-Fa-f]\{8,\}/N/g' | sort | uniq -c | sort -rn | head -n 40
    echo "== the last files written"
    find '/home/.wine/drive_c/Program Files/Microsoft Office' '/home/.wine/drive_c/Program Files/Common Files' -type f -printf '%T+ %s %p\n' | sort | tail -n 6 | cut -c1-200
fi
echo stuck-$(echo done)
