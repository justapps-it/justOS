#!/bin/sh
# Starts AutoCAD's installer (autocadlic.steps) with Wine's traces of packages
# and programs, and keeps only those around the custom action that registers
# the licence, in /home/cust.txt.
cd /usr/lib/wine
export WINEDEBUG=-all,err+all,trace+msi,trace+process,trace+loaddll,trace+seh
./wine64 /home/AutoCAD_setup.exe 2>&1 | awk '
    /Handling custom action|MSI_ProcessMessageVerbatim|licRegister/ && /licRegister/ { n = 60000 }
    n > 0 {
        n--
        if (!/MSI_(ParseSQL|View|Database|Record)|msiobj_release|msi_[gs]et_prop|MSIREG|MsiCloseHandle|alloc_msihandle|get_library_for|406d1388|40010006|4001000a/) { print; fflush() }
    }' > /home/cust.txt
