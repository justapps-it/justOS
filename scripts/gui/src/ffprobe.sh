#!/bin/sh
# Temporary: where Firefox stops on Adobe's sign-in page.
export MOZ_LOG=timestamp,sync,nsHttp:4,nsHostResolver:5,nsSocketTransport:4
export MOZ_LOG_FILE=/home/ff
firefox-esr 'https://ims-na1.adobelogin.com/ims/authorize?client_id=CreativeCloudInstallerWeb_v1_0&scope=openid%2CAdobeID&locale=en_US&redirect_uri=https%3A%2F%2Fauth.services.adobe.com%2Fen_US%2Fdeeplink.html' > /home/ff.out 2>&1 &
sleep 240
echo '== log files'
ls -l /home/ff*
cat /home/ff*.moz_log* 2>/dev/null > /home/ffall
echo '== lookups'
grep -a 'auth.services' /home/ffall | grep -a -i 'resolv\|lookup\|DNS' | head -n 8 | cut -c1-220
echo '== sockets and errors'
grep -a 'auth.services' /home/ffall | grep -a -i 'socket\|state\|fail\|error' | head -n 12 | cut -c1-220
echo '== last of them'
grep -a 'auth.services' /home/ffall | tail -n 8 | cut -c1-220
echo '== statuses'
grep -a -o 'HTTP/[0-9.]* [0-9][0-9][0-9]' /home/ffall | sort | uniq -c
echo ffprobe-done
