#!/bin/sh
# The last things Camtasia did before its message box (sweep-camtasia-cert.steps).
log=/home/camtasia.log
# The startup checks are native: what the main thread asked Wine for and did
# not get, before its box.
line=$(grep -a -n -m1 'trace:msgbox' $log)
th=$(echo "$line" | sed 's/^[0-9]*://;s/:.*//')
head -n "${line%%:*}" $log | grep -a "^$th:" > /home/cam.main
echo missing:
grep -a ':fixme:\|:err:' /home/cam.main | grep -a -v 'waylanddrv\|:msgbox\|:ole:' |
    sed 's/^[0-9a-f]*://' | awk '{k=$1; if (!seen[k]++) print}' | cut -c1-190 | head -n 20
echo absent:
grep -a 'load_dll Failed\|not found for class\|no class object\|0x80040154\|c0000135\|CoCreateInstance\|CoGetClassObject' /home/cam.main |
    grep -a -v '\.dll\.dll\|aot-cache\|resources' | sed 's/^[0-9a-f]*://' | awk '!seen[$0]++' | cut -c1-200 | tail -n 14
# Its own methods: the last ones entered and left.
# What came just before it decided that startup had failed.
echo methods:
l=$(grep -a -n -m1 'ENTER:.*StartupExceptionHandler:\(BuildGeneral\|ShowError\|Handle\|Log\)' $log | cut -d: -f1)
echo "handler at line $l of $(wc -l < $log)"
head -n "${l:-1}" $log | grep -a 'EXCEPTION handling' | grep -a -v 'Pkcs12\|private key\|read certificate\|resources' |
    sed 's/^.*EXCEPTION handling: //' | cut -c1-230 | uniq | tail -n 5
# Inside CreateNativeInterop, which is what fails.
echo inside:
a=$(grep -a -n -m1 'ENTER:.*AppInitializer:CreateNativeInterop' $log | cut -d: -f1)
sed -n "${a:-1},${l:-1}p" $log | grep -a 'EXCEPTION handling\|ENTER:\|LEAVE:' |
    grep -a -v 'Pkcs12\|private key\|read certificate\|StartupExceptionHandler\|Dictionary\|Strings\|EqualityComparer\|System\.Collections' |
    sed 's/^\[[^]]*\] *//;s/)(.*/)/' | uniq | tail -n 24 | cut -c1-210
# The text the startup checker's library holds about what it checks.
echo strings:
d='/home/.wine/drive_c/Program Files/TechSmith/Camtasia'
f=$(grep -a -l 'NativeStartupChecker' "$d"/*.dll | head -n 4)
echo "$f" | sed 's|.*/||' | tr '\n' ' '
echo
grep -a -l 'NativeStartupChecker' "$d"/*.dll | while read -r x; do
    tr -d '\000' < "$x" | tr -c '[:print:]' '\n' |
        grep -a -i 'startupcheck\|StartupChecker\|DirectX\|feature level\|Media Foundation\|Media Feature\|not supported\|minimum requirement\|graphics card\|does not meet' |
        cut -c1-150
done | awk '!seen[$0]++' | head -n 30
echo cam-'end'
