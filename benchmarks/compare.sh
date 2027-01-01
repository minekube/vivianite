#!/bin/sh
# Compares Vivianite, vialite and ViaProxy with one command, on Linux or a Mac with Docker. README.md says what it measures.
#   benchmarks/compare.sh --quick     a trial of a few minutes, once the images are built
#   benchmarks/compare.sh             everything, see README.md for how long. The same command goes on after an interruption
#   benchmarks/compare.sh --help
cd "$(dirname "$0")" || exit
command -v docker >/dev/null || { echo "Docker is missing: https://docs.docker.com/get-started/get-docker/" >&2; exit 1; }
docker info >/dev/null 2>&1 || { echo "Docker doesn't run, or you may not use it" >&2; exit 1; }
command -v bun >/dev/null || { echo "Bun is missing: curl -fsSL https://bun.sh/install | bash" >&2; exit 1; }
bun install --frozen-lockfile --silent && exec bun run.ts "$@"
