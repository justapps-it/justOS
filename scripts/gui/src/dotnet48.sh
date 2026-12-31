#!/bin/sh
# Puts Microsoft's .NET Framework 4.8 (/home/ndp48.exe) in place of Wine Mono,
# as winetricks does. For "gui-test" only.
cd /usr/lib/wine || exit 1
export WINEDEBUG=err+all,fixme-all
# Wine Mono's entry (its list does not come down a pipe here).
for g in '{844FFFE4-801E-5614-B230-1A47C6191569}'; do ./wine64 uninstaller --remove "$g"; echo "removed $g $?"; done
./wineserver -w
for v in 32 64; do ./wine64 reg delete 'HKLM\Software\Microsoft\NET Framework Setup\NDP\v4' /f /reg:$v > /dev/null 2>&1; done
# 4.0 first, then 4.8 over it.
./wine64 winecfg -v winxp64
WINEDLLOVERRIDES=fusion=b timeout 2400 ./wine64 'Z:\home\ndp40.exe' /q /c:"install.exe /q" > /home/net40.in 2>&1
echo "net40 $?"
./wineserver -w
./wine64 winecfg -v win7
WINEDLLOVERRIDES=fusion=b timeout 2400 ./wine64 'Z:\home\ndp48.exe' /q /norestart > /home/net.in 2>&1
echo "net-'installed' $?" | tr -d "'"
./wineserver -w
./wine64 winecfg -v win10
./wine64 reg add 'HKCU\Software\Wine\DllOverrides' /v mscoree /d native /f > /dev/null
./wine64 reg query 'HKLM\Software\Microsoft\NET Framework Setup\NDP\v4\Full' /v Release
find /home/.wine/drive_c/users -iname '*Framework 4*.html' | head -n 2 | while read -r l; do tr -d '\000' < "$l" | sed 's/<[^>]*>/ /g' | grep -a -i 'error\|result\|fail\|block' | cut -c1-200 | tail -n 15; done
grep -a 'err:' /home/net.in | grep -a -v 'winediag\|waylanddrv\|udev\|winebth' | cut -c1-200 | tail -n 8
