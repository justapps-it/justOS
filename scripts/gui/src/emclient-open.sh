#!/bin/sh
# Installs /home/emclient.msixbundle with Wine's appinstaller and opens it;
# "say" prints what went wrong. For "gui-test" only.
cd /usr/lib/wine || exit 1
apps=/home/.wine/drive_c/Program\ Files/WindowsApps
case $1 in
install)
    WINEDEBUG=err+all,fixme-all,+appinstaller ./wine64 appinstaller 'Z:\home\emclient.msixbundle' > /home/em.in 2>&1
    echo "msix-exit=$?"
    ;;
open)
    exe=$(find "$apps" -iname MailClient.exe | head -n 1)
    echo "exe=$exe"
    WINEDEBUG=err+all,fixme-all,warn+combase ./wine64 start /unix "$exe" > /home/em.log 2>&1 &
    ;;
say)
    grep -a 'err:\|Unhandled' /home/em.in /home/em.log | grep -a -v 'winediag\|waylanddrv\|udev\|winebth' | cut -c1-200 | head -n 25
    ls "$apps"/*[eE][mM]*lient* | head -n 30
    ./wine64 tasklist | grep -i 'mail\|client'
    ;;
esac
