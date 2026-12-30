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
    echo '== everything thrown, with its line'
    grep -a -n 'EXCEPTION handling' /home/pbi.head | grep -v 'MonoBtlsPkcs12\|Missing private key' | sed 's/\[[^]]*\] *EXCEPTION handling: //' | cut -c1-200 | tail -n 30
    m=$(grep -a -n 'TypeInitializationException' /home/pbi.head | grep 'EXCEPTION handling' | head -n 1 | cut -d: -f1)
    echo "== what comes just before the failed initializer"
    [ -n "$m" ] && head -n "$m" /home/pbi.head | grep -a 'EXCEPTION\|^ *at [A-Z]' | grep -v 'wrapper\|DependencyInjection' | tail -n 30 | cut -c1-240
    echo '== its message and the resolver'
    sed -n "$n,$((n + 12))p" /home/pbi.log | cut -c1-300
fi
echo "== Power BI's own traces"
find /home/.wine/drive_c/users -path '*Power BI Desktop*' -type f \( -name '*.log' -o -name '*.trace' \) 2>/dev/null | head -n 5 | while read -r t; do
    echo "-- $t"
    grep -a -i 'StorageProperties\|TypeInitialization\|InnerException' "$t" | head -n 12 | cut -c1-300
done
echo powerbi-errors-done
