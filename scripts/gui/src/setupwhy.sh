#!/bin/sh
# setupwhy.sh FILE [SWITCH...]: runs the installer /home/FILE with the traces
# that tell why it gives up, and prints what they say.
file=$1
shift
cd /usr/lib/wine || exit 1
./wineserver -k
sleep 3
WINE_MSI_KEEP_UNPATCHED=1 WINEDEBUG=err+all,fixme+all,+process,+msgbox,+wintrust,+taskdialog$WHY_MORE \
    timeout 600 ./wine64 "Z:\\home\\$file" "$@" > /home/why.log 2>&1
echo why-exit $?
echo programs:
grep -a 'CreateProcessInternalW app' /home/why.log | sed 's/^.*CreateProcessInternalW //' | cut -c1-230 | head -n 14
echo says:
grep -a 'trace:msgbox\|taskdialog' /home/why.log | cut -c1-230 | head -n 12
echo trust:
grep -a 'wintrust' /home/why.log | grep -a 'WinVerifyTrust\|returning\|err:\|fixme:' | sed 's/^[0-9a-f]*://' | cut -c1-200 | uniq -c | head -n 30
echo missing:
grep -a 'fixme:\|err:' /home/why.log | grep -a -v 'winediag\|waylanddrv\|udev\|winebth\|wintrust' | sed 's/^[0-9a-f]*://' |
    awk '{k=$1; if (!seen[k]++) print}' | cut -c1-200 | head -n 40
if [ -n "$WHY_MORE" ]; then
    echo before:
    # What the thread that showed the box did after its last trust check.
    line=$(grep -a -n -m1 'trace:msgbox' /home/why.log)
    th=$(echo "$line" | cut -d: -f2)
    head -n "${line%%:*}" /home/why.log | grep -a "^$th:" |
        awk '/WinVerifyTrust returning/{n=0} {a[++n]=$0} END{for(i=1;i<=n;i++)print a[i]}' |
        grep -a 'crypt\|loaddll\|err:\|fixme:\|file:' | grep -a -v 'CryptMemAlloc\|CryptMemFree\|_Release\|FreeContext\|_Duplicate' |
        sed 's/^[0-9a-f]*://' | uniq -c | cut -c1-210 | head -n 45
fi
f=$(find /home/.wine/drive_c/users -name 'sketchup.running' 2>/dev/null | head -n 1)
[ -n "$f" ] && { echo running:; tr -d '\000\r' < "$f" | head -n 20; }
echo why-'end'
