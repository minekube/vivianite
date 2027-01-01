<!-- Written by docs/readme/build.ts, don't change it by hand -->
# Vivianite and Via on Java in numbers

All numbers behind the short table in the [README](../README.md). What is compared, what each number means, what they don't tell and how to repeat them is in [README.md](README.md) here.

Measured on 2027-01-01 on Hetzner CCX43, 16 dedicated vCPUs (AMD EPYC), a shared host: AMD EPYC-Milan Processor, 16 processors, 61 GB, Ubuntu 24.04.5 LTS, 6.8.0-163-generic. Each proxy had 4 processors and 2,048 MB, and 2 were measured at the same time, each on processors of its own. Vivianite is the commit `130a17679`. [Every single run](results/2027-01-01-linux-x86_64.json)

Less is better everywhere. All numbers are the median of at least three runs, with the lowest and the highest. Java takes the heap that it is allowed to have, so the smallest container says more about what is needed than the memory does.

## 1.21.4 on 26.3

To join, a player gets 4,331 packets (2.6 MB) from the server, and then 193 in a second (46 KB). The client sends 39.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../docs/images/numbers-dark.svg">
    <img src="../docs/images/numbers-light.svg" alt="Vivianite and Via on Java in numbers with 100 players, see the table below" width="640">
  </picture>
</p>

|  | Vivianite | ViaProxy, tuned | ViaProxy |
| --- | ---: | ---: | ---: |
| Smallest container for 20 players | 12 MB | 512 MB with `-Xmx281m` | see tuned |
| Smallest container for 100 players | 16 MB | 640 MB with `-Xmx352m` | see tuned |
| Memory before anybody plays | 5.6 MB | 482 MB (469 to 488 MB) | 541 MB (529 to 544 MB) |
| Memory with 20 players | 14 MB | 566 MB (561 to 581 MB) | 718 MB (709 to 737 MB) |
| Memory with 100 players | 19 MB | 609 MB (608 to 640 MB) | 813 MB (792 to 818 MB) |
| Memory when all 100 have left | 12 MB | 609 MB (604 to 633 MB) | 812 MB (792 to 817 MB) |
| Processor time per player and second, 20 players | 4.1 ms (4 to 4.1 ms) | 7.8 ms (7.6 to 7.9 ms) | 14 ms |
| Processor time per player and second, 100 players | 4 ms (4 to 4.1 ms) | 6.2 ms | 13 ms (13 to 14 ms) |
| Round trip through the proxy, 20 players | 1.2 ms | 1.1 ms | 1.3 ms (1.1 to 1.3 ms) |
| Round trip through the proxy, 100 players | 1.2 ms (1.1 to 1.2 ms) | 1.2 ms (1.1 to 1.2 ms) | 1.3 ms (1.2 to 1.3 ms) |
| The slowest 1 % of the round trips, 20 players | 4.1 ms (3.5 to 4.1 ms) | 2.9 ms (2.4 to 3.2 ms) | 5.7 ms (4 to 8.1 ms) |
| The slowest 1 % of the round trips, 100 players | 2.8 ms (2.8 to 3.1 ms) | 3.2 ms (2.8 to 3.2 ms) | 14 ms (13 to 14 ms) |
| Until a player stands in the world, 20 players | 141 ms (134 to 141 ms) | 114 ms (113 to 114 ms) | 389 ms (374 to 395 ms) |
| Until a player stands in the world, 100 players | 127 ms (126 to 130 ms) | 93 ms (93 to 95 ms) | 388 ms (378 to 413 ms) |
| From the start until the port is open | 124 ms (114 to 130 ms) | 3 s | 2.8 s (2.8 to 2.9 s) |
| From the start until somebody plays | 284 ms (273 to 292 ms) | 4.3 s (4.2 to 4.3 s) | 4.1 s (4.1 to 4.2 s) |
| Size of the program | 13 MB | 53 MB | 53 MB |

Both forms of ViaProxy are the original Via on Java. The tuned one is in the README and in the picture.

## 26.3 on 1.8.8

To join, a player gets 2,013 packets (0.8 MB) from the server, and then 112 in a second (13 KB). The client sends 38.

