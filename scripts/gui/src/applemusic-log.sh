#!/bin/sh
# What /home/am2.log says around Apple Music's failures (applemusic3.steps).
f=/home/am2.log
at() { grep -a -n -m1 "$1" $f | cut -d: -f1; }
clean() { grep -a -v -e waylanddrv -e libc_addr | sed 's/^[0-9a-f]*:trace://' | cut -c1-190; }
m=$(at 'Failed to marshal')
u=$(at RoReportUnhandled)
c=$(at 'code=c0000005.*AMP')
echo "marshal $m unhandled $u crash $c"
echo "== before the interface that does not pass"
head -n $((${m:-1} + 8)) $f | tail -n 40 | clean
echo "== before the error nothing handles"
head -n ${u:-1} $f | tail -n 40 | clean
echo "== objects"
grep -a -h 'object .*methods in' $f | sed 's/^[0-9a-f]*://; s/.*\\//; s/object [0-9A-F]*:/object:/' | sort | uniq -c | head -n 20
