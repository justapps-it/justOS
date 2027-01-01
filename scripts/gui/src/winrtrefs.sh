#!/bin/sh
# Temporary: runs winrtrefs.exe on Affinity's folder.
d=$(find '/home/.wine/drive_c/Program Files/WindowsApps' -name Affinity.exe | head -n 1)
cd /usr/lib/wine
./wine64 'Z:\home\winrtrefs.exe' "Z:$(dirname "$d")" > /home/refs.txt 2>&1
grep -a -v 'fixme' /home/refs.txt | grep -a 'contract\|Extensions\|^refs'
cp /home/Windows.Foundation.UniversalApiContract.exe "$(dirname "$d")/Windows.Foundation.UniversalApiContract.dll"
echo refs-'done'
