#!/bin/sh
# winsweep.sh NAME FILE [SWITCH...]: installs /home/FILE in Wine as an
# unattended installer (an .msi by msiexec), then opens the shortcut it left
# in the Start menu, or on the desktop. Says what it did on the serial port:
# "NAME-installed <exit status>", "NAME-opened <shortcut>". SWEEP_DEBUG has
# more of Wine's channels for what it opens.
name=$1 file=$2
shift 2
cd /usr/lib/wine || exit 1
# This file is for "gui-test" only: the servers of the program before go away.
./wineserver -k
sleep 3
links() {
    find /home/.wine/drive_c/users /home/.wine/drive_c/ProgramData -name '*.lnk' 2>/dev/null | sort
}
links > /home/links.before
export WINEDEBUG=err+all,fixme-all
# As justOS starts a program for its user (rootfs/usr/bin/wine).
export WINE_MSI_KEEP_UNPATCHED=1
# By what the file is, not by its name: winget's downloads may be any kind.
case $(head -c 4 "/home/$file" | od -An -tx1 | tr -d ' \n') in
d0cf11e0) timeout 1500 ./wine64 msiexec /i "Z:\\home\\$file" /qn "$@" > "/home/$name.in" 2>&1 ;;
504b0304) timeout 1500 ./wine64 appinstaller "Z:\\home\\$file" > "/home/$name.in" 2>&1 ;;
*) timeout 1500 ./wine64 "Z:\\home\\$file" "$@" > "/home/$name.in" 2>&1 ;;
esac
echo "$name-installed $?"
sleep 10
links > /home/links.after
comm -13 /home/links.before /home/links.after > /home/links.new
cat /home/links.new
# Not its uninstaller, manuals or updater; the Start menu's before the desktop's.
others='command prompt|uninst|help|manual|documentation|handbook|readme|website|on the web|update|licen|eula|release|config|repair|safe mode|disinst|recovery|log viewer|changelog|faq|donate|printer|pdfsaver'
menu=$(grep -v -i -E "$others" /home/links.new | grep -i 'start menu')
# The one with the program's own name, if there is.
link=$(printf '%s\n' "$menu" | grep -i "$name[^/]*[.]lnk\$" | awk '{ print length($0) " " $0 }' | sort -n | head -n 1 | cut -d' ' -f2-)
[ -n "$link" ] || link=$(printf '%s\n' "$menu" | head -n 1)
[ -n "$link" ] || link=$(grep -v -i uninst /home/links.new | head -n 1)
if [ -z "$link" ]; then
    echo "$name-opened nothing"
    grep -v 'winediag\|:fixme:\|waylanddrv' "/home/$name.in" | cut -c1-200 | tail -n 25
    exit 1
fi
# What the installer opened by itself goes first.
./wineserver -k
sleep 3
export WINEDEBUG=err+all,fixme-all,warn+combase${SWEEP_DEBUG:+,$SWEEP_DEBUG}
./wine64 start /unix "$link" > "/home/$name.log" 2>&1 &
echo "$name-opened $link"
