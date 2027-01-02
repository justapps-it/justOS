#!/bin/sh
# Temporary: the URL protocols registered by Adobe's installer, and the
# desktop files justOS would open their links with.
cd /usr/lib/wine || exit 1
echo '== protocols'
./wine64 reg query HKCR /f 'URL Protocol' /s /v /e 2>/dev/null | grep -a 'HKEY' | grep -a -v -i 'http\|ftp\|mailto\|ms-' | head -n 20
echo '== desktop files'
ls /home/.local/share/applications/ /home/.local/share/applications/wine 2>/dev/null | grep -a -i 'protocol\|adobe\|aam' | head -n 20
grep -a -h 'Exec=\|MimeType=' /home/.local/share/applications/*protocol*.desktop 2>/dev/null | cut -c1-200 | head -n 10
echo '== the sign-in address'
grep -a -o 'https://[^ "]*adobelogin[^ "]*\|https://auth[^ "]*adobe[^ "]*' /home/cc.log | head -n 3 | cut -c1-300
echo cc-links-done
