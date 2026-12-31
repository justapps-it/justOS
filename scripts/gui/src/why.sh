#!/bin/sh
# why.sh NAME: what the thread that blocks the loader, or that crashed, did
# last in /home/NAME.log (run with SWEEP_DEBUG=+loaddll,+mscoree,+module,+seh).
# For "gui-test" only.
log=/home/$1.log
t=$(grep -a -o 'blocked by [0-9a-f]*' "$log" | head -n 1 | awk '{print $3}')
[ -n "$t" ] || t=$(grep -a -o 'Unhandled page fault.*thread [0-9a-f]*' "$log" | head -n 1 | grep -o '[0-9a-f]*$')
echo "why-thread $t"
grep -a 'Unhandled' "$log" | head -n 2 | cut -c1-200
grep -a 'loaddll.*: native' "$log" | grep -a -i -v 'windows\\\\system32\\\\[a-z]*140\|api-ms' | sed 's/.*Loaded //' | cut -c1-200 | tail -n 30
grep -a 'trace:msgbox' "$log" | cut -c1-300 | head -n 6
grep -a 'EXCEPTION handling' "$log" | cut -c1-300 | tail -n 15
echo why-calls
grep -a "^$t:" "$log" | grep -a -v 'THREAD_\|map_image\|get_ptr\|load_path\|LdrGetProcedureAddress\|RtlFindExport\|GetDllHandle\|get_load_order' | cut -c1-220 | tail -n 45
echo why-end
