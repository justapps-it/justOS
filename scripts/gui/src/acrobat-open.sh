#!/bin/sh
# Opens /home/paper.pdf in Acrobat Reader with Wine's channels in
# /home/acrobat.log, for why.sh. For "gui-test" only.
cd /usr/lib/wine || exit 1
export WINEDEBUG=err+all,warn+all,fixme+all,+seh,+loaddll,-heap,-font,-ver,-reg,-ntdll,-file,-sync,-msg,-win,-module
./wine64 start /unix "/home/.wine/drive_c/Program Files/Adobe/Acrobat DC/Acrobat/Acrobat.exe" 'Z:\home\paper.pdf' > /home/acrobat.log 2>&1 &
