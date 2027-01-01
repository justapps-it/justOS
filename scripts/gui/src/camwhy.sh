#!/bin/sh
# The last things Camtasia did before its message box (sweep-camtasia-cert.steps).
log=/home/camtasia.log
# The thread that showed the box, and what it did just before.
line=$(grep -a -n -m1 'trace:msgbox' $log)
tid=$(echo "$line" | sed 's/^[0-9]*://;s/:.*//')
echo "box $(echo "$line" | cut -c1-200)"
head -n "${line%%:*}" $log | grep -a "^$tid:" | grep -a -v 'trace:loaddll' | cut -c1-200 | tail -n 20
# Its own methods: the last ones entered and left.
echo methods:
grep -a 'LEAVE:\|ENTER:\|EXCEPTION handling' $log | grep -a -v 'Pkcs12\|private key\|read certificate\|resources' |
    sed 's/^\[[^]]*\] *//' | cut -c1-200 | uniq | tail -n 22
echo cam-'end'
