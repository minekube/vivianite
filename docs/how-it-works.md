# How Vivianite works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/how-it-works-dark.svg">
    <img src="images/how-it-works-light.svg" alt="Players of any version join through a proxy. Vivianite translates every packet in steps, one for each version, and the server sees a player of its own version." width="560">
  </picture>
</p>

ViaVersion describes what changed from each version of Minecraft to the next one. Newer clients on older servers go through the steps of ViaVersion, older clients on newer servers through those
of ViaBackwards, and ViaRewind has the ones between 1.9, 1.8 and 1.7. That is [102 steps](steps.md). A player with 1.8 on a server with 26.4.1 needs 50 of them, for each packet.

## Where is what

| Folder | What it does |
| --- | --- |
| [`crates/vivianite`](../crates/vivianite) | The library: packets of one connection in, packets out. No sockets, threads, clock or random numbers of its own |
| [`crates/vivianite/src/generated`](../crates/vivianite/src/generated) | The steps, written by the transpiler |
| [`crates/vivianite/src/by_hand`](../crates/vivianite/src/by_hand) | What the transpiler refuses, mostly where Java builds large models of its own |
| [`crates/vivianite-nbt`](../crates/vivianite-nbt) | NBT, from ViaNBT |
| [`crates/vivianite-proxy`](../crates/vivianite-proxy) | The program: sockets, compression, encryption of 26.4, the version of a server |
| [`crates/vivianite-load`](../crates/vivianite-load) | Players for [the benchmarks](../benchmarks/README.md): records a real session, and plays it many times at once |
| [`tools/transpiler`](../tools/transpiler) | Java in, Rust out |
| [`tools/java-oracle`](../tools/java-oracle) | Asks the running ViaVersion what it makes of a packet |
| [`tools/real-clients`](../tools/real-clients) | Lets the real game join a real server through the program |
| [`tools/data`](../tools/data) | Turns the mappings of ViaVersion into one file of tables that is read where it lies |
| [`upstream`](../upstream) | The Java sources, pinned |

## Long chains without the cost

If every step read a packet and wrote it again, 50 steps would be 50 times the work.

<p align="center"><img src="images/steps.svg" alt="From 26.4.1 to 1.8 there are 50 steps. Vivianite only visits those that have something to do with a packet, 11 on average" width="640"></p>

- **Only the steps that matter.** For each pair of versions, a table says which steps do something with a kind of packet, and under which number it comes out. The others aren't asked.
- **Read once.** A step hands the values on to the next one, and what nobody asks for stays the bytes it was.
- **A world per player, not per step.** Java keeps the entities of a player for each step. Here they are there once, with two bytes for each step.
- **No memory for ordinary packets.** Moving an entity through 50 steps asks for none, a test guards that.

[plan.md](plan.md) has measurements next to Java, and [the benchmarks](../benchmarks/RESULTS.md) have the whole program with many players.

## Rust that Java wrote

Two thirds of the Rust here, more than 100,000 lines, come from the transpiler. `javac` reads the pinned sources and writes them down as trees that know all types. TypeScript turns these trees into Rust
that fits our layer below: who owns a value, what may be missing, what is only borrowed.

<p align="center"><img src="images/transpiler.svg" alt="The Java compiler reads the source of Via. The transpiler writes Rust from it, or refuses. What it refuses is written by hand and tied to its Java. Both parts are compared with the running Java" width="640"></p>

It never guesses. A piece of Java that it has no rule for is refused, with its file and line, and then a person or a tool writes this one piece by hand. Each of them has the hash
of the Java it stands for, so that nobody misses it when that changes. What is generated is never edited: a check writes it again and compares.

## The same as ViaVersion? How we check

<p align="center"><img src="images/compared.svg" alt="The same packets go through the Via that runs in Java and through Vivianite. What comes out has to be the same, byte by byte" width="640"></p>

| Check | What it does |
| --- | --- |
| The oracle | For each of the 102 steps, and for long chains such as 1.7.2 on 26.4.1, the running Java and Vivianite get the same invented sessions and have to give the same bytes. The answers of Java are in the repository, so every test run compares them |
| Coverage | The oracle counts whether each handler really ran, as a packet that is refused early proves nothing |
| [Real clients](plan.md#real-clients-1-january-2027) | The unchanged game joins and plays on real servers. Everything is recorded, and Java has to make the same of it |
| Broken on purpose | We break the code in a few places and look whether the comparison notices. If not, the comparison gets better first |
| The port analyzer | Which Java file has its counterpart, and at which content |

Where Vivianite differs on purpose, [decisions.md](decisions.md) says so. Mostly these are mistakes that keep players out.

## Staying up to date

Now it is ViaVersion 65b509a1, ViaBackwards eb6da905 and ViaRewind 0556bf81, all from the time after ViaVersion 5.13.2 and ViaRewind 5.0.0. The oracle compiles these commits itself. For new ones, `bun run port changes` lists which Java files changed and what they became. The transpiler
writes the steps again, the oracle asks the new Java, and the pins only move when all of it agrees.
