<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/header-dark.svg">
    <img src="docs/images/header-light.svg" alt="Vivianite: Minecraft 1.7 to 26.4 on one server. ViaVersion, ported to Rust." width="960">
  </picture>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/players-1.7.2_to_26.4.1-0f7f86?style=flat-square" alt="Players with Minecraft 1.7.2 to 26.4.1">
  <img src="https://img.shields.io/badge/servers-1.8_to_26.4.1-d9691e?style=flat-square" alt="Servers with Minecraft 1.8 to 26.4.1">
  <a href="#license"><img src="https://img.shields.io/badge/license-GPL--3.0-59636e?style=flat-square" alt="GPL 3.0 license"></a>
</p>

**Let players join with the version they have.** Vivianite stands between your proxy and your Minecraft server and translates, so a player with 1.8
and one with 26.4 meet in the same world. It is [ViaVersion](https://github.com/ViaVersion/ViaVersion), [ViaBackwards](https://github.com/ViaVersion/ViaBackwards)
and [ViaRewind](https://github.com/ViaVersion/ViaRewind), ported to Rust: the same translation, byte by byte, in one small program that needs no Java.

<p align="center">
  <a href="https://connect.minekube.com/vivianite/">Website</a> · <a href="https://connect.minekube.com/vivianite/overview">Docs</a> · <a href="#quick-start">Quick start</a> · <a href="#what-works">What works</a> · <a href="benchmarks/RESULTS.md">Benchmarks</a> · <a href="docs/how-it-works.md">How it works</a> · <a href="https://minekube.com/discord">Discord</a>
</p>

<p align="center">
  <a href="https://connect.minekube.com/gate/multi-version"><img src="docs/images/get-gate.svg" alt="Turn it on in Gate, it is built in" width="142"></a>
  <a href="https://github.com/minekube/vivianite/pkgs/container/vivianite"><img src="docs/images/get-container.svg" alt="The container for amd64 and arm64" width="142"></a>
  <br>
  <a href="https://github.com/minekube/vivianite/releases/latest/download/vivianite-linux-amd64-musl"><img src="docs/images/get-linux-amd64.svg" alt="Download the program for Linux on amd64" width="142"></a>
  <a href="https://github.com/minekube/vivianite/releases/latest/download/vivianite-linux-arm64-musl"><img src="docs/images/get-linux-arm64.svg" alt="Download the program for Linux on arm64" width="142"></a>
  <a href="https://github.com/minekube/vivianite/releases/latest/download/vivianite-windows-amd64.exe"><img src="docs/images/get-windows.svg" alt="Download the program for Windows" width="142"></a>
  <a href="https://github.com/minekube/vivianite/releases/latest/download/vivianite-darwin-arm64"><img src="docs/images/get-macos.svg" alt="Download the program for macOS on Apple processors" width="142"></a>
</p>

<p align="center">
  Linux with glibc: <a href="https://github.com/minekube/vivianite/releases/latest/download/vivianite-linux-amd64">amd64</a>, <a href="https://github.com/minekube/vivianite/releases/latest/download/vivianite-linux-arm64">arm64</a> · <a href="https://github.com/minekube/vivianite/releases/latest">All files of the latest release</a> · <a href="https://github.com/minekube/vivianite/releases/latest/download/SHA256SUMS">Checksums</a>
</p>

https://github.com/user-attachments/assets/8106ebad-3531-4a60-80f4-1b3f9224afae

## Why Vivianite

- **It is small.** Without players it needs about 6 MB, so one can stand in front of each server. There is no heap size to choose.
- **It is one file.** Start it on Linux, macOS or Windows, or let [Gate](https://connect.minekube.com/gate/multi-version) do that, which has it built in from 0.89.0 on.
- **It is still ViaVersion.** Every rule comes from the Java source of these projects, and most of the Rust is [generated from it](docs/how-it-works.md#rust-that-java-wrote).
  Nobody guessed what a packet should look like.
- **It is proven against the original.** The running Java gets the same packets, and has to give the same bytes, for each of the 102 steps between two versions.
  [Real game clients](#real-clients-not-only-tests) played on real servers as well, and Java agrees with every byte of these sessions.
- **It expects the worst.** Every length, count and depth from the network has a limit, and our checks refuse code that could panic, apart from a few places that are marked.

<!-- numbers:start - written by docs/readme/build.ts -->
## 100 players in 16 MB

A container with 16 MB of memory is enough for 100 players in our benchmark. Via on Java needs 640 MB, with the best heap we found.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/smallest-dark.svg">
    <img src="docs/images/smallest-light.svg" alt="The smallest container for 100 players, see the table below" width="640">
  </picture>
</p>

|  | Vivianite | Via on Java |
| --- | ---: | ---: |
| **Smallest container for 20 players** | **12&nbsp;MB** | **512&nbsp;MB** |
| **Smallest container for 100 players** | **16&nbsp;MB** | **640&nbsp;MB** |
| Memory before anybody plays | 5.6&nbsp;MB | 482&nbsp;MB |
| Memory, 100 players | 19&nbsp;MB | 609&nbsp;MB |
| Processor time per player and second, 100 players | 4&nbsp;ms | 6.2&nbsp;ms |
| Round trip through the proxy, 100 players | 1.2&nbsp;ms | 1.2&nbsp;ms |
| The slowest 1 % of them, 100 players | 2.8&nbsp;ms | 3.2&nbsp;ms |
| Until a player stands in the world, 100 players | 127&nbsp;ms | 93&nbsp;ms |
| From the start until somebody plays | 284&nbsp;ms | 4.3&nbsp;s |
| Size of the program | 13&nbsp;MB | 53&nbsp;MB |

Less is better. Clients of 1.21.4 play on a server of 26.3: what a real client and a real server said was recorded, and is played again for each player. Each proxy has 4 processors and, except in the first two rows, 2,048 MB. Via on Java is [ViaProxy](https://github.com/ViaVersion/ViaProxy) 3.5.1 on Java 25, which has the original ViaVersion, ViaBackwards and ViaRewind inside. It runs with a tuned heap, and its size is without the Java that it needs. Vivianite is the static program, which Gate downloads and which is in the container. Java fills the heap that it gets, so the smallest container says more than the memory does. Measured on 2027-01-01 on Hetzner CCX43, 16 dedicated vCPUs (AMD EPYC), a shared host, and a real server with real players will differ.

**[All results](benchmarks/RESULTS.md)** also have ViaProxy without any tuning, and other versions. **Measure it yourself** with `benchmarks/compare.sh --quick`, or without `--quick` for the whole of it. [How it works](benchmarks/README.md)
<!-- numbers:end -->

## Quick start

**In [Gate](https://connect.minekube.com/gate/multi-version)** it is built in from 0.89.0 on. Turn it on in the config, and Gate downloads Vivianite and starts it:

```yaml
config:
  via:
    enabled: true
```

**Behind another proxy**, such as Velocity: download the program for [Linux](https://github.com/minekube/vivianite/releases/latest/download/vivianite-linux-amd64-musl),
[Windows](https://github.com/minekube/vivianite/releases/latest/download/vivianite-windows-amd64.exe) or
[macOS](https://github.com/minekube/vivianite/releases/latest/download/vivianite-darwin-arm64), and say where your server is:

```bash
# For every Linux, also Alpine. Or vivianite-linux-arm64-musl, vivianite-darwin-arm64. On Windows, vivianite-windows-amd64.exe
curl -fLo vivianite https://github.com/minekube/vivianite/releases/latest/download/vivianite-linux-amd64-musl
chmod +x vivianite
./vivianite --server 127.0.0.1:25565 --listen 127.0.0.1:25566
```

Then put `127.0.0.1:25566` in the config of the proxy, in place of the address of the server. Or as a container:

```bash
docker run -d --name vivianite -p 127.0.0.1:25566:25566 ghcr.io/minekube/vivianite \
  --server mc.example.com:25565 --listen 0.0.0.0:25566
```

- **Vivianite doesn't log players in with Mojang.** The proxy in front does that, so the server behind has `online-mode=false`, as with every proxy. What the proxy
  says about a player (the forwarding of Velocity, BungeeCord and BungeeGuard) goes through.
- **Only the proxy should reach its port**, and nobody else the port of the server.
- It asks the server for its version. `--server-version 1.21.4` says it, if the server doesn't.

Several servers and more settings go into a file, see the [configuration](https://connect.minekube.com/vivianite/configuration).
It can also tell [OpenTelemetry](docs/telemetry.md) who plays with which version, why a login failed and how long translations take. That is off until you name a collector.
**Coming from vialite?** Vivianite takes the same file and the same `--config`, see [how to switch](https://connect.minekube.com/vivianite/from-vialite).

## What works

**Players with 1.7.2 to 26.4.1 on servers with 1.8 to 26.4.1**, in every combination, as in ViaVersion and ViaBackwards 5.13.2 and ViaRewind 5.0.0 with the fixes after them.

| Area | What is translated |
| --- | --- |
| **World** | Chunks with their light and height, block entities, biomes, and how fences, panes and stairs connect before 1.13 |
| **Items** | Everything about them, from the NBT of 1.7 to the components of today, and back again without losing what an old client can't show |
| **Entities** | What they look like, hold and ride. What an old client doesn't know is shown as something similar, with its name |
| **Playing** | Inventories, recipes, trades, attack cooldown, shields and elytra for 1.8 on newer servers, and newer clients on 1.8 |
| **Texts** | Chat, signed chat, titles, boss bars, scoreboards, books, signs, dialogs, in the language of each version |
| **Joining** | Compression and encryption of 26.4, configuration, transfers, resource packs, cookies |

**What doesn't:**

- **Servers older than 1.8.** Only the retired [vialite](https://github.com/minekube/vialite) can do that. It gets no more updates, but Gate can [still start it](https://connect.minekube.com/vivianite/from-vialite#servers-older-than-1-8).
- **Plugins that use the Java API of ViaVersion** don't find it.
- It is no plugin for Paper or Velocity. There, [ViaVersion](https://modrinth.com/plugin/viaversion) itself is the right choice.

## Real clients, not only tests

The real game joined real servers through Vivianite, and everything that came in was recorded. ViaVersion got the same recording, and both gave the same bytes.

- **Shown everything:** the server shows a client each block, item, entity, particle and sound it knows. 19 versions from 1.7.10 to 26.4.1 on a server with 26.4.1, and
  20 more pairs with servers from 1.8.8 to 1.21.4.
- **Played:** in 20 pairs, such as 1.7.10 on 26.4.1, a mod pressed the keys: the client walked, dug, built, used chests, crafted, fought, rode and died, and the server was asked whether that arrived.
- **With plugins:** 1.21.4 on Paper 26.4.1 with LuckPerms, EssentialsX, TAB, FastAsyncWorldEdit, Simple Voice Chat and Chunky. This one wasn't compared with Java.

These clients ran in containers without a screen and without accounts of Mojang, so they say nothing about how it looks. They found what invented packets had not,
[four mistakes of ours](docs/plan.md#real-clients-1-january-2027), and why clients before 26.4 [couldn't join](docs/decisions.md) a server with 26.4.1 that compresses, with the original as well.

## How it works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/how-it-works-dark.svg">
    <img src="docs/images/how-it-works-light.svg" alt="Players of any version join through a proxy. Vivianite translates every packet in steps, one for each version, and the server sees a player of its own version." width="560">
  </picture>
</p>

ViaVersion knows how each version differs from the one before it. A player with 1.8 on 26.4.1 goes through 50 such steps, for every packet. Vivianite keeps these steps, but looks up
once which of them a kind of packet needs, reads only what they change, and has the world of a player once and not once per step. [How it works](docs/how-it-works.md) has the rest:
the transpiler that made two thirds of the code out of the Java, and the oracle that compares them.

There is also a **library** in it, [`crates/vivianite`](crates/vivianite): packets of one connection go in and come out. It has no sockets, threads or clock of its own.

## ViaVersion in Java, or Vivianite?

| | [ViaVersion](https://github.com/ViaVersion/ViaVersion) | Vivianite |
| --- | --- | --- |
| **Take it if** | you run one server with Paper or Fabric, or plugins that use its API | you run Gate, or want the translation in a program of its own |
| What it is | The original, in Java | The same translation, [byte by byte](#real-clients-not-only-tests), ported to Rust |
| Needs Java | Yes | No |
| Runs as | A plugin or mod, or a program with [ViaProxy](https://github.com/ViaVersion/ViaProxy) | A program on Linux, macOS and Windows, or a library in Rust |
| Servers | From the first versions on, with ViaProxy | 1.8 to 26.4.1 |
| New versions of Minecraft | First | [Ported](docs/how-it-works.md#staying-up-to-date), mostly by the transpiler |

## Join in

Play on it and [tell us what is off](CONTRIBUTING.md#something-is-wrong), that helps most. If you want to change the code, [CONTRIBUTING.md](CONTRIBUTING.md) says how,
and [docs/decisions.md](docs/decisions.md) why things are as they are. Vulnerabilities go through [SECURITY.md](SECURITY.md).

## Thank you, ViaVersion

Nothing here would exist without the people behind [ViaVersion](https://github.com/ViaVersion). For ten years they have found out what changed in each version of Minecraft,
down to the last byte, and they give it to everyone. We only translated their work into another language. If Vivianite is useful to you, please
[support them](https://github.com/sponsors/kennytv).

Thanks as well to RK_01 for [ViaProxy](https://github.com/ViaVersion/ViaProxy), which showed how all of it works as a program of its own, to Lenni0451 for
[MCStructs](https://github.com/Lenni0451/MCStructs), and to Steveice10 for the NBT library that became [ViaNBT](https://github.com/ViaVersion/ViaNBT).

## See also

<p align="center">
  <a href="https://github.com/minekube/gate"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/see-gate-dark.svg"><img src="docs/images/see-gate-light.svg" alt="Gate: the lightweight Minecraft proxy" width="400"></picture></a>
  <a href="https://github.com/minekube/geyserite"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/see-geyserite-dark.svg"><img src="docs/images/see-geyserite-light.svg" alt="Geyserite: Bedrock players on Java servers" width="400"></picture></a>
  <a href="https://connect.minekube.com"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/see-connect-dark.svg"><img src="docs/images/see-connect-light.svg" alt="Connect: put any Minecraft server online" width="400"></picture></a>
  <a href="https://github.com/minekube/minekube"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/see-minekube-dark.svg"><img src="docs/images/see-minekube-light.svg" alt="Minekube: the open way to build game platforms" width="400"></picture></a>
  <a href="https://github.com/minekube/minekube/tree/main/packages/platform/client"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/see-client-dark.svg"><img src="docs/images/see-client-light.svg" alt="Client: the Minecraft client, open to your code, coming with Minekube" width="400"></picture></a>
</p>

And everything else on [github.com/minekube](https://github.com/minekube).

## License

Vivianite is under the [GNU General Public License](LICENSE), version 3 or any later version, as the projects it is ported from. You may use it for everything, also for a server that
earns money. If you pass it on, pass on its source and these rights as well. Programs that only start it or talk to it over the network keep their own license.

[NOTICE](NOTICE) says who wrote what. `vivianite-licenses.txt` in a release has the licenses of all parts, as has `/usr/share/doc/vivianite/licenses.txt` in the image.

Vivianite is made by [Minekube](https://minekube.com). It is not affiliated with or endorsed by ViaVersion, Mojang or Microsoft, so please do not ask them for help with it.
Minecraft is a trademark of Mojang Synergies AB.
