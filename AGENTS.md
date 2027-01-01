# Vivianite agent instructions

Vivianite is a Rust port of ViaVersion, ViaBackwards and ViaRewind. Read [docs/plan.md](docs/plan.md) first, and
[docs/decisions.md](docs/decisions.md) before you change how something is built.

## Rules of the port

- The exact Java source under `upstream/` is the truth. Read it before writing Rust. Never port from a wiki, from memory or from what a packet
  "should" look like. The submodules are read only: never edit, pull or move them for a port.
- **Done means equal bytes.** Compare with the running Java (`tools/java-oracle`) from the first handler on. A file that has a port but no
  comparison isn't done. Never claim a run that didn't happen, and name the commit and the numbers of a run.
- No placeholders, no silent defaults, no reduced models. A packet that a step can't handle yet is `Error::NotPorted`, never passed on.
- `Ported from: ViaVersion/common/src/main/java/.../Name.java` stands in the Rust file that has the behaviour, and only there. Then
  `bun run port done <path>` in `tools/port-analyzer` writes down which content was ported. While something of the file is missing it says
  `Partly from:`, which counts for nothing.
- The pins only move when everything up to the new ones is ported. `bun run port changes` lists what that is.
- Keep the order of Java where it can be seen: fields, handlers, entries of NBT, extra packets. Keep its mistakes too. Where we differ on
  purpose, it is in docs/decisions.md.

## Rules of the code

- All input is hostile. Every length, count and depth has a limit, and nothing panics: no `unwrap`, no indexing, no recursion without a depth.
- The library has no sockets, threads, clock or random numbers of its own. They come from the caller.
- No allocation for a packet that has only numbers. State exists once per connection, not once per step. Know the bytes of what you store.
- Steps are generated (`tools/transpiler`, decisions 32 to 34). Close what it refuses in the generator or in `by_hand/`, never in `generated/`.
- Data are generated tables that are read in place. No JSON and no maps of strings at runtime. Generated files are never edited by hand.
- Tests check bytes and behaviour, not source text.

## Working here

- Work on branches, `main` only changes through pull requests. Releases, packages, images and posts are the decision of a maintainer.
- GPL-3.0: keep the notices in [NOTICE](NOTICE). No code from here into Geyserite (MIT), see [docs/licence.md](docs/licence.md).
- Everything that is committed is public at once: no names, paths or addresses of private machines, no recordings of real players.
- `bun`, never `npm` or `npx`. TypeScript with Effect for tools. Never the character U+2014, use "-".
- Commits: `port: <step or area> - <what>`, or the usual `feat:`, `fix:`, `docs:`, `build:`.

## Checks

```sh
cargo test --workspace --locked          # also compares the stored answers of Java
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --check
cd tools/port-analyzer && bun test && bun run typecheck && bun run port check
cd tools/transpiler && bun run typecheck && bun run transpile check   # after a new pin or in a new checkout: `transpile read` first, needs Java
cd tools/data && bun run typecheck && bun run check
cd tools/real-clients && bun run typecheck && bun run join build && bun run join 1.21.4 26.4.1   # the real game, needs Docker
cd tools/java-oracle && bun run typecheck && bun run oracle   # needs Java 24 or newer, asks the real Via
```
