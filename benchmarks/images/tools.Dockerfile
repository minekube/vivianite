# The simulated players with their server, and what watches the proxy
# Another base than that of any system: files that are in use here could not be taken out of the page cache
FROM debian:trixie-slim
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends iproute2 && rm -rf /var/lib/apt/lists/*
COPY vivianite-load /load
