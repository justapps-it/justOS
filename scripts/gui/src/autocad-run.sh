#!/bin/sh
# Starts AutoCAD's installer (autocadlic.steps) with Wine's traces of packages
# and programs, and keeps only those around the custom action that registers
# the licence, in /home/cust.txt.
cd /usr/lib/wine
export WINEDEBUG=-all,err+all,trace+msi,trace+process,trace+loaddll,trace+seh
./wine64 /home/AutoCAD_setup.exe 2>&1 | awk '/licRegister/ { n = 3000 } n > 0 { n--; print; fflush() }' > /home/cust.txt
