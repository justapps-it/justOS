#!/bin/sh
# Temporary: how the sign-in page is meant to come back to the installer.
echo '== the sign-in address, by parameter'
grep -a adobe /home/url.txt | head -n 1 | tr '?&' '\n\n' | grep -a -i -v 'state=\|code_challenge=' | cut -c1-200
echo cc-links-done
