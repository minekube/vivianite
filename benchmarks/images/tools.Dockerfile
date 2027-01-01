# The simulated players with their server, and what watches the proxy
# Another base than that of any system: files that are in use here could not be taken out of the page cache
# 12, as the fincore of 13 asks the kernel in a way that always says 0 for the files of an image, and cold.sh has to check what it did
FROM debian:bookworm-slim
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends iproute2 && rm -rf /var/lib/apt/lists/*
COPY vivianite-load /load
