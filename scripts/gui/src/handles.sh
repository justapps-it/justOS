#!/bin/sh
# handles.sh FILE [SWITCH...]: runs /home/FILE with the server's requests
# traced and prints which were told that a handle is not one.
file=$1
shift
cd /usr/lib/wine || exit 1
./wineserver -k
sleep 3
WINE_MSI_KEEP_UNPATCHED=1 WINEDEBUG=err+all,fixme+all,+server timeout 900 ./wine64 "Z:\\home\\$file" "$@" > /home/h.log 2>&1
echo h-exit $?
# Each such reply with the thread's request before it, the last kinds of them.
awk '/INVALID_HANDLE/ && /: [a-z_0-9]+\(\) = / {
         th = $1; split($2, n, "("); k = th " " n[1]; cnt[k]++; if (cnt[k] <= 2) print NR "  " substr(req[th], 1, 170) "  -> INVALID"; next }
     /^[0-9a-f]+: [a-z_0-9]+\(/ && !/\) = / { req[$1] = $0 }
     END { for (k in cnt) print "x" cnt[k] " " k; print "lines " NR }' /home/h.log | tail -n 45
# The installer's own words around its error.
echo islog:
[ -f /home/is.log ] && tr -d '\000\r' < /home/is.log | grep -a -B3 'error 80070006' | cut -c1-200 | tail -n 8
echo h-'end'
