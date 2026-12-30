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
echo '== the script where the page fails: the error its own handler then reports'
f=$(grep -r -l '_hoverShowDelay' /home/.wine/drive_c 2>/dev/null | head -n 1)
n=$(grep -a -n -m1 'message str(L"Object doesn' /home/cc.log | cut -d: -f1)
m=$(head -n "${n:-0}" /home/cc.log | grep -a -n 'unwind_exception Exception 800a01b6\|unwind_exception Exception 80004005' | tail -n 1 | cut -d: -f1)
echo "first report at ${n:-none}, thrown at ${m:-none}"
if [ -n "$m" ] && [ -n "$f" ]; then
    head -n "$m" /home/cc.log | grep -a 'NOMEMBER\|invoke undefined\|to_object\|unwind' | tail -n 4 | sed 's/^[0-9a-f]*://' | cut -c1-160
    # jscript counts lines from 0 and "char" within the line.
    sed -n "$((m + 1)),$((m + 14))p" /home/cc.log | grep -a -o 'print_backtrace.*line [0-9]* char [0-9]*' | cut -c1-200 | grep -v ' char 0$\|line 0 ' | head -n 5 | while read -r bt; do
        echo "-- $bt"
        line=$(echo "$bt" | sed 's/.*line \([0-9]*\) char.*/\1/') ch=${bt##* char }
        sed -n "$((line + 1))p" "$f" | cut -c$((ch > 200 ? ch - 200 : 1))-$((ch + 150))
    done
fi
echo '== where the script names replaceWith'
if [ -n "$f" ]; then
    grep -o '.\{0,160\}replaceWith.\{0,120\}' "$f" | head -n 6 | cut -c1-300
    echo "files beside it:"; ls "$(dirname "$f")" | head -n 20
    grep -a -o '<meta[^>]*>\|<script[^>]*>' "$(dirname "$f")"/*.html 2>/dev/null | head -n 12 | cut -c1-200
fi
echo '== what it asked of Internet Explorer'
for hive in HKCU HKLM; do
    ./wine64 reg query "$hive\\Software\\Microsoft\\Internet Explorer\\Main\\FeatureControl\\FEATURE_BROWSER_EMULATION" 2>/dev/null
done
echo "== Adobe's logs"
find /home/.wine/drive_c/users -iname '*.log' -path '*[Tt]emp*' | head -n 8
find /home/.wine/drive_c/users -iname '*.log' -path '*[Tt]emp*' -exec grep -a -h -i 'error\|fail' {} + | cut -c1-200 | tail -n 20
echo creativecloud-done
