#!/bin/sh
# What TreeSize itself called before it failed: only its own calls (not those
# of Wine's DLLs, which return into ret=6f...), on the thread that fails.
L=/home/treesize.log
T=$(grep -a -m1 'addr=[0-9A-F]* (TreeSizeFree.exe+00580' $L | cut -d: -f1)
echo "thread $T"
awk '/\(TreeSizeFree.exe\+00580/{exit} {print}' $L | grep -a "^$T:" > /home/before.log
grep -a 'SHGetImageList\|SHGetFileInfo' /home/before.log | cut -c1-200 | tail -n 8
echo calls
grep -a ':Call \|:trace:shell' /home/before.log |
    grep -a -v 'ret=6f\|CriticalSection\|Heap\|Tls\|LastError\|Interlocked\|MulDiv' | cut -c1-170 | tail -n 70
