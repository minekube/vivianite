#!/bin/bash
# What the real program does and holds under the load of the benchmark, by place in the code. docs/performance.md says how to read it.
#   profile.sh <cpu|heap> <pair> <players> [seconds]
# Needs target/bench/prof/release, the program and the players with CARGO_PROFILE_RELEASE_DEBUG=1, and the image of profile.Dockerfile.
set -eu
cd "$(dirname "$0")"
what=$1 pair=$2 players=$3 seconds=${4:-20} built=$PWD/../target/bench
mkdir -p "$built/profiles"
echo "{\"backends\":[{\"name\":\"lab\",\"address\":\"127.0.0.1:25566\",\"bind\":\"127.0.0.1:25565\",\"version\":\"${pair#*-on-}\"}]}" > "$built/profile.json"
docker build -q -t vivbench-profile -f images/profile.Dockerfile images >/dev/null
docker run --rm --name vivbench-run-profile --cpus 6 -m 4g --privileged --ulimit nofile=65536 -e what="$what" -e seconds="$seconds" \
  -v "$built/prof/release:/bin-prof:ro" -v "$built/profile.json:/config.json:ro" -v "$PWD/sessions:/sessions:ro" -v "$built/profiles:/out" vivbench-profile bash -c '
  play() { /bin-prof/vivianite-load play --session "/sessions/'"$pair"'" --proxy 127.0.0.1:25565 --listen 127.0.0.1:25566 --steps "'"$players"':$1:$seconds" --rest 1; }
  if [ "$what" = heap ]; then
    rm -f /tmp/heap*
    heaptrack -o /tmp/heap /bin-prof/vivianite --config /config.json > /dev/null 2>&1 &
    play 5 | tail -3
    pkill -INT -x vivianite || true
    pkill -INT -f "^/bin-prof/vivianite " || true
    wait || true
    for kind in peak allocations; do heaptrack_print -f /tmp/heap* -p 0 -a 0 -T 0 -F /tmp/$kind --flamegraph-cost-type $kind > /tmp/said; c++filt < /tmp/$kind > /out/heap-$kind.txt; done
    grep "^total\|^peak\|^calls\|^temp" /tmp/said
  else
    /bin-prof/vivianite --config /config.json & 
    pid=$!
    play 10 > /tmp/log &
    until grep -q "\"begin\"" /tmp/log; do sleep 0.2; done
    perf record -q -F 999 -e cpu-clock -g --call-graph fp -p $pid -o /tmp/perf.data -- sleep "$seconds" 2>/dev/null
    perf report -i /tmp/perf.data --no-children -g none --percent-limit 0.4 --stdio 2>/dev/null | c++filt > /out/cpu.txt
    perf report -i /tmp/perf.data --children -g none --percent-limit 1.5 --stdio 2>/dev/null | c++filt > /out/cpu-all.txt
    wait %2 || true; tail -3 /tmp/log | head -1
    kill $pid
  fi'
if [ "$what" = heap ]; then bun stacks.ts "$built/profiles/heap-peak.txt" MB; bun stacks.ts "$built/profiles/heap-allocations.txt" calls
else head -70 "$built/profiles/cpu.txt" | cut -c1-170; fi