|  | Vivianite | ViaProxy, tuned |
| --- | ---: | ---: |
| Memory before anybody plays | 5.6 MB | 469 MB (469 to 470 MB) |
| Memory with 20 players | 57 MB | 1,314 MB (1,311 to 1,321 MB) |
| Memory when all 20 have left | 15 MB (14 to 15 MB) | 1,315 MB (1,311 to 1,323 MB) |
| Processor time per player and second, 20 players | 5.7 ms (5.5 to 5.8 ms) | 9.3 ms (9 to 9.8 ms) |
| Round trip through the proxy, 20 players | 1.2 ms (1.1 to 1.3 ms) | 1.1 ms (1.1 to 1.2 ms) |
| The slowest 1 % of the round trips, 20 players | 9.5 ms (7.4 to 9.7 ms) | 3.5 ms (3.4 to 3.6 ms) |
| Until a player stands in the world, 20 players | 331 ms (330 to 333 ms) | 252 ms (248 to 261 ms) |

## 1.8.9 on 26.4.1

To join, a player gets 3,089 packets (2.9 MB) from the server, and then 176 in a second (52 KB). The client sends 20.

|  | Vivianite | ViaProxy, tuned |
| --- | ---: | ---: |
| Memory before anybody plays | 5.5 MB | 464 MB (460 to 474 MB) |
| Memory with 20 players | 31 MB (31 to 32 MB) | 805 MB (798 to 806 MB) |
| Memory when all 20 have left | 14 MB | 807 MB (800 to 810 MB) |
| Processor time per player and second, 20 players | 6.7 ms (6.5 to 7 ms) | 8.4 ms (8.2 to 9.2 ms) |
| Round trip through the proxy, 20 players | 1.2 ms (1.2 to 1.3 ms) | 1.3 ms (1.2 to 1.3 ms) |
| The slowest 1 % of the round trips, 20 players | 6.7 ms (6.5 to 7.1 ms) | 3.8 ms (2.5 to 4.5 ms) |
| Until a player stands in the world, 20 players | 320 ms (319 to 324 ms) | 258 ms (247 to 263 ms) |

## The two programs for Linux

Gate downloads the static one, which runs everywhere. It is the one in all tables above.

|  | Static, with musl | With glibc |
| --- | ---: | ---: |
| Memory before anybody plays | 5.6 MB | 8.4 MB |
| Memory with 20 players | 14 MB | 22 MB |
| Memory with 100 players | 19 MB | 28 MB (27 to 28 MB) |
| Memory when all 100 have left | 12 MB | 27 MB |
| Processor time per player and second, 20 players | 4.1 ms (4 to 4.1 ms) | 2.9 ms (2.9 to 3 ms) |
| Processor time per player and second, 100 players | 4 ms (4 to 4.1 ms) | 2.6 ms (2.6 to 2.7 ms) |
| Round trip through the proxy, 20 players | 1.2 ms | 1.1 ms (1.1 to 1.3 ms) |
| Round trip through the proxy, 100 players | 1.2 ms (1.1 to 1.2 ms) | 1.2 ms (1.1 to 1.2 ms) |
| The slowest 1 % of the round trips, 20 players | 4.1 ms (3.5 to 4.1 ms) | 3 ms (2.6 to 4.1 ms) |
| The slowest 1 % of the round trips, 100 players | 2.8 ms (2.8 to 3.1 ms) | 2.2 ms (2.2 to 2.3 ms) |
| Until a player stands in the world, 20 players | 141 ms (134 to 141 ms) | 58 ms (58 to 59 ms) |
| Until a player stands in the world, 100 players | 127 ms (126 to 130 ms) | 58 ms (57 to 59 ms) |
| From the start until the port is open | 124 ms (114 to 130 ms) | 121 ms (119 to 126 ms) |
| From the start until somebody plays | 284 ms (273 to 292 ms) | 192 ms (187 to 195 ms) |
| Size of the program | 13 MB | 13 MB |

## What was started

- `vivianite`, this commit, static with musl: `/vivianite --config /config.json`
- `vivianite-glibc`, this commit, with glibc: `/vivianite --config /config.json`
- `viaproxy`, 3.5.1, Java 25: `java -jar /viaproxy.jar cli --bind-address 0.0.0.0:25565 --target-address <server> --target-version "<version>" --auth-method NONE --proxy-online-mode false`
- `viaproxy-tuned`, 3.5.1, Java 25: `java -XX:+UseSerialGC -XX:+UseCompactObjectHeaders -Xmx1024m -jar /viaproxy.jar cli --bind-address 0.0.0.0:25565 --target-address <server> --target-version "<version>" --auth-method NONE --proxy-online-mode false --compression-threshold=-1`
