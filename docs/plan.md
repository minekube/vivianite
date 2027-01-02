# Plan

Vivianite is ViaVersion, ViaBackwards and ViaRewind as a native Rust library: Minecraft Java Edition clients and servers of
different versions play together, without Java. All numbers here were counted in the pinned sources or measured with the real
Java classes on 26 December 2026. Where something is an estimate, it says so.

## Scope

| Upstream | Pin | Java files | Lines | Lines of code* | In scope |
|---|---|--:|--:|--:|---|
| ViaVersion `api` | 65b509a1 (5.13.3-SNAPSHOT) | 513 | 48,423 | 18,238 | yes, without the plugin API (commands, platform, boss bar API) |
| ViaVersion `common` | 65b509a1 (5.13.3-SNAPSHOT) | 580 | 78,608 | 40,948 | yes, without commands, update check, dump |
| ViaBackwards `common` | eb6da905 (5.13.3-SNAPSHOT) | 327 | 43,119 | 20,955 | yes |
| ViaRewind `common` | 0556bf81 (5.0.1-SNAPSHOT) | 83 | 11,932 | 6,348 | yes |
| ViaNBT | 5.4.2 | 44 | 4,491 | 1,912 | yes, without SNBT until a step needs it |
| **Sum** | | **1,547** | **186,573** | **88,401** | |
| ViaLegacy (servers older than 1.8) | not pinned | 275 | 33,206 | 19,154 | later, only if somebody needs it |
| ViaProxy | 3.5.1 | 163 | 13,363 | 5,511 | only what vialite uses: login, compression, encryption, version detection |

\* Without comments, imports, blank lines and lines of only brackets.

These commits belong together: they build with each other, and the oracle compiles and runs exactly them (decision 165). ViaBedrock, ViaAprilFools
and all platform code (Bukkit, Velocity, Bungee, Fabric, Sponge) are out of scope.

**102 protocol steps** (50 up, 49 down, 3 of ViaRewind) are 780 of these files and 105,229 lines. [steps.md](steps.md) lists each one
with its size and how many packets it reads. The other 80,000 lines are the shared layer: types, items, entities, chunks, rewriters.

The five largest steps are 28 % of all step code: 1.12.2 to 1.13 (7,713 lines), 1.20.3 to 1.20.5 (7,387), 1.8 to 1.7 (5,473),
1.8 to 1.9 (5,468) and 1.9 to 1.8 (4,010). 21 of the 102 steps have fewer than 100 lines.

Data: 128 files, 1.32 MB, of which 446 KB are one JSON of translations.

## What the measurement says about chains

The idea was that most packets pass without decoding. **That is true for a neighbour, but not for a long chain.** Counted in the running
Java Via, per kind of packet to the client:

| Client on server | Steps | Kinds that no step reads | Steps that read a packet, mean |
|---|--:|--:|--:|
| 26.4 on 26.4.1 | 1 | 144 of 145 | 0.0 |
| 26.3 on 26.4.1 | 2 | 85 of 145 | 0.4 |
| 1.21.11 on 26.4.1 | 5 | 72 of 145 | 1.6 |
| 1.21 on 26.4.1 | 12 | 47 of 145 | 4.3 |
| 1.20.1 on 26.4.1 | 16 | 30 of 145 | 5.7 |
| 1.16.5 on 26.4.1 | 25 | 14 of 145 | 7.8 |
| 1.8 on 26.4.1 | 50 | 2 of 145 | 11.2 |
| 26.4.1 on 1.8 | 50 | 1 of 74 | 12.6 |

So there are two separate jobs:

1. **Folding.** Of 50 steps about 39 don't read a given packet. A table for the version pair says for each id which step reads it next
   and which id it has there. Steps between are not visited at all.
2. **Values travel, not bytes.** A step hands its decoded values to the next one, as Java does. Bytes are read once at the start and written
   once at the end, however many steps read the packet. A value that nobody looks at stays a range of the original bytes.

These counts are per kind, not per traffic. Movement packets are most of the traffic, so the real weights come from recordings.

## Crates

| Crate | What | Depends on |
|---|---|---|
| `vivianite-nbt` | NBT with the order of insertion kept, limits for depth, size and number of tags. Port of ViaNBT | - |
| `vivianite` | The library: types, packet wrapper, data, connection state, rewriters, all steps. No sockets, no threads, no async | `vivianite-nbt` |
| `vivianite-proxy` | Small program: accepts, connects, frames, compresses. Called like vialite, for Gate and for tests | `vivianite`, tokio |
| `vivianite-ffi` (later) | C interface with the functions of vialite, and its Go module on top | `vivianite-proxy` |

