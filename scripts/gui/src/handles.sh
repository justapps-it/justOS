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
# The installer asks the path of an invalid handle: what that thread did with
# files before, and the error each gave.
line=$(grep -a -n -m1 'Call KERNEL32.GetFinalPathNameByHandleW(ffffffff' /home/h.log | cut -d: -f1)
th=$(sed -n "${line:-1}p" /home/h.log | cut -d: -f1)
echo "line $line thread $th"
head -n "${line:-1}" /home/h.log | grep -a "^$th:" |
    grep -a 'CreateFile\|CreateDirectory\|GetFileAttributes\|CopyFile\|MoveFile\|OpenFile\|NtOpen\|FindFirst\|GetFinalPath\|PathFileExists\|SHCreate\|SHFile\|CreateHardLink\|ReplaceFile\|GetLastError() retval=0000000[1-9a-f]\|Transact' |
    sed 's/^[0-9a-f]*://;s/ ret=[0-9a-f]*$//' | tail -n 70 | cut -c1-200 > /home/h.found
cat /home/h.found
# The installer's own words around its error.
echo islog:
[ -f /home/is.log ] && tr -d '\000\r' < /home/is.log | grep -a -B3 'error 80070006' | cut -c1-200 | tail -n 8
echo h-'end'
