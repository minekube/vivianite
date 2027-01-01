#!/bin/bash
# Runs next to the proxy, in its process and network namespaces but in a cgroup of its own, and writes a line per second.
#   watch.sh <id of the container of the proxy> <the one of the players>
# All memory in kB. `calculated` is what a kernel that doesn't count its own memory leaves out: page tables, 16 kB of
# stack for each thread, the buffers of the sockets (`ss -m`) and 4 kB for each open file (socket, inode, epoll).
# `refaults` are pages of 4 kB that were dropped for lack of memory and had to be read from the disk again.
group=$(find /cg -maxdepth 7 -type d -name "*$1*" | head -1)
players=$(find /cg -maxdepth 7 -type d -name "*$2*" | head -1)
[ -n "$group" ] && [ -n "$players" ] || { echo "no cgroup for $1" >&2; exit 1; }
echo "time current inactive_file kernel refaults oom_kill cpu_us periods full players_periods players_full rss calculated"
while [ -r /proc/1/status ] && [ -r "$group/memory.stat" ]; do
  # skmem:(r<read>,rb<limit>,t<sent>,tb<limit>,f<reserved>,w<queued>,o<options>,bl<backlog>,d<dropped>)
  buffers=$(ss -tuamnH | grep -o 'skmem:([^)]*' | awk -F'[(,]' '{ for (i = 2; i <= NF; i++) if ($i ~ /^(r|t|f|w|o|bl)[0-9]/) { sub(/^[a-z]+/, "", $i); s += $i } } END { printf "%d", s / 1024 }')
  files=(/proc/1/fd/*)
  busy=$(awk '{ value[$1] = $2 } END { print value["nr_periods"] + 0, value["nr_throttled"] + 0 }' "$players/cpu.stat" 2>/dev/null)
  cat "$group/memory.current" "$group/memory.stat" "$group/memory.events" "$group/cpu.stat" /proc/1/status 2>/dev/null |
    awk -v time="$(date +%s%3N)" -v buffers="$buffers" -v files="${#files[@]}" -v busy="${busy:-0 0}" '
      # The first one is memory.current. On x86, the status has lines with only a name as well
      NR == 1 { current = $1; next }
      { value[$1] = $2 }
      END { if (("usage_usec" in value) && ("VmRSS:" in value)) print time, int(current / 1024), int(value["inactive_file"] / 1024),
        int(value["kernel"] / 1024), value["workingset_refault_file"] + 0, value["oom_kill"] + 0, value["usage_usec"], value["nr_periods"] + 0, value["nr_throttled"] + 0, busy, value["VmRSS:"],
        value["VmPTE:"] + value["Threads:"] * 16 + buffers + files * 4 }'
  sleep 1
done
