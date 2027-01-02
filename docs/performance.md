# Performance: how to measure it, and what was tried

Rules that have paid off: measure before you change something, take the largest line of the profile, change one thing for each number, undo what brings nothing, and say what got worse.
The bytes stay those of Java. A change that alters a packet is a bug, however fast it is.

## Measure

All of it needs the recordings of `benchmarks/record.ts` in `benchmarks/sessions` ([how to make them](../benchmarks/README.md#the-players)) and Docker.

**The whole program, from outside:** `cd benchmarks && bun run.ts scene --systems vivianite --rounds 3 --out results/tries/<name>.json`, once before the change and once after it, in turns. Memory hardly differs from run to run. Processor time does
on a computer that does other things: on a Mac by a factor of two or three, as it has slow processors as well. Then only compare runs that took turns, or count work and not time.

**Where the time and the memory go:** `benchmarks/profile.sh` runs the real program with the players of the benchmark in a container.

```bash
CARGO_PROFILE_RELEASE_DEBUG=1 cargo build --release --locked -p vivianite-proxy -p vivianite-load    # for Linux, with target/bench/prof as the target
benchmarks/profile.sh heap 26.3-on-1.8.8 10 5      # heaptrack: who holds the memory at its highest point, and who asks for it most often
benchmarks/profile.sh cpu 1.8.9-on-26.4.1 20 15    # perf: which functions run
```

The first part of `heap` is the peak of all players together. Divide it by them: what stays below 50 KB for each isn't worth a change.

**Only the library, and whether the bytes are the same:** let the program write a record of a session (`record` in its config), and play it:

```bash
cargo run --release -p vivianite --example replay <record>          # its time, and a hash of everything that came out
cd tools/java-oracle && bun run oracle replay <record>              # whether Java says the same
```

The hash has to be the same before and after a change, and `cargo test --workspace --locked` has to pass.

## What it needs now

On an M4 Pro, in Docker, 1 January 2027. One run each, for the size and not for a table. [RESULTS.md](../benchmarks/RESULTS.md) has those.

| Client on server | Processor time per player and second | Most of it |
| --- | ---: | --- |
| 1.21.4 on 26.4.1 | 2 to 3 ms | The kernel with its sockets, unpacking what the server has compressed (14 %), looking up ids (6 %) |
| 1.8.9 on 26.4.1 | 5 ms | Unpacking (9 %), looking up ids (8 %), blocks of chunks (6 %) |
| 26.3 on 1.8.8 | 4 ms | Blocks that connect, which a server before 1.13 doesn't say (21 %), building palettes (12 %) |

With 20 players at once that is less than a tenth of one processor. Nothing in it is large anymore.

| Heap with 10 players at most | Before | Now | What it is now |
| --- | ---: | ---: | --- |
| 1.8.9 on 26.4.1 | 30.7 MB | 8.3 MB | The light of chunks, 3.8 MB |
| 26.3 on 1.8.8 | 70 to 80 MB | 42 MB | 16 MB are the join on its way to the client, 10 MB the sections with blocks that connect |

The container with 20 players, static program: 73 MB before and 20 MB now with 1.8.9 on 26.4.1, 117 MB and 46 MB with 26.3 on 1.8.8, and 4 MB with 1.21.4 on 26.4.1, where nothing has to be kept.

## Packets that are made to hurt

`cargo test --release -p vivianite --test hostile -- --nocapture --test-threads 1`, M4 Pro, 2 January 2027. Decisions 168 and 173 say why.

| What comes in | Before | Now |
| --- | --- | --- |
| 4 KB, one item with the same tag of 100,000 blocks 1,000 times | 100 MB out, 402 MB at once, 105 ms | Refused, 11 MB at once, 12 ms |
| 4,096 players with the same 16 letters (1.7) | 1.6 s | 6 ms |
| 2,000 of them get another name | 349 ms | 5 ms |
| 4,000 times spectator and back (1.7) | 76 MB at once, 465 ms | Refused, 10 MB at once, 1 ms |
| 4 KB, the own name 2,000 times in a team, with 1,000 players and teams (1.7) | 59 s | Refused, 165 ms |
| A mannequin 5,000 times in a team with a long prefix | 300 MB out, 602 MB at once | Refused, 17 MB at once, 4 ms |
| 50 KB, 5,000 skins for one mannequin | 901 MB out, 1.8 GB at once | Refused, 1 MB at once, 0.3 ms |
| A chunk in which every block connects to others, 172 KB | 5 to 7 ms | The same, nothing was changed |
| A chunk with 50,000 flower pots, 2.9 MB | 73 ms | The same, nothing was changed |

## In, and why it stays

| What | Why |
| --- | --- |
| The light of chunks is packed with LZ4 (`squeezed.rs`) | It was 85 % of the heap of a 1.8.9 client. Light is mostly the same number: a sixth is left. The time for a session is the same |
| Packets that wait for the end of the configuration are packed | A client since 1.20.2 on an older server lets its whole join wait, 1.6 MB. The limit still counts as in Java |
| Sections with blocks that connect are packed, except for the last eight | 768 bytes on average instead of 2048. The library needs 7 % more time for a client since 1.13 on a server before it |
| A buffer without bytes has no memory | Most connections wait most of the time |
| One state of zlib for each thread | 300 KB, and it is only used within a call |
| The allocator of musl for the static program | See below |

## Refused, and why

| Idea | Why not |
| --- | --- |
| Sections in cubes of 4×4×4 blocks, equal ones only once | 1567 bytes on average. LZ4 on the plain cells has 768 and is less code |
| A palette for each of those cubes | 994 bytes |
| LZ4 on the ids themselves | 1336 bytes, as the cells are packed better already |
| Room for the whole join before it is written to the client | 39.9 instead of 41.8 MB at the peak. The bytes themselves are what is large |
| Remember the last id while a palette is built | Within the noise, for the library alone |
| mimalloc in place of the allocators of musl and glibc | See below |
| A program at a fixed address with glibc, as the static one is | Would save the 0.7 MB that the system writes at the start. The addresses would be the same in each process then, and that is a protection |

## The allocator

Of the two programs for Linux, the static one has the allocator of musl. It is known as slow, so it was compared, with the container of 20 players (100 in the first line), one run each:

| Client on server | musl | glibc | musl with mimalloc | glibc with mimalloc |
| --- | ---: | ---: | ---: | ---: |
| 1.21.4 on 26.4.1, 100 players | 11 MB | 20 MB | 55 MB | 59 MB |
| Nobody yet | 1.3 MB | 2.2 MB | 7.7 MB | 8.8 MB |
| 1.8.9 on 26.4.1 | 20 MB | 33 MB | 54 MB | not measured |
| 26.3 on 1.8.8 | 46 MB | 142 MB | not measured | not measured |
| The same, when they have left | 3 MB | 119 MB | not measured | not measured |
| Processor time, 1.21.4 on 26.4.1, 100 players | 2.0 ms | 1.7 ms | the computer was too busy to say | the same |

musl gives back what nobody uses, glibc keeps it for each thread. That costs 0.3 ms of processor time per player and second, and no player notices it. So the static program is the better one where memory counts, and no other allocator is worth its code.
jemalloc wasn't tried: there is too little left to win.

## Open

- **A join of a client since 1.20.2 on a server before that is the largest peak**, about 1.6 MB for each player who joins in the same moment, until the client has taken it.
- **Programs that are larger need more memory when nobody plays**, as the system reads them in pieces of 64 KB. With TLS for the telemetry it became 0.4 MiB more, although none of it runs.
