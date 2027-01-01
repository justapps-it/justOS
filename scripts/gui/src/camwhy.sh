#!/bin/sh
# The last things Camtasia did before its message box (sweep-camtasia-cert.steps).
log=/home/camtasia.log
echo exceptions:
grep -a 'EXCEPTION handling' $log | grep -a -v 'Pkcs12\|private key\|read certificate' |
    sed 's/^.*EXCEPTION handling: //' | cut -c1-200 | awk '!seen[$0]++' | tail -n 8
echo signed:
grep -a 'ENTER:.*CreateFromSignedFile' $log | sed 's/.*\[STRING:[0-9a-f]*:/ /;s/\].*//' | tail -n 3
echo box:
grep -a -B6 'trace:msgbox' $log | grep -a 'EXCEPTION\|msgbox\|LEAVE' | cut -c1-200 | tail -n 8
echo cam-'end'
