#!/bin/bash
converter_cpu_cap=$(ulimit -t)
if [[ "$converter_cpu_cap" == unlimited ]] || (( converter_cpu_cap > 600 )); then
    ulimit -t 600 || exit 1
fi
if [[ "${1-}" != "-b" ]]; then
    exec /home/idlewile/.local/opt/ngspice-47/bin/ngspice "$@"
fi
TIMEFORMAT='%U %S'
{ time /home/idlewile/.local/opt/ngspice-47/bin/ngspice "$@" 2>child-stderr.txt; } 2>child-cpu.txt
status=$?
cat child-stderr.txt >&2
printf '%s\n' "$status" >child-status.txt
exit "$status"
