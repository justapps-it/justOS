#!/bin/sh
# Temporary: keeps the address, then opens it as usual.
printf '%s\n' "$1" >> /home/url.txt
exec firefox-esr "$1"
