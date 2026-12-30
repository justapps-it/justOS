#!/bin/sh
# powerbi-errors.sh: starts Power BI Desktop (installed already) with Mono
# printing every exception thrown, and says which they were.
cd /usr/lib/wine || exit 1
./wineserver -k
sleep 3
exe=$(find '/home/.wine/drive_c/Program Files/Microsoft Power BI Desktop' -name PBIDesktop.exe | head -n 1)
echo "exe: $exe"
WINEDEBUG=err+all,trace+urlmon,trace+ole,warn+mscoree,fixme+all WINE_MONO_TRACE=E:all,N:Microsoft.Mashup.Client.UI.Shared.PluggableProtocol ./wine64 "$exe" > /home/pbi.log 2>&1 &
sleep 240
wc -l /home/pbi.log
n=$(grep -a -n -m1 'System.NullReferenceException' /home/pbi.log | cut -d: -f1)
echo "first null reference at line ${n:-none}"
if [ -n "$n" ]; then
    head -n "$n" /home/pbi.log | grep -a -i 'CoInternetGetSession\|RegisterNameSpace\|register_namespace\|PluggableProtocol\|InternetSession\|:err:\|marshal' | tail -n 20 | cut -c1-220
    echo '== the lines before it'
    head -n "$n" /home/pbi.log | grep -a -v 'trace:urlmon' | tail -n 25 | cut -c1-220
    echo '== methods entered and left before it'
    head -n "$n" /home/pbi.log | grep -a -i 'ENTER\|LEAVE\|PluggableProtocol\|CoInternet' | tail -n 30 | cut -c1-240
    echo '== its stack'
    sed -n "$n,$((n + 14))p" /home/pbi.log | cut -c1-300
fi
echo powerbi-errors-done
