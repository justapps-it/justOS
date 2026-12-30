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
echo '== script errors'
grep -a -v 'DispatchEx_QueryInter' /home/cc.log > /home/cc.short
m=$(grep -a -n -m1 'jscript:to_object object expected\|jscript:unwind_exception' /home/cc.short | cut -d: -f1)
[ -n "$m" ] && head -n $((m + 14)) /home/cc.short | tail -n 30 | cut -c1-220
grep -a -i 'jscript:.*\(expected\|not supported\|unsupported\|invalid\|not a function\)\|fixme:jscript\|OnScriptError\|fixme:mshtml\|set_document_mode' /home/cc.short | sed 's/^[0-9a-f]*://; s/[0-9A-Fa-f]\{8,\}/N/g' | cut -c1-220 | sort | uniq -c | sort -rn | head -n 25
echo '== the last errors'
grep -a -B3 'jscript:unwind_exception' /home/cc.short | sed 's/^[0-9a-f]*://' | tail -n 16 | cut -c1-220
echo '== what it asked of Internet Explorer'
for hive in HKCU HKLM; do
    ./wine64 reg query "$hive\\Software\\Microsoft\\Internet Explorer\\Main\\FeatureControl\\FEATURE_BROWSER_EMULATION" 2>/dev/null
done
echo "== Adobe's logs"
find /home/.wine/drive_c/users -iname '*.log' -path '*[Tt]emp*' | head -n 8
find /home/.wine/drive_c/users -iname '*.log' -path '*[Tt]emp*' -exec grep -a -h -i 'error\|fail' {} + | cut -c1-200 | tail -n 20
echo creativecloud-done
