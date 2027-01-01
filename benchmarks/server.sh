#!/bin/bash
# Measures on a fresh Debian or Ubuntu with x86_64, such as a rented one, in less than an hour. Everything is built before, so the
# machine gets no source code, and nothing of it can be reached from outside. On your own computer:
#   benchmarks/server.sh pack [--jobs 4]         builds the programs for it, and puts all it needs into target/bench/vivbench.tar.gz
#   benchmarks/server.sh run root@<address> "Hetzner CCX43, 16 dedicated vCPUs (AMD EPYC), a shared host" [options of run.ts]
# `run` sets it up, starts it, and copies the results to benchmarks/results every 20 seconds until it is done. The same command goes on
# after a lost connection. On the machine it is a service, which also goes on after a restart: journalctl -fu vivbench
# README.md says more. SSH_OPTIONS can have options for ssh, such as another key.
set -euo pipefail
cd "$(dirname "$0")"
built=$PWD/../target/bench
command=${1:-help}
shift || true
passed() { echo "$(date +%T) +$((SECONDS / 60)):$(printf %02d $((SECONDS % 60))) $*"; }
case $command in
pack)
  bun install --frozen-lockfile --silent
  bun run.ts build --for amd64 "$@"
  folder=$(mktemp -d)
  trap 'rm -rf "$folder"' EXIT
  mkdir -p "$folder/vivbench/benchmarks/results" "$folder/vivbench/target/bench"/{glibc,musl}/release
  cp -R ./*.ts package.json bun.lock tsconfig.json server.sh images sessions "$folder/vivbench/benchmarks/"
  [ ! -f results/tries/expected.json ] || cp results/tries/expected.json "$folder/vivbench/benchmarks/"
  cp "$built/amd64/built.json" "$folder/vivbench/target/bench/"
  cp "$built"/amd64/glibc/release/vivianite{,-load} "$folder/vivbench/target/bench/glibc/release/"
  cp "$built/amd64/musl/release/vivianite" "$folder/vivbench/target/bench/musl/release/"
  COPYFILE_DISABLE=1 tar --no-xattrs -czf "$built/vivbench.tar.gz" -C "$folder" vivbench
  ls -lh "$built/vivbench.tar.gz"
  ;;
run)
  host=$1 machine=$2
  shift 2
  read -ra more <<< "${SSH_OPTIONS:-}"
  # One connection for everything, and a lost one is noticed
  ssh=(ssh -o ServerAliveInterval=10 -o ServerAliveCountMax=3 -o ConnectTimeout=10 ${more[@]+"${more[@]}"} "$host")
  quoted=$(printf '%q ' "$machine" "$@")
  passed "sends $(du -h "$built/vivbench.tar.gz" | cut -f1)"
  until "${ssh[@]}" 'test -d vivbench || { rm -rf vivbench.new && mkdir vivbench.new && tar -xz -C vivbench.new && mv vivbench.new/vivbench vivbench && rmdir vivbench.new; }' < "$built/vivbench.tar.gz"; do sleep 3; done
  passed "sets it up"
  "${ssh[@]}" vivbench/benchmarks/server.sh prepare
  passed "measures"
  "${ssh[@]}" "vivbench/benchmarks/server.sh start $quoted"
  while :; do
    state=$("${ssh[@]}" 'systemctl is-active vivbench' 2>/dev/null) || true
    "${ssh[@]}" 'cd vivbench/benchmarks && journalctl -u vivbench -o cat > results/vivbench.log; tar -c results' 2>/dev/null | tar -x 2>/dev/null || true
    passed "$state, $(grep -c '^[0-9:]* [0-9] ' results/vivbench.log 2>/dev/null || true) runs, last: $(grep '^[0-9:]* [0-9] ' results/vivbench.log 2>/dev/null | tail -1)"
    # Without an answer it can still be running
    case $state in inactive | failed) break ;; esac
    sleep 20
  done
  mkdir -p results/tries && mv results/vivbench.log results/tries/
  tail -4 results/tries/vivbench.log
  ;;
prepare)
  export DEBIAN_FRONTEND=noninteractive
  passed "packages"
  apt-get update -qq
  apt-get install -y -qq --no-install-recommends docker.io docker-buildx unzip curl ca-certificates >/dev/null
  command -v bun >/dev/null || { curl -fsSL https://bun.sh/install | bash -s bun-v1.4.4 >/dev/null && ln -sf ~/.bun/bin/bun /usr/local/bin/bun; }
  passed "images"
  bun install --frozen-lockfile --silent
  bun run.ts images
  passed "is ready"
  ;;
start)
  machine=$1 file=results/$(date +%F)-linux-$(uname -m).json
  shift
  [ ! -f expected.json ] || set -- --expect expected.json "$@"
  # Only this service uses the names that begin with vivbench-run-, so what is there when it starts is left over
  # The same command again must not begin another file
  [ -f start.sh ] || cat > start.sh <<SCRIPT
#!/bin/bash
cd $(printf %q "$PWD")
docker ps -aq --filter name=vivbench-run- | xargs -r docker rm -f -v
docker network ls -q --filter name=vivbench-run- | xargs -r docker network rm
exec /usr/local/bin/bun run.ts scene start limits --lanes 2 --machine $(printf %q "$machine") --out $file $(printf '%q ' "$@")
SCRIPT
  chmod +x start.sh
  cat > /etc/systemd/system/vivbench.service <<UNIT
[Unit]
Description=Compares Vivianite, vialite and ViaProxy
After=docker.service
Requires=docker.service
StartLimitIntervalSec=0
[Service]
Environment=HOME=$HOME
ExecStart=$PWD/start.sh
Restart=on-failure
RestartSec=3
TimeoutStopSec=60
[Install]
WantedBy=multi-user.target
UNIT
  systemctl daemon-reload
  systemctl enable --quiet vivbench
  # It may already run, if only the connection was lost
  systemctl start vivbench
  ;;
*)
  sed -n '2,9p' "$0"
  exit 2
  ;;
esac