One crate holds all steps. Splitting them would make every shared rewriter public API, and feature flags for steps would create
combinations that nobody tests. If compile time becomes a problem, the split is by data (generated tables) first.

## Interface

```rust
let mut connection = Connection::new(&config, client_version, server_version)?;

// One packet: id and body, without length, compression or encryption
connection.clientbound(&mut packet, &mut output)?;
connection.serverbound(&mut packet, &mut output)?;
connection.tick(&mut output)?;             // every 50 ms, what Java does with a scheduler
```

- `packet` is changed in place. It is unchanged, changed, or cancelled.
- `output` takes additional packets for either side, in order, and what only the owner of the sockets can do: `EnableCompression`,
  `EnableEncryption`, `KeyExchange`, `Disconnect`. In Java these are "providers" that reach into Netty.
- Time and random numbers come from outside. So a session can be replayed exactly.
- Vivianite is the client's side of a connection to a server, as in ViaProxy (`UserConnection.isClientSide()`). The other branch, where Via
  sits inside a server, belongs to the platform code.
- An error names the step, the packet, the type and the position, as `InformativeException` does. It never panics on input.

## A step in Rust

`tools/transpiler` writes the steps, decision 32. `bun run transpile stats` says how much of the Java it can translate, `refused <step>` what it can't and
where. To add a step: close what is refused, either as a rule in `src/` if the shape will come again or as a function in `by_hand/<step>`, put its
package into `STEPS` in `main.ts`, and compare it in the oracle.

Java registers lambdas in a map when it starts. Here a step is a static table:

```java
registerClientbound(ClientboundPackets26_3.ROTATE_HEAD, wrapper -> {
    final int entityId = wrapper.passthrough(Types.VAR_INT);
    final byte headYaw = wrapper.passthrough(Types.BYTE);
    storeHeadYaw(wrapper, entityId, headYaw);
});
```

```rust
r.clientbound(P26_3::ROTATE_HEAD, |w, c| {
    let entity_id = w.passthrough(VAR_INT)?;
    let head_yaw = w.passthrough(BYTE)?;
    store_head_yaw(c, entity_id, head_yaw)
});
```

| Java | Rust |
|---|---|
| `Protocol` | `Step`: two versions, a function `register`, and what it overrides of the shared rewriters |
| `Type<T>` | trait `Type` with an associated value. Its identity is a constant, as `set(type, index)` and `get` search by identity |
| `PacketWrapper` | `Wrapper`: input bytes and a list of (type, value). `read`, `write`, `passthrough`, `get`, `set`, `reset_reader` mean the same as in Java |
| `Object[] typedValues` | `Vec<(TypeId, Value)>` that is kept between packets. `Value` has numbers inline, strings and unread parts as ranges of the input, large things (`Item`, `Chunk`, `Tag`) in a box |
| `EntityRewriter`, `ItemRewriter`, ... with overridden methods | traits with default methods, implemented by a type without fields per step |
| `SharedRegistrations` by version range | the same ranges, applied by the same builder in the same order |
| `UserConnection.storables(protocol)` | a struct per step, in one slot per step of the chain |
| `CancelException` | `Flow::Cancelled`, not an error |

The order in which handlers are added (shared, own, appended, replaced, id changes) decides what happens, so the builder has the same
functions as `AbstractProtocol`. A test compares the built tables of every step with the ones of the running Java.

A packet that a started step can't handle yet is an explicit error `NotPorted`, never passed on as it is. A step only counts as done
when it has none.

## State once per connection

In Java each step has its own entity tracker, so a 1.8 client on 26.4.1 has every entity up to 50 times. Here there is one table per
connection: entity id, then the type at the server's version and only those steps where the type or data differ from what the mapping gives.
The same goes for dimensions, registry keys, the held items and the signed chat session. This is the one place where the structure differs
from Java on purpose, and the oracle decides if it behaves the same. Limits for all of it from the first version on: number of entities, NBT depth and
size, list lengths, strings, packet size after decompression.

## Data

ViaVersion's mappings are already compact NBT, but Java unpacks them to `int[]` and lists of strings for all steps at the start (5.2 s
until ready here, 3.4 s of processor time, on a busy Mac).

`tools/data` turns the files of the pinned upstreams into one binary file, which is checked in with the hash of its sources:

- An id mapping stays in the form that is smallest: identity, shifts (sorted ranges, found by binary search), changes, or direct as `u16`.
- Names are once in one sorted block of text, a registry is a list of `u32` offsets into it.
- Connection data (1.12 fences and so on), recipes, translations: sorted tables.

