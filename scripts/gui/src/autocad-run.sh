#!/bin/sh
# Starts AutoCAD's installer (autocadlic.steps) and keeps, in /home/cust.txt,
# what Wine says around the custom action that registers the licence. With
# ACAD_DEBUG=trace+msi,trace+process,trace+loaddll,trace+seh it says more, and
# takes twice the time.
cd /usr/lib/wine
# the services (where the installation runs) take the environment of whoever
# boots the prefix
./wineserver -k
./wineserver -w
export WINEDEBUG=-all,err+all,${ACAD_DEBUG:-trace+msi,trace+process,trace+seh,trace+winhttp}
./wine64 /home/AutoCAD_setup.exe 2>&1 | awk '
    /Handling custom action|MSI_ProcessMessageVerbatim|licRegister/ && /licRegister/ { n = 60000 }
    n > 0 || /InstHelper/ {
        n--
        if (!/MSI_(ParseSQL|View|Database|Record)|msiobj_release|msi_[gs]et_prop|MSIREG|MsiCloseHandle|alloc_msihandle|get_library_for|406d1388|40010006|4001000a/) { print; fflush() }
    }' > /home/cust.txt
