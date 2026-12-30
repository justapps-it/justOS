#!/bin/sh
# creativecloud.sh: runs Adobe's Creative Cloud installer (/home/ccsetup.exe)
# and says where it stops: what it loads, its errors and Adobe's own logs.
cd /usr/lib/wine || exit 1
WINEDEBUG=err+all,warn+seh,+loaddll,+process ./wine64 'Z:\home\ccsetup.exe' > /home/cc.log 2>&1 &
sleep 120
./wine64 tasklist 2>/dev/null
echo '== processes and errors'
grep -a -i 'CreateProcessInternalW\|:err:\|unimplemented\|page fault\|exit_process' /home/cc.log | grep -a -v 'waylanddrv\|winebth\|udev' | sed 's/^[0-9a-f]*://' | cut -c1-200 | tail -n 30
sleep 240
echo '== later'
./wine64 tasklist 2>/dev/null
echo "== Adobe's logs"
find /home/.wine/drive_c/users -iname '*.log' -path '*[Tt]emp*' | head -n 8
find /home/.wine/drive_c/users -iname '*.log' -path '*[Tt]emp*' -exec tail -n 25 {} + | cut -c1-200 | tail -n 60
echo creativecloud-done
