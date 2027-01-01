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
    # What every thread did between the last trust check and the box.
    end=$(grep -a -n -m1 'trace:msgbox' /home/why.log | cut -d: -f1)
    from=$(head -n "${end:-1}" /home/why.log | grep -a -n 'WinVerifyTrust returning' | tail -n 2 | head -n 1 | cut -d: -f1)
    echo "lines ${from:-1} to ${end:-1}"
    sed -n "${from:-1},${end:-1}p" /home/why.log |
        grep -a 'crypt\|loaddll\|:err:\|:fixme:\|wintrust' |
        grep -a -v 'CryptMemAlloc\|CryptMemFree\|_Release\|FreeContext\|_Duplicate\|waylanddrv' |
        awk '{s=$0; sub(/^[0-9a-f]*:/, "", s); gsub(/[0-9A-F]{8,}/, "", s); if (!seen[s]++) print}' | cut -c1-210 | head -n 45
fi
f=$(find /home/.wine/drive_c/users -name 'sketchup.running' 2>/dev/null | head -n 1)
[ -n "$f" ] && { echo running:; tr -d '\000\r' < "$f" | head -n 20; }
case $WHY_MORE in
*warn*)
    echo handles:
    # Who was told its handle is not one.
    grep -a -i 'c0000008\|80070006\|invalid handle\|0x80070006\|err:ole\|err:rpc\|warn:ole:.*failed\|warn:rpc:.*fail' /home/why.log |
        grep -a -v 'GetKeyState\|waylanddrv' | sed 's/^[0-9a-f]*://' |
        awk '{s=$0; gsub(/[0-9A-Fa-f]{8,}/, "", s); if (!seen[s]++) print}' | cut -c1-210 | tail -n 30
    ;;
esac
if [ -f /home/is.log ]; then
    echo islog:
    tr -d '\000\r' < /home/is.log | grep -a -i 'error\|fail\|exit\|return\|require\|not ' | cut -c1-200 | tail -n 30
fi
echo why-'end'
