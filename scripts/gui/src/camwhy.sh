#!/bin/sh
# The last things Camtasia did before its message box (sweep-camtasia-cert.steps).
log=/home/camtasia.log
# The thread that showed the box, and what it did just before.
line=$(grep -a -n -m1 'trace:msgbox' $log)
tid=$(echo "$line" | sed 's/^[0-9]*://;s/:.*//')
echo "box $(echo "$line" | cut -c1-200)"
head -n "${line%%:*}" $log | grep -a "^$tid:" | grep -a -v 'trace:loaddll' | cut -c1-200 | tail -n 20
# Its own methods: the last ones entered and left.
# What came just before it decided that startup had failed.
echo methods:
l=$(grep -a -n -m1 'ENTER:.*StartupExceptionHandler:\(BuildGeneral\|ShowError\|Handle\|Log\)' $log | cut -d: -f1)
echo "handler at line $l of $(wc -l < $log)"
head -n "${l:-1}" $log | grep -a 'EXCEPTION handling' | grep -a -v 'Pkcs12\|private key\|read certificate\|resources' |
    sed 's/^.*EXCEPTION handling: //' | cut -c1-230 | uniq | tail -n 5
echo before:
head -n "${l:-1}" $log | grep -a 'ENTER:' | grep -a -v 'DictionaryWithDefault\|Strings' |
    sed 's/^\[[^]]*\] *//;s/)(.*/)/;s/^ENTER:c //' | uniq | tail -n 12 | cut -c1-200
echo cam-'end'
