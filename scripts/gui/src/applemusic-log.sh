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
x=$(grep -a -n 'dispatch_exception code=e06d7363' /home/t.log | tail -n 3 | cut -d: -f1)
for n in $x; do
    echo "== before the throw at $n"
    head -n $n /home/t.log | grep -a -v -e 'seh:' | clean | tail -n 14
    echo "== the throw"
    sed -n "$n,$((n + 14))p" /home/t.log | grep -a -e 'info\[' -e 'code=' | clean | head -n 6
done
