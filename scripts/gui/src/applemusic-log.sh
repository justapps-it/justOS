#!/bin/sh
# What /home/am2.log says around Apple Music's failures (applemusic3.steps).
f=/home/am2.log
at() { grep -a -n -m1 "$1" $f | cut -d: -f1; }
clean() { grep -a -v -e waylanddrv -e libc_addr | sed 's/^[0-9a-f]*:trace://' | cut -c1-190; }
m=$(at 'Failed to marshal')
u=$(at RoReportUnhandled)
c=$(at 'code=c0000005.*AMP')
echo "marshal $m unhandled $u crash $c"
# 0x80073b17: a resource asked for by name, not there
r=$(at '80073b17')
echo "first 80073b17 at ${r:-none}"
echo "== names asked for before it"
head -n ${r:-1} $f | grep -a -E 'WindowsCreateString[A-Za-z]* \(L|originate|RoGetActivationFactory |:mrm|:resource|ResourceMap|fixme' | grep -a -v -e waylanddrv | tail -n 70 | clean
echo "== the lines right before it"
head -n ${r:-1} $f | grep -a -v -e winstring -e 'seh:' | tail -n 25 | clean
