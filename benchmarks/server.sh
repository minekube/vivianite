#!/bin/sh
# Measures on a fresh Debian or Ubuntu, such as a rented one, as a service: it survives a lost connection, and goes on by itself
# after an interruption or a restart of the machine. Needs root, and nothing of it can be reached from outside.
#   benchmarks/server.sh prepare      installs Docker and Bun, builds the programs and the images
#   benchmarks/server.sh start "Hetzner CCX43, 16 dedicated vCPUs (AMD EPYC), a shared host" [options of run.ts]
#   journalctl -fu vivbench           how far it is
#   systemctl disable --now vivbench  ends it
# It needs this checkout (also from a `git bundle`) and the folder sessions/, which record.ts makes. README.md says more.
set -eu
cd "$(dirname "$0")"
command=$1
shift
export DEBIAN_FRONTEND=noninteractive
case $command in
prepare)
  apt-get update -qq
  command -v docker >/dev/null || apt-get install -y -qq docker.io docker-buildx >/dev/null
  command -v unzip git curl rsync >/dev/null || apt-get install -y -qq unzip git curl rsync >/dev/null
  command -v bun >/dev/null || { curl -fsSL https://bun.sh/install | bash -s bun-v1.4.4 && ln -sf ~/.bun/bin/bun /usr/local/bin/bun; }
  bun install --frozen-lockfile --silent
  bun run.ts build --jobs "$(nproc)"
  ;;
start)
  machine=$1 out=results/$(date +%F)-linux-$(uname -m).json
  shift
  # Only this service uses the names that begin with vivbench-run-, so what is there when it starts is left over
  cat > /etc/systemd/system/vivbench.service <<UNIT
[Unit]
Description=Compares Vivianite, vialite and ViaProxy
After=docker.service
Requires=docker.service
StartLimitIntervalSec=0
[Service]
Environment=HOME=$HOME
WorkingDirectory=$PWD
ExecStartPre=/bin/sh -c 'docker ps -aq --filter name=vivbench-run- | xargs -r docker rm -f -v; docker network rm vivbench || true'
ExecStart=/usr/local/bin/bun run.ts scene start limits --machine "$machine" --out $out $*
Restart=on-failure
RestartSec=20
TimeoutStopSec=120
[Install]
WantedBy=multi-user.target
UNIT
  systemctl daemon-reload
  systemctl enable vivbench
  systemctl restart vivbench
  echo "It runs: journalctl -fu vivbench"
  ;;
*)
  sed -n '2,9p' "$0"
  exit 2
  ;;
esac
