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
echo "== the lines around it"
head -n $((${r:-1} + 3)) $f | grep -a -v -e waylanddrv | tail -n 40 | sed 's/^[0-9a-f]*:trace://' | cut -c1-230
echo "== the libraries that throw"
for b in $(head -n ${r:-1} $f | grep -a 'info\[3\]=' | tail -n 6 | sed 's/.*info\[3\]=//' | sort -u); do grep -a -i "loaded .* at $b" $f | head -n 1 | sed 's/.*Loaded //' | cut -c1-220; done
echo "== resource libraries"
grep -a -i -e 'loaded .*mrm' -e 'loaded .*resources' $f | sed 's/.*Loaded //' | cut -c1-220 | head -n 8
