#!/bin/sh
# powerbi-errors.sh: starts Power BI Desktop (installed already) with Mono
# printing every exception thrown, and says which they were.
cd /usr/lib/wine || exit 1
./wineserver -k
sleep 3
exe=$(find '/home/.wine/drive_c/Program Files/Microsoft Power BI Desktop' -name PBIDesktop.exe | head -n 1)
echo "exe: $exe"
WINEDEBUG=err+all WINE_MONO_TRACE=E:all ./wine64 "$exe" > /home/pbi.log 2>&1 &
sleep 240
wc -l /home/pbi.log
grep -a -i 'exception' /home/pbi.log | grep -a -v -i 'fixme' | sed 's/0x[0-9a-f]*//g' | cut -c1-200 | uniq -c | tail -n 60
find /home/.wine/drive_c/users -path '*Power BI Desktop/Traces*' -type f | head
find /home/.wine/drive_c/users -path '*Power BI Desktop/Traces*' -type f -exec grep -a -h -i -m 12 'exception\|error' {} + | cut -c1-220 | head -n 30
echo powerbi-errors-done
