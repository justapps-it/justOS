#!/bin/sh
# What /home/am2.log says around Apple Music's failures (applemusic3.steps).
f=/home/am2.log
at() { grep -a -n -m1 "$1" $f | cut -d: -f1; }
clean() { grep -a -v -e waylanddrv -e libc_addr -e GetStringRawBuffer -e GetStringLen -e DeleteString -e DuplicateString -e validate_cxx | sed 's/^[0-9a-f]*:trace://' | cut -c1-200; }
u=$(at RoReportUnhandled)
echo "unhandled $u crash $(at 'code=c0000005.*AMP')"
# the thread that reports the error, and its last C++ throws before it
t=$(sed -n "${u:-1}p" $f | cut -d: -f1)
head -n ${u:-1} $f | grep -a "^$t:" > /home/t.log
# the error information it was made with, and what led to it
p=$(grep -a 'restricted_GetErrorDetails' /home/t.log | tail -n 1 | sed 's/.*GetErrorDetails \([0-9A-F]*\),.*/\1/')
o=$(grep -a -n -m1 "$p" $f | cut -d: -f1)
t2=$(sed -n "${o:-1}p" $f | cut -d: -f1)
echo "== information $p first at $o, thread $t2"
head -n ${o:-1} $f | grep -a "^$t2:" > /home/o.log
grep -a -v -e 'seh:' /home/o.log | clean | tail -n 30
# the two throws that led there: the library, and what was asked for before
for n in $(grep -a -n 'dispatch_exception code=e06d7363' /home/o.log | cut -d: -f1 | tail -n 3 | head -n 2); do
    b=$(sed -n "$n,$((n + 12))p" /home/o.log | grep -a -m1 'info\[3\]=' | sed 's/.*info\[3\]=//' | tr -d '\r')
    echo "== throw at $n, from $b"
    grep -a -m1 -F " at $b:" $f | sed 's/.*Loaded //' | cut -c1-220
    head -n $n /home/o.log | grep -a -v -e 'seh:' | clean | tail -n 18
done
echo "== what the app says for itself"
grep -a 'warn:debugstr:' $f | sed 's/.*OutputDebugString[AW] //; s/^"\[[^]]*\]\\t//' | cut -c1-230 | head -n 70
e=$(at '__stdio_common_vswprintf.*hresult_error')
t=$(sed -n "${e:-1}p" $f | cut -d: -f1)
echo "== what thread $t does with the error it formats"
tail -n +${e:-1} $f | grep -a "^$t:" | grep -a ':Call ' | grep -a -v -e wcslen -e Heap -e CriticalSection -e SRW -e memcpy -e memmove -e memcmp | head -n 14 | cut -c1-260
echo "== end"
