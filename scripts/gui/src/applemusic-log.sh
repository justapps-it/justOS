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
echo "== the throws before it"
grep -a -A6 'dispatch_exception code=e06d7363' /home/o.log | grep -a -e 'code=' -e 'info\[[13]' | clean | tail -n 9
echo "== the libraries"
for b in $(grep -a 'info\[3\]=' /home/o.log | tail -n 3 | sed 's/.*info\[3\]=//' | sort -u); do grep -a -i "loaded .* at $b" $f | head -n 1 | sed 's/.*Loaded //' | cut -c1-220; done
