#!/bin/sh
# The logs SketchUp's installer left, and what they say went wrong
# (sweep-sketchup.steps).
d=/home/.wine/drive_c
echo logs:
find $d/users $d/ProgramData $d/windows/temp -newer /home/sweep.sh -type f \( -iname '*.log' -o -iname '*.txt' \) 2>/dev/null | head -n 12 | tee /home/su.logs
while read -r f; do
    echo "== ${f##*/}"
    tr -d '\000\r' < "$f" | grep -a -i 'error\|fail\|exit code\|return code\|not supported\|require' | cut -c1-200 | tail -n 10
done < /home/su.logs
echo su-'end'
