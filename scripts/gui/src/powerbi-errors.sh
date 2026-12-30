#!/bin/sh
# powerbi-errors.sh: starts Power BI Desktop (installed already) with Mono
# printing every exception thrown, and says which came before the first view
# it could not make.
cd /usr/lib/wine || exit 1
./wineserver -k
sleep 3
exe=$(find '/home/.wine/drive_c/Program Files/Microsoft Power BI Desktop' -name PBIDesktop.exe | head -n 1)
echo "exe: $exe"
WINEDEBUG=err+all,warn+mscoree,fixme+all WINE_MONO_TRACE=E:all ./wine64 "$exe" > /home/pbi.log 2>&1 &
sleep 240
wc -l /home/pbi.log
grep -a 'EXCEPTION handling' /home/pbi.log | sed 's/^\[[^]]*\] *//; s/0x[0-9a-fA-F]*//g' | cut -c1-220 > /home/pbi.exc
echo '== all exceptions, how many of each'
sort /home/pbi.exc | uniq -c | sort -rn | head -n 25
n=$(grep -a -n -m1 'DependencyInjectionResolutionFailedException' /home/pbi.log | cut -d: -f1)
echo "first view not made at line ${n:-none}"
if [ -n "$n" ]; then
    head -n "$n" /home/pbi.log > /home/pbi.head
    echo '== the exceptions before it, in order'
    grep -a 'EXCEPTION handling' /home/pbi.head | tail -n 8 | cut -c1-300
    # The stacks of the last certificate failure and of what it broke.
    for what in 'Failed to read certificate' 'TypeInitializationException'; do
        m=$(grep -a -n "$what" /home/pbi.head | grep 'EXCEPTION handling' | tail -n 1 | cut -d: -f1)
        echo "== $what at line ${m:-none}"
        [ -n "$m" ] && sed -n "$m,$((m + 40))p" /home/pbi.head | grep -a '  at ' | grep -v 'wrapper runtime-invoke\|DependencyInjection' | head -n 18 | cut -c1-240
    done
    echo '== its message and the resolver'
    sed -n "$n,$((n + 12))p" /home/pbi.log | cut -c1-300
fi
echo powerbi-errors-done
