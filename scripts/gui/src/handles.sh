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
awk '/^[0-9a-f]+: [a-z_0-9]+\(/ { req[$1] = $0 }
     /^[0-9a-f]+: [a-z_0-9]+\(\) = (INVALID_HANDLE|OBJECT_TYPE_MISMATCH)/ {
         split($2, n, "("); k = n[1]; cnt[k]++; last[k] = req[$1] "  ->  " $0; at[k] = NR }
     END { for (k in cnt) print at[k] "  x" cnt[k] "  " substr(last[k], 1, 190); print "lines " NR }' /home/h.log |
    sort -n | tail -n 20
echo h-'end'
