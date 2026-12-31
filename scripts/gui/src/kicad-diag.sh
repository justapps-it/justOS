#!/bin/sh
# KiCad's installer stops at once (exit 36 in a byte): its whole status, its
# errors and what it left. For "gui-test" only.
cd /usr/lib/wine || exit 1
export WINE_MSI_KEEP_UNPATCHED=1
WINEDEBUG=err+all,fixme-all,+process ./wine64 start /wait /unix /home/kicadsetup /allusers /S > /home/kic.in 2>&1
echo "kicad-'status' $?" | tr -d "'"
grep -a -i 'err:\|unhandled\|ExitProcess\|TerminateProcess\|CreateProcessInternalW' /home/kic.in | grep -a -v 'winediag\|waylanddrv\|udev\|winebth' | cut -c1-220 | tail -n 40
ls "/home/.wine/drive_c/Program Files/KiCad" /home/.wine/drive_c/users/root/AppData/Local/Temp | head -n 30
df -h /home | tail -n 1
