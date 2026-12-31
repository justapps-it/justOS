#!/bin/sh
# creativecloud.sh: runs Adobe's Creative Cloud installer (/home/ccsetup.exe)
# and says where it stops: what it loads, its errors and Adobe's own logs.
cd /usr/lib/wine || exit 1
# Its window is HTML in Internet Explorer's engine: what the scripts and the
# page say.
WINEDEBUG=err+all,warn+jscript,fixme+all ./wine64 'Z:\home\ccsetup.exe' > /home/cc.log 2>&1 &
sleep 300
./wine64 tasklist 2>/dev/null | grep -i setup
echo '== what its page fails at, if it does'
grep -a 'console_error\|unwind_exception\|to_object object expected' /home/cc.log | sed 's/^[0-9a-f]*://' | cut -c1-200 | sort | uniq -c | sort -rn | head -n 12
echo "== Adobe's logs"
find /home/.wine/drive_c/users -iname '*.log' -path '*[Tt]emp*' | head -n 8
find /home/.wine/drive_c/users -iname '*.log' -path '*[Tt]emp*' -exec grep -a -h -i 'error\|fail' {} + | cut -c1-200 | tail -n 20
echo creativecloud-done
