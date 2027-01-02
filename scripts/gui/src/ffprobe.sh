#!/bin/sh
# Temporary: where Firefox stops on Adobe's sign-in page.
export MOZ_LOG=timestamp,sync,nsHttp:4,nsHostResolver:5,nsSocketTransport:4
export MOZ_LOG_FILE=/home/ff
firefox-esr 'https://ims-na1.adobelogin.com/ims/authorize?client_id=CreativeCloudInstallerWeb_v1_0&scope=openid%2CAdobeID&locale=en_US&redirect_uri=https%3A%2F%2Fauth.services.adobe.com%2Fen_US%2Fdeeplink.html' > /home/ff.out 2>&1 &
sleep 240
echo '== log files'
ls -l /home/ff*
cat /home/ff*.moz_log* 2>/dev/null > /home/ffall
echo '== http3'
grep -a 'Http3\|neqo\|QUIC\|UDP\|Udp' /home/ffall | cut -c28-230 | head -n 14
echo '== http3 last'
grep -a 'Http3\|neqo\|QUIC\|UDP\|Udp' /home/ffall | cut -c1-230 | tail -n 8
echo '== errors'
grep -a 'rv=8\|reason=8\|NS_ERROR\|NS_BINDING' /home/ffall | cut -c28-230 | head -n 12
echo ffprobe-done
