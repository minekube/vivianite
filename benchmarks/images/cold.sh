#!/bin/bash
# Takes the files of an image (/image) and of the folder of a proxy (/folder) out of the page cache, and only those.
# What an earlier container has read stays there and doesn't count for the next one, which then seems to need less.
# Writes how many MB of them were there before and are there now.
files() { find /image /folder -type f "$@" 2>/dev/null; }
cached() { files -size +0 -exec fincore --bytes --noheadings --output RES {} + | awk '{ sum += $1 } END { printf "%.1f", sum / 1e6 }'; }
before=$(cached)
files -exec dd if={} iflag=nocache count=0 status=none \;
echo "cached $before $(cached)"
