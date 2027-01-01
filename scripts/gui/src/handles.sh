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
# Everything that named the folder it later cannot open, with each call's
# result.
awk '{ th = substr($0, 1, index($0, ":") - 1) }
     /:Call / && /Downloaded Installations/ && !/SysFree|SysAlloc|lstr|memcpy|wcs|StringLen|PathAppend|PathCombine/ {
         f = $0; sub(/^[0-9a-f]*:Call [a-z_0-9]*[.]/, "", f); sub(/[(].*/, "", f); want[th] = f
         s = $0; sub(/ ret=[0-9a-f]*$/, "", s); print substr(s, 1, 190); n++; next }
     /:Ret / && want[th] != "" && index($0, "." want[th] "()") { s = $0; sub(/^.*retval=/, "   = ", s); sub(/ ret=.*/, "", s); print s; want[th] = "" }
     n > 60 { exit }' /home/h.log | uniq | head -n 80
# The installer's own words around its error.
echo islog:
[ -f /home/is.log ] && tr -d '\000\r' < /home/is.log | grep -a -B3 'error 80070006' | cut -c1-200 | tail -n 8
echo h-'end'
