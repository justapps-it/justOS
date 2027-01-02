#!/bin/sh
# Temporary: runs winrtrefs.exe on Power BI's folder.
d=$(find '/home/.wine/drive_c/Program Files/Microsoft Power BI Desktop' -name PBIDesktop.exe | head -n 1)
cd /usr/lib/wine
./wine64 'Z:\home\winrtrefs.exe' "Z:$(dirname "$d")" > /home/refs.txt 2>&1
grep -a '^ref \|^refs' /home/refs.txt | cut -c1-200 | head -n 130
echo refs-'done'
