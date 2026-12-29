#!/bin/sh
# What /home/am2.log says around Apple Music's failures (applemusic3.steps).
f=/home/am2.log
at() { grep -a -n -m1 "$1" $f | cut -d: -f1; }
clean() { grep -a -v -e waylanddrv -e libc_addr | sed 's/^[0-9a-f]*:trace://' | cut -c1-190; }
m=$(at 'Failed to marshal')
c=$(at 'code=c0000005.*AMP')
echo "marshal $m crash $c"
echo "== errors"
grep -a -o 'err:[a-z]*:.*' $f | sed 's/[0-9A-F]\{8,\}//g' | cut -c1-160 | sort | uniq -c | sort -rn | head -n 30
echo "== at the first interface that does not pass"
[ -n "$m" ] && head -n $((m + 1)) $f | tail -n 6 | clean
echo "== before the crash"
head -n ${c:-1} $f | grep -a -v -e GetStringRawBuffer -e GetStringLen -e DeleteString -e DuplicateString -e validate_cxx | tail -n 45 | clean
