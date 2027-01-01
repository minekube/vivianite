# The tools of profile.sh. None of it is in a measurement
FROM debian:trixie-slim
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends linux-perf heaptrack iproute2 procps binutils && rm -rf /var/lib/apt/lists/*
