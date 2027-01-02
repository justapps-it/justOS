#!/bin/sh
# powerbi-errors.sh: starts Power BI Desktop (installed already) with Mono
# printing every exception thrown, and says which came before the first view
# it could not make.
cd /usr/lib/wine || exit 1
./wineserver -k
sleep 3
exe=$(find '/home/.wine/drive_c/Program Files/Microsoft Power BI Desktop' -name PBIDesktop.exe | head -n 1)
echo "exe: $exe"
WINEDEBUG=err+all,warn+mscoree,fixme+all WINE_MONO_TRACE=E:all MONO_LOG_LEVEL=info MONO_LOG_MASK=asm,type ./wine64 "$exe" > /home/pbi.log 2>&1 &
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
    echo "== what failed to load just before the failed initializer"
    m=$(grep -a -n 'TypeInitializationException' /home/pbi.head | grep 'EXCEPTION handling' | head -n 1 | cut -d: -f1)
    [ -n "$m" ] && head -n "$m" /home/pbi.head | tail -n 400 | grep -a -i 'could not\|fail\|not found\|unable\|winmd\|Windows\.' | grep -a -v '^ *at \|Mono.Btls' | tail -n 30 | cut -c1-260
    for what in 'impersonate token' 'System.NullReferenceException'; do
        m=$(grep -a -n "$what" /home/pbi.log | grep 'EXCEPTION handling' | head -n 1 | cut -d: -f1)
        echo "== first $what at line ${m:-none}"
        [ -n "$m" ] && sed -n "$m,$((m + 40))p" /home/pbi.log | grep -a '  at ' | grep -v 'wrapper runtime-invoke\|DependencyInjection' | sed 's/ \[0x.*//' | head -n 14 | cut -c1-200
    done
    echo '== the last exceptions before the second failed view'
    grep -a 'EXCEPTION handling' /home/pbi.log | grep -a -v 'Pkcs12\|private key' | grep -a -B6 -m1 'ReportViewInteropHost' | sed 's/^\[[^]]*\] *//' | cut -c1-200
    echo '== its message and the resolver'
    sed -n "$n,$((n + 12))p" /home/pbi.log | cut -c1-300
fi
echo '== the engine'
for f in $(find /home/.wine/drive_c/users -name 'msmdsrv*.log' -o -name 'msmdsrv.port.txt' 2>/dev/null | head -n 3); do
    echo "-- $f"
    tr -d '\000' < "$f" | grep -a -i 'error\|fail\|denied\|exit' | tail -n 8 | cut -c1-260
done
grep -a -i 'msmdsrv.*err\|AS Process.*exited' /home/pbi.log | head -n 3 | cut -c1-200
./wine64 'Z:\home\tlsprobe.exe' 2>/dev/null | grep -a '^tls'
echo powerbi-errors-done
