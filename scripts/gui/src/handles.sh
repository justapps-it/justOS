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
# The failures (HRESULTs) of any thread before it tries the folder, and the
# calls of that thread just before.
line=$(grep -a -n -m1 'Call KERNEL32.CreateFileW([0-9a-f]* L"C:.*Downloaded Installations' /home/h.log | cut -d: -f1)
th=$(sed -n "${line:-1}p" /home/h.log | cut -d: -f1)
echo "line $line thread $th"
head -n "${line:-1}" /home/h.log > /home/h.head
echo failed:
grep -a 'Ret .*retval=8[0-9a-f]\{7\} ' /home/h.head | grep -a -v 'KERNEL32.GetProcAddress\|memcpy\|memset\|Alloc\|ucrtbase\|msvcrt\|user32\|gdi32' |
    sed 's/^[0-9a-f]*:Ret  //' | awk '{k=$0; if (!seen[k]++) print}' | cut -c1-150 | tail -n 22
echo before:
grep -a "^$th:Call " /home/h.head |
    grep -a -v 'Sys[A-Za-z]*String\|SysStringLen\|memcpy\|memset\|lstr\|wcs\|str\(len\|cmp\|chr\)\|CriticalSection\|Heap\|SRWLock\|LastError\|Tls\|Fls\|Interlocked\|MultiByteTo\|WideCharTo\|CharUpper\|CharLower\|ucrtbase\|msvcrt\|Pointer' |
    sed 's/^[0-9a-f]*:Call //;s/ ret=[0-9a-f]*$//' | uniq | tail -n 45 | cut -c1-170
# The installer's own words around its error.
echo islog:
[ -f /home/is.log ] && tr -d '\000\r' < /home/is.log | grep -a -B3 'error 80070006' | cut -c1-200 | tail -n 8
echo h-'end'