The library reads it with `include_bytes!`, without unpacking, so it is pages of a file that the kernel can drop. No JSON, no map of strings at runtime.
A test asks the running Java for **every** id of **every** mapping and compares.

## Oracle

`tools/java-oracle` compiles the real Via from the pinned commits, with the libraries in the jar of ViaProxy 3.5.1 (SHA-256 is pinned), starts it without a server or a network, and answers
questions about whole sessions: a pair of versions, then packets in both directions. For each packet it writes what came out: the bytes,
"cancelled", or "error", and all additional packets. The Rust side plays the same session and must give the same bytes.

Where the packets come from:

1. **Invented while Java reads them.** The input is a buffer that makes up bytes whenever a handler wants more, and keeps them.
   So every handler of every step gets fitting packets, and nobody has to describe one. Tried out on 26 December: from 26.4.1 to 1.8,
   through all 50 steps, 126 of 145 kinds of packets got valid ones without any knowledge about them. For the pair 26.3 and 26.4 it was 420 of
   427. What is missing needs state first (login, registries), which comes from 2, or better guesses (component text, entity data).
2. **A beginning for each version:** handshake, login, configuration with registries, the login packet, a chunk, some entities.
3. **Recorded sessions** of a real client on a real server (`bun run oracle replay`), for what is typical and for the weights of the measurement.
4. **Registries with an entry for each way to write something** (`Registries.java`): sounds and colors of biomes, and what enchantments ask for and do. One that the client can't read ends its connection, and by
   chance most of them never came.

Additional comparisons: folded against plain chain in Rust, on the same input. Coverage of the Java classes per step, so that a handler that
never ran is visible. Time and `ThreadLocalRandom` are set to fixed values on both sides.

**Done means:** every handler of the step ran in the oracle, and all bytes are equal. Not: the file has a port.

## Order

All parts are done (1 January 2027). This is the order in which they were built, and why.

| Part | What | Lines of Java | Proof |
|---|---|--:|---|
| 0 | Types, NBT, wrapper, data, connection, oracle | about 80,000 shared, of which the newest versions need a part | Tables and types equal to Java |
| 1 | 26.4 and 26.4.1, both directions | 237 | Bytes equal. Smallest whole path through all layers |
| 2 | **26.3 and 26.4, both directions. The pattern for all others** | 4,263 | Bytes equal, every handler ran, a real client joins |
| 3 | **Early proof of the long chain:** movement and head rotation from 26.4.1 to a 1.8 client | the handlers of these packets in 50 steps | Bytes equal, time and memory per packet against Java |
| 4 | Down to 1.20.5, both directions | 26 steps, with the 4 of parts 1 and 2 | What most players use, as far as we assume. Then it can replace vialite for them |
| 5 | Down to 1.13 | 54 steps | |
| 6 | 1.12.2 to 1.8, ViaRewind | 22 steps | |

The owner has agreed (30 December 2026) that agents may take over what the generator refuses, two or three at a time.

## How it is measured

From part 1 on, each against the same work in Java (the jar of vialite on Linux for memory):

- **Real clients:** `tools/real-clients` starts a server, the program and the real game without a screen, and shows it all the server knows.
- Time per packet for a recorded session (the example `replay`), for the chains of 1, 5, 25 and 50 steps, folded and plain.
- Allocations per packet, counted by the allocator. Goal: 0 for packets without items, text or chunks.
- Bytes per connection, idle and with 200 entities, counted by the allocator, and the process as RSS in a Linux container.
- Start until the first packet. vialite's docs say 204 MB for an idle process, 148 MB with limits. Goal: under 10 MB (a goal, not a measurement).

### The long chain (part 3)

Server 26.4.1, one ordinary packet, on a Mac while many other programs ran, so the fastest of many batches counts (that favours Java, as its
garbage collection is not in it). `tools/java-oracle/Chains.java` and the example `measure` get the same packets. Nanoseconds:

| Packet | 5 steps, Java | 5 steps, Rust | 50 steps (1.8), Java | 50 steps, Rust | Rust without folding |
|---|--:|--:|--:|--:|--:|
| MOVE_ENTITY_POS | 118 | 73 | 825 | 205 | 363 |
| MOVE_ENTITY_POS_ROT | 120 | 87 | 855 | 234 | 391 |
| MOVE_ENTITY_ROT | 93 | 55 | 622 | 101 | 335 |
| ROTATE_HEAD | 58 | 28 | 635 | 49 | 315 |
| ENTITY_POSITION_SYNC | 298 | 199 | 1,822 | 455 | 830 |
| SET_ENTITY_MOTION | 161 | 48 | 660 | 93 | 306 |

