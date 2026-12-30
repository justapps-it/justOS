#!/bin/sh
# creativecloud.sh: runs Adobe's Creative Cloud installer (/home/ccsetup.exe)
# and says where it stops: what it loads, its errors and Adobe's own logs.
cd /usr/lib/wine || exit 1
# Its window is HTML in Internet Explorer's engine: what the scripts and the
# page say.
WINEDEBUG=err+all,warn+jscript,warn+mshtml,fixme+all,warn+wininet,warn+winhttp,warn+urlmon ./wine64 'Z:\home\ccsetup.exe' > /home/cc.log 2>&1 &
sleep 300
./wine64 tasklist 2>/dev/null | grep -i setup
wc -l /home/cc.log
echo '== members not found, and the exceptions'
grep -a 'NOMEMBER\|unwind_exception\|to_object object expected\|invoke undefined' /home/cc.log | sed 's/^[0-9a-f]*://; s/obj([0-9A-F]*)/obj/' | cut -c1-200 > /home/cc.short
grep -a NOMEMBER /home/cc.short | sort | uniq -c | sort -rn | head -n 40
echo '== before the first error the page does not catch'
grep -a -v 'DispatchEx_QueryInter\|NOMEMBER L"\(__esModule\|unicode\|enumerable\|dangerouslySetInnerHTML\)"' /home/cc.log > /home/cc.short
n=$(grep -a -n -m1 'console_error' /home/cc.short | cut -d: -f1)
[ -n "$n" ] && head -n $n /home/cc.short | tail -n 70 | sed 's/^[0-9a-f]*://; s/obj([0-9A-F]*)/obj/g' | cut -c1-220
echo '== the script line that fails first'
ch=$(grep -a -A2 -m1 'to_object object expected' /home/cc.log | grep -a -o 'line 30 char [0-9]*' | head -n 1 | awk '{print $4}')
for f in $(grep -r -l '_hoverShowDelay' /home/.wine/drive_c /home/ccsetup.exe 2>/dev/null | head -n 3); do
    echo "$f ${ch:-88569}"
    # jscript counts "char" from the start of the file, not of the line.
    head -c $((${ch:-88569} + 250)) "$f" | tail -c 500
    echo
done
echo '== what it asked of Internet Explorer'
for hive in HKCU HKLM; do
    ./wine64 reg query "$hive\\Software\\Microsoft\\Internet Explorer\\Main\\FeatureControl\\FEATURE_BROWSER_EMULATION" 2>/dev/null
done
echo "== Adobe's logs"
find /home/.wine/drive_c/users -iname '*.log' -path '*[Tt]emp*' | head -n 8
find /home/.wine/drive_c/users -iname '*.log' -path '*[Tt]emp*' -exec grep -a -h -i 'error\|fail' {} + | cut -c1-200 | tail -n 20
echo creativecloud-done
