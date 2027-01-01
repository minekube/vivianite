# Contributing

Thank you for helping. Vivianite does what [ViaVersion](https://github.com/ViaVersion/ViaVersion), ViaBackwards and ViaRewind do, so most changes start with reading Java.

## Something is wrong

First try the same with [ViaProxy](https://github.com/ViaVersion/ViaProxy), or with ViaVersion on the server. If it is wrong there as well, please tell
[them](https://github.com/ViaVersion/ViaVersion/issues): we take over their fix. If only Vivianite does it, open an issue with the version of Vivianite (`vivianite --version`), of the
client and of the server, what you did, and what you saw instead of what. Never attach a recording of a session (`record` in the config): everything
that players wrote and did is in it.

Something that would let others harm servers or players does not belong in an issue, see [SECURITY.md](SECURITY.md).

## Changing the code

```bash
git clone https://github.com/minekube/vivianite
cd vivianite
cargo test --workspace --locked                                   # also compares the stored answers of Java
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --check
```

The Java sources are submodules in `upstream/`, `git submodule update --init` gets them. The tools that read them need [Bun](https://bun.sh) and Java 24 or newer.

- ViaVersion is right, its mistakes included. Read the whole Java class first. Wikis about the protocol are not a source.
- `crates/vivianite/src/generated` is written by [`tools/transpiler`](tools/transpiler). Nobody edits it. What the transpiler can't translate is in `by_hand/`, next to the hash of its Java.
- Done means equal bytes: `bun run oracle` in [`tools/java-oracle`](tools/java-oracle) asks the running Java, and compares.
- If Vivianite has to differ, say why in [docs/decisions.md](docs/decisions.md).
- Commits are called `port: <step or area> - <what>`, `fix: ...`, `feat: ...` or `docs: ...`. `CHANGELOG.md` is written by a tool.

What you contribute is under the GPL, version 3 or later. If you bring code from somewhere else, say from where in the file, and add it to [NOTICE](NOTICE).

[AGENTS.md](AGENTS.md) has the same rules in more detail, for people and for coding agents.
