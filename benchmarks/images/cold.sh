#!/bin/bash
# Takes the files of an image (/image) out of the page cache, and only those.
# What an earlier container has read stays there and doesn't count for the next one, which then seems to need less.
# Writes how many MB of them were there before and are there now.
set -euo pipefail
# How many bytes of each file are there, and its name
sizes() { find /image -type f -size +0 -exec fincore --bytes --noheadings --raw --output RES,FILE {} +; }
cached() { sizes | awk '{ sum += $1 } END { if (!NR) exit 1; printf "%.1f", sum / 1e6 }'; }
before=$(cached)
sizes | while read -r size name; do
  [ "$size" = 0 ] || dd if="$(printf %b "$name")" iflag=nocache count=0 status=none
done
after=$(cached)
echo "cached $before $after"
