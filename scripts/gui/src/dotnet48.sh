#!/bin/sh
# Puts Microsoft's .NET Framework 4.8 (/home/ndp48.exe) in place of Wine Mono,
# as winetricks does. For "gui-test" only.
cd /usr/lib/wine || exit 1
export WINEDEBUG=err+all,fixme-all
guid=$(./wine64 uninstaller --list | grep -i 'mono' | cut -d'|' -f1)
for g in $guid; do echo "removing $g"; ./wine64 uninstaller --remove "$g"; done
for v in 32 64; do ./wine64 reg delete 'HKLM\Software\Microsoft\NET Framework Setup\NDP\v4' /f /reg:$v > /dev/null 2>&1; done
./wine64 winecfg -v win7
timeout 2400 ./wine64 'Z:\home\ndp48.exe' /q /norestart > /home/net.in 2>&1
echo "net-'installed' $?" | tr -d "'"
./wineserver -w
./wine64 winecfg -v win10
./wine64 reg add 'HKCU\Software\Wine\DllOverrides' /v mscoree /d native /f > /dev/null
./wine64 reg query 'HKLM\Software\Microsoft\NET Framework Setup\NDP\v4\Full' /v Release
grep -a 'err:' /home/net.in | grep -a -v 'winediag\|waylanddrv\|udev\|winebth' | cut -c1-200 | tail -n 8
