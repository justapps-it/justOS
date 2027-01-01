#!/bin/sh
# handles.sh FILE [SWITCH...]: runs /home/FILE with the server's requests
# traced and prints which were told that a handle is not one.
file=$1
shift
cd /usr/lib/wine || exit 1
./wineserver -k
sleep 3
WINE_MSI_KEEP_UNPATCHED=1 WINEDEBUG=err+all,fixme+all,+relay timeout 1500 ./wine64 "Z:\\home\\$file" "$@" > /home/h.log 2>&1
echo h-exit $?
# Where a thread asked for its error and got "invalid handle", or a call gave
# that HRESULT: the calls before it.
awk '{ p = index($0, ":"); th = substr($0, 1, p - 1) }
     /GetLastError\(\) retval=00000006 |retval=80070006 / {
         key = substr($0, index($0, " ret=")); if (seen[key]++) next
         s = "== line " NR; for (i = 5; i >= 0; i--) s = s "\n" substr(last[th, i], 1, 200); print s "\n" substr($0, 1, 200); next }
     /:(Call|Ret ) / && !/CriticalSection|Heap|SRWLock|GetLastError|SetLastError|Tls|Fls/ {
         for (i = 5; i > 0; i--) last[th, i] = last[th, i - 1]; last[th, 0] = $0 }
     END { print "lines " NR }' /home/h.log > /home/h.found
tail -n 90 /home/h.found
# The installer's own words around its error.
echo islog:
[ -f /home/is.log ] && tr -d '\000\r' < /home/is.log | grep -a -B3 'error 80070006' | cut -c1-200 | tail -n 8
echo h-'end'
