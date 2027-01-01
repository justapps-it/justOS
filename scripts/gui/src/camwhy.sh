#!/bin/sh
# The last things Camtasia did before its message box (sweep-camtasia-cert.steps).
log=/home/camtasia.log
# The thread that showed the box, and what it did just before.
line=$(grep -a -n -m1 'trace:msgbox' $log)
tid=$(echo "$line" | sed 's/^[0-9]*://;s/:.*//')
echo "box $(echo "$line" | cut -c1-200)"
head -n "${line%%:*}" $log | grep -a "^$tid:" | grep -a -v 'trace:loaddll' | cut -c1-200 | tail -n 20
echo trust:
grep -a 'wintrust\|WinVerifyTrust\|crypt' $log | grep -a 'err:\|fixme:\|warn:\|returning [1-9-]' | sed 's/^[0-9a-f]*://' | cut -c1-200 | awk '!seen[$0]++' | head -n 12
echo cam-'end'
