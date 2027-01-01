# Benchmarks: Vivianite, vialite and ViaProxy

[ViaProxy](https://github.com/ViaVersion/ViaProxy) is the program by RK_01 and the ViaVersion team that lets clients and servers of different versions play together,
[vialite](https://github.com/minekube/vialite) is ViaProxy compiled with GraalVM, and Vivianite does the same work in Rust. Here they get the same packets in the same container,
and everything is measured from outside. One command does all of it, on Linux or a Mac:

```bash
benchmarks/compare.sh --quick    # a trial of a few minutes, once the images are built. Not for publishing
benchmarks/compare.sh            # everything, about an hour and a half. The same command goes on after an interruption
```

It needs Docker with cgroup v2, 8 processors (4 for the proxy, 4 for the players), 8 GB, and [Bun](https://bun.sh). It builds Vivianite and the players from
this checkout, and downloads the others as they were released, with a checksum. `bun run.ts --help` lists the parts and the options. Everything it creates in Docker is called
`vivbench-run-*` and is removed at the end, except for the images.

## What is compared

| `system` | What it is |
|---|---|
| `vivianite` | The static program for Linux, which Gate downloads, in an empty image |
| `vivianite-glibc` | The other program for Linux, in the image of distroless. Only in the table about the two |
| `vialite` | 0.3.15 as it is released, without any option. A native image takes up to 80 % of the memory of its container for the heap |
| `vialite-tuned` | The same with half of the memory for the heap (`-Xmx1024m`). With 512 MB it only collects garbage when 100 players are there |
| `viaproxy` | ViaProxy 3.5.1 on Eclipse Temurin 25, with its own settings and those of the JVM |
| `viaproxy-tuned` | The same with half of the memory for the heap in place of a quarter, SerialGC, compact object headers, and without compression towards the client |

vialite 0.3.15 contains ViaProxy 3.5.1, and Vivianite is a port of the Via projects inside of it, so all of them know the same versions and translate alike.
`systems` in the results has all commands.

The [README](../README.md) compares `vivianite` with `viaproxy-tuned`, the original in Java, as that is the harder one of its two forms. [RESULTS.md](RESULTS.md) has all of them.

## The players

- **A real client was recorded on a real server** ([record.ts](record.ts)): the game as it is sold, without a screen, on the server of Mojang. It joins, walks back and forth between 40 mobs
  for a minute, and around it blocks change, people chat, and scoreboards, sounds and particles come and go.
- **That recording is played again for each player** by [`vivianite-load`](../crates/vivianite-load), on both sides of the proxy: it is the client and the server. The proxy gets the bytes that the real ones have sent, at the time
  at which they sent them. Only the names differ, and the keep-alive packets, which have the time in them.
- **Nobody judges what the proxies make of it here**, that is what the [comparison with Java](../docs/how-it-works.md) is for. But each client counts the packets that it gets until it stands in the world and in a whole round of the recording.
  If one system delivers over 1 % less or more in a round than the others, or 3 % in the join, the results stay a trial.
- **The main pair is a client of 1.21.4 on a server of 26.3.** The others are 1.8.9 on 26.4.1, across everything there is, and 26.3 on 1.8.8, a current client on an old server.
- **1.21.4 on 26.4.1 would be the nearer choice**, but there clients of 1.20.2 to 26.3 don't get into the world with ViaProxy 3.5.1, and so not with vialite 0.3.15 either, if the server compresses, as it does by default: the packet with which the client ends its login
  passes one step twice, and then also counts as the end of the configuration. We have seen that with the real game. So there would be nothing to compare.

The recordings aren't in the repository, as they contain parts of the game. `VIVIANITE_LAB=vivbench bun record.ts 1.21.4 26.3` makes one in a few minutes, after
`bun run join build` in [tools/real-clients](../tools/real-clients). With that you accept the [EULA of Minecraft](https://aka.ms/MinecraftEULA). `sha256` in the results says which one was played.

## What happens

1. The files of the image are taken out of the memory of the machine, as otherwise what an earlier container has read would be missing in the numbers.
2. The proxy starts with 4 processors and 2048 MB, and nobody plays for some seconds.
3. 20 players join, one after the other, and play for 30 seconds, as a JVM compiles most of its code when the first players come. Only the 15 seconds after that count.
4. With the main pair 80 more come and play for 15 seconds, and the next 15 count. Then all leave.

All of that is repeated three times with another order of the systems. First come all runs of the two that the README compares, then `viaproxy`, and then the others. The starts and the smallest containers are runs of their own.

**Who throws a player out gets a second chance**, whichever system it is. The reason is a race in ViaVersion: in a few of a hundred starts, one of its steps isn't loaded, and older clients can't join until the next start. `runs` has both, and RESULTS.md names it.

## What the numbers mean

MB are 1,000,000 bytes everywhere, also in the limits.

| `metric` | Meaning |
|---|---|
| `smallest_limit` | The smallest container in which all players stay, in every round, while the round trip takes at most twice as long as with 2048 MB, plus 20 ms, and Linux doesn't read the program from the disk all the time (250 pages in a second). `flags` are the heap that was best of 40, 55 and 70 % |
| `memory_idle`, `memory_playing`, `memory_left` | Memory of the container as `docker stats` shows it, without the files that the kernel can drop |
| `cpu_per_player_second` | Processor time of the container, for one player in one second |
| `round_trip_median`, `round_trip_p99` | From the server through the proxy to the client and back again: a keep-alive packet, twice a second for each player, among all others. It goes through the proxy twice |
| `join_median` | From the first packet of a client until the keep-alive after its whole join has come back. The first 20 come to a proxy that has just started |
| `ready`, `first_player` | From the start of the container until the port is open, and until the first player stands in the world |

**The heap of Java decides much of its memory.** A JVM takes what it is allowed to have before it cleans up, so `memory_playing` says more about the heap than about the need. That is why there are tuned ones, and why the
smallest container is the fairer number.

**The kernel of Docker on a Mac (OrbStack) doesn't count its own memory** for a container. There, sockets, page tables and stacks are calculated by [images/watch.sh](images/watch.sh), and the smallest containers are too good by that
amount, for all of them.

## On a rented server

[server.sh](server.sh) measures on a fresh Debian or Ubuntu with x86_64 and 16 processors in less than an hour, and copies the results back all the time. Nothing is built there, and it gets no source code:

```bash
benchmarks/server.sh pack
benchmarks/server.sh run root@<address> "Hetzner CCX43, 16 dedicated vCPUs (AMD EPYC), a shared host"
```

Two proxies are measured at the same time there (`lanes` in the results), each on 4 processors of its own, with 4 others for its players. They never have the same image, as they would share its files in memory. The most important numbers come first, so what is
there when somebody ends it can be used. If `results/tries/expected.json` is there, an earlier file, the search for the smallest containers begins with its numbers.

## The format of the results

`results/<date>-<machine>.json`, checked and explained in [results.ts](results.ts). For a table or a chart, `summary` is enough:

```json
{ "metric": "memory_playing", "unit": "MB", "system": "vivianite", "pair": "1.21.4-on-26.3", "players": 100, "median": 0, "min": 0, "max": 0, "runs": 3 }
```

`runs` has every single run, also those that failed, with the reason. **Only publish numbers of a file with `"status": "final"`**: everything of the main pair was measured at least three times for the two systems of the README, from a commit without local changes, and
all systems delivered the same packets. `missing` says what isn't there. Another pair is only shown if it is complete for these two, and a number of another system only if it has three runs.
`bun run build` in [docs/readme](../docs/readme) writes the tables and charts of [RESULTS.md](RESULTS.md) and of the README from the newest final file.

## What this doesn't tell

- All players play the same recording, so a processor finds more of their data in its cache than with real ones.
- It is a minute of walking. A fight, a large build or a modern lobby with thousands of entities is more.
- The clients don't react. If a proxy is late, they still send what the real one has sent at that time.
- Everything runs on one machine, without a network with its delay and losses. vialite, and ViaProxy with its own settings, also compress what goes to the client, as somebody far away would need it. Vivianite never does, as Gate stands between them.
- A JVM gets faster for minutes, and ours has run for one. [docs/performance.md](../docs/performance.md) says how much that changes.
- The players are ours, and so is one of the systems. They share no code for packets: the players only know frames and the numbers of the keep-alive packets, and take nothing but the names of the versions from the library.
- ViaProxy can do more than is used here: accounts, Bedrock, and versions that Vivianite doesn't know. A part of its memory and of its size is for that.
