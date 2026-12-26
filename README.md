# vivianite

💠 A Rust port of [ViaVersion](https://github.com/ViaVersion/ViaVersion) - Minecraft Java Edition clients and servers of different versions,
together.

**Early work, not usable yet.** What is there and what comes next is in [docs/plan.md](docs/plan.md).

Vivianite is meant to be a small native library without Java that behaves like ViaVersion, [ViaBackwards](https://github.com/ViaVersion/ViaBackwards)
and [ViaRewind](https://github.com/ViaVersion/ViaRewind), byte by byte. All the knowledge in it comes from these projects and the people behind
them. If you run a Java server or proxy, use the originals: they are excellent.

## Working on it

```sh
git submodule update --init      # the Java sources
cargo test --workspace
```

The rules are in [AGENTS.md](AGENTS.md).

## Licence

[GPL-3.0](LICENSE) or later, like the projects it is ported from. Their notices are in [NOTICE](NOTICE).