- Allocations per packet in Rust: 0, a test guards it. ENTITY_POSITION_SYNC has 3, as it becomes two packets. Java makes 128 to 1,193 bytes of garbage.
- A new connection with 50 steps has 6.4 KB, and 34 KB with 200 entities. That is without items, registries and chunks. Not compared with Java yet.
- This says nothing about chunks, items and text, which need more time.

### Real clients (1 January 2027)

Each session was recorded, and Java (ViaVersion 5.13.2 unless it says otherwise) gives the same bytes for all of it. Nobody has looked at a picture: the clients draw nothing.

- **The game as it is sold, shown everything the server knows** (`bun run join`), on 26.4.1: 1.7.10, 1.8.9, 1.12.2, 1.14.4, 1.16.5, 1.17.1, 1.18.2, 1.19.4, 1.20.1, 1.20.4,
  1.20.6, 1.21.1, 1.21.4, 1.21.8, 1.21.11, 26.1.2, 26.2, 26.3, and 26.4.1, whose bytes go through unread. 26.4.1 on servers of 1.8.8, 1.12.2, 1.14.4, 1.16.5, 1.18.2,
  1.20.1, 1.20.6 and 1.21.4. On 1.21.4: 1.8.9, 1.20.6 and 1.21.11. On 1.20.6: 1.7.10. On 1.16.5: 1.8.9 and 1.21.4. On 1.12.2: 1.8.9, 1.16.5
  and 1.20.4. On 1.8.8: 1.7.10, 1.12.2 and 1.21.4. With Gate 0.87.0 in front: 1.21.4 on 26.4.1, without a recording.
- **Playing, 19 things each** (`--play`), on 26.4.1: 1.7.10, 1.8.9, 1.12.2, 1.16.5, 1.18.2, 1.20.6, 1.21.4, 26.3. On 1.21.4: 1.7.10, 1.8.9, 26.3. On 1.16.5: 1.12.2, 1.21.11,
  26.3. On 1.12.2: 1.8.9, 26.3. On 1.8.8: 1.7.10, 1.16.5, 1.21.4, 26.3.
- They found what invented packets had not: joining a 26.4.1 server that compresses (decision 152), recipes for old clients (153), small armor stands for 1.7, and the order
  in a tick (160).
- **With the pins of 2 January 2027** (ViaVersion 65b509a1, ViaBackwards 03aa879b, ViaRewind 0556bf81) seven pairs again, 242,841 packets, all equal: 1.7.10, 1.8.9, 1.17.1 and
  1.21.4 on 26.4.1, 1.8.9 on 1.12.2, 1.7.10 and 26.4.1 on 1.8.9. Two mistakes of Via showed in the log of the client, which we keep: 1.8 gets a `structure_void` as block 287,
  which it doesn't have, and ignores the rest of that packet, and 1.17.1 gets `generic.jump_strength` for horses, which it calls `horse.jump_strength`.
- Not tested: accounts of Mojang (all servers were in offline mode), many real players at once, and clients of 26.4.1 that play, as there is no mod for their keys.
- **With plugins:** 1.21.4 on Paper 26.4.1 with LuckPerms 5.5.106, EssentialsX, TAB, FastAsyncWorldEdit, Simple Voice Chat and Chunky. 18 of 19 things worked and it was never
  kicked. The other one was `/me`, which EssentialsX takes over. Not compared with Java.

### Memory of the program (31 December 2026)

`VmRSS` in a Linux container (arm64), a vanilla server, one real client that is shown everything. vialite is its release 0.3.15, started in the same way.

| | Nobody there | One player, 1.8.9 on 1.21.4 | One player, 1.21.4 on 1.8.8 |
|---|--:|--:|--:|
| vialite | 182 MiB | 237 MiB | 262 MiB |
| Vivianite | 1.4 MiB | 10.2 MiB | 9.7 MiB |

## Risks

- **Upstream moves fast.** 37 commits in ViaVersion between 5.13.2 (16 December) and 1 January. The pin only moves when everything up to it is ported,
  so the tool that shows changes per file has to exist from the start.
- **Items.** 166 component keys in `StructuredDataKey`, and hashes of components that must be equal bit by bit. This is the largest part of the shared layer.
- **1.12.2 to 1.13** and **1.20.3 to 1.20.5** are models of their own (block connections, items from NBT to components).
- **Text.** `mcstructs` (a library of its own) reads and writes text components. It is a dependency of Via that we have to port as far as Via uses it.
- **Invented packets don't find what never happens in them.** Therefore coverage per handler, and recordings.
