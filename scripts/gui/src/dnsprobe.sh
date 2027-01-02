#!/bin/sh
# Temporary: does justOS resolve and fetch Adobe's sign-in hosts?
cat /etc/resolv.conf
for h in ims-na1.adobelogin.com auth.services.adobe.com www.google.com; do
    echo "== $h"
    t=$(date +%s); timeout 60 getent ahosts $h | head -n 3; echo "ahosts status $? after $(($(date +%s) - t))s"
    t=$(date +%s); timeout 60 getent ahostsv4 $h | head -n 1; echo "v4 after $(($(date +%s) - t))s"
done
command -v curl wget
timeout 90 curl -sS -o /dev/null -w 'http %{http_code} dns %{time_namelookup} total %{time_total}\n' https://auth.services.adobe.com/en_US/deeplink.html
echo dnsprobe-done
