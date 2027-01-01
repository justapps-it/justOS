#!/bin/sh
# Temporary: runs winrtrefs.exe on Affinity's folder.
d=$(find '/home/.wine/drive_c/Program Files/WindowsApps' -name Affinity.exe | head -n 1)
cd /usr/lib/wine
./wine64 'Z:\home\winrtrefs.exe' "Z:$(dirname "$d")" > /home/refs.txt 2>&1
grep -a -v 'fixme' /home/refs.txt | tail -n 130
echo refs-'done'
