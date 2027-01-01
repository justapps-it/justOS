#!/bin/sh
# The last things Camtasia did before its message box (sweep-camtasia-cert.steps).
log=/home/camtasia.log
# The thread that showed the box, and what it did just before.
line=$(grep -a -n -m1 'trace:msgbox' $log)
tid=$(echo "$line" | sed 's/^[0-9]*://;s/:.*//')
echo "box $(echo "$line" | cut -c1-200)"
head -n "${line%%:*}" $log | grep -a "^$tid:" | grep -a -v 'trace:loaddll' | cut -c1-200 | tail -n 20
echo logs:
find /home/.wine/drive_c/users/root/AppData -ipath '*techsmith*' -type f \( -iname '*.log' -o -iname '*.txt' -o -iname '*.xml' \) -newer /home/camtasia.log -o -ipath '*techsmith*logs*' -type f | head -n 5
for f in $(find /home/.wine/drive_c/users/root/AppData/Local/TechSmith/Logs -type f | head -n 3); do
    tr -d '\000\r' < "$f" | grep -a -i -B3 -A6 'error\|exception\|fail\|unable' | cut -c1-220 | head -n 16
done
echo cam-'end'
