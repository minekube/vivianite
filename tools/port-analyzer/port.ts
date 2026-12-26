#!/usr/bin/env bun
/** What is ported, what is missing, and what a newer upstream changes. */

import { join } from "path";
import { Console, Data, Effect } from "effect";
import { git, listChanges, listFiles } from "./src/git.ts";
import { findProblems, isInScope, readHeaders, statusOf, type State } from "./src/ledger.ts";

const USAGE = `Usage: bun run port <command>

  status [part of a path]   How much is ported, by directory. With a part of a path: file by file
  done <path...>            Write down that these Java files are ported (paths from upstream/ on)
  check                     Fail if headers, ported.json and the pinned sources don't agree
  changes [upstream] [ref]  What changed from the pins to the newest commit (or ref), and what of it is ported. Fetches`;

const ROOT = join(import.meta.dir, "../..");
const LEDGER = join(import.meta.dir, "data/ported.json");
/** Upstream -> the directories with what we port */
const UPSTREAMS: Record<string, string[]> = {
  ViaVersion: ["api/src/main", "common/src/main"],
  ViaBackwards: ["common/src/main"],
  ViaRewind: ["common/src/main"],
  ViaNBT: ["src/main"],
};

class PortError extends Data.TaggedError("PortError")<{ message: string }> {}

const repository = (name: string) => join(ROOT, "upstream", name);
/** The commit in our index, not the one that happens to be checked out */
const pinOf = (name: string) => git(ROOT, "ls-files", "-s", `upstream/${name}`).pipe(Effect.map((it) => it.split(" ")[1]!));

const readState = Effect.gen(function* () {
  const java = new Map<string, string>();
  for (const [name, directories] of Object.entries(UPSTREAMS)) {
    for (const [path, id] of yield* listFiles(repository(name), yield* pinOf(name), directories)) {
      if (path.endsWith(".java") && !path.endsWith("package-info.java")) java.set(`${name}/${path}`, id);
    }
  }
  const headers = new Map<string, string[]>();
  yield* Effect.promise(async () => {
    for await (const file of new Bun.Glob("crates/**/*.rs").scan(ROOT)) {
      for (const path of readHeaders(await Bun.file(join(ROOT, file)).text())) headers.set(path, [...(headers.get(path) ?? []), file]);
    }
  });
  const json = (name: string) => Effect.promise((): Promise<Record<string, string>> => Bun.file(join(import.meta.dir, "data", name)).json());
  return { java, headers, ported: yield* json("ported.json"), outOfScope: yield* json("out-of-scope.json") } satisfies State;
});

const status = (part?: string) => Effect.gen(function* () {
  const state = yield* readState;
  const files = [...state.java.keys()].filter((it) => isInScope(it, state.outOfScope));
  if (part) {
    for (const path of files.filter((it) => it.includes(part))) yield* Console.log(`${statusOf(path, state).padEnd(8)}${path}`);
    return true;
  }
  const groups = new Map<string, { all: number; ported: number; changed: number }>();
  for (const path of files) {
    const step = /protocols?\/(v\d+_[^/]+)/.exec(path)?.[1];
    const key = step ? `${path.split("/")[0]} ${step}` : `${path.split("/")[0]} shared`;
    const group = groups.get(key) ?? { all: 0, ported: 0, changed: 0 };
    const own = statusOf(path, state);
    group.all++;
    if (own !== "open") group[own]++;
    groups.set(key, group);
  }
  for (const [name, it] of groups) if (it.ported + it.changed > 0) yield* Console.log(`${name}: ${it.ported} of ${it.all}${it.changed ? `, ${it.changed} changed since` : ""}`);
  const ported = files.filter((it) => statusOf(it, state) === "ported").length;
  yield* Console.log(`${ported} of ${files.length} Java files are ported. This counts files, not equal bytes: that is what the oracle says.`);
  return true;
});

const done = (paths: string[]) => Effect.gen(function* () {
  const state = yield* readState;
  for (const path of paths) {
    if (!state.java.has(path)) return yield* Effect.fail(new PortError({ message: `There is no upstream/${path}` }));
    if (!state.headers.has(path)) return yield* Effect.fail(new PortError({ message: `No Rust file says "Ported from: ${path}"` }));
    state.ported[path] = state.java.get(path)!;
  }
  const sorted = Object.fromEntries(Object.entries(state.ported).sort(([a], [b]) => (a < b ? -1 : 1)));
  yield* Effect.promise(() => Bun.write(LEDGER, `${JSON.stringify(sorted, null, 2)}\n`));
  return true;
});

const check = Effect.gen(function* () {
  const problems = findProblems(yield* readState);
  yield* Effect.forEach(problems, (it) => Console.error(it));
  if (problems.length === 0) yield* Console.log("Headers, ported.json and the pins agree");
  return problems.length === 0;
});

const changes = (only?: string, ref = "FETCH_HEAD") => Effect.gen(function* () {
  const state = yield* readState;
  for (const [name, directories] of Object.entries(UPSTREAMS).filter(([it]) => !only || it === only)) {
    const pin = yield* pinOf(name);
    yield* git(repository(name), "fetch", "-q", "origin", ref === "FETCH_HEAD" ? "HEAD" : ref);
    // Data and resources count as well, they become our tables
    const changed = (yield* listChanges(repository(name), pin, "FETCH_HEAD", directories)).filter((it) => isInScope(`${name}/${it.path}`, state.outOfScope));
    yield* Console.log(`\n${name}: ${changed.length} files from ${pin.slice(0, 9)} to ${(yield* git(repository(name), "rev-parse", "FETCH_HEAD")).slice(0, 9)}`);
    for (const it of changed) {
      const path = `${name}/${it.path}`;
      const own = !path.endsWith(".java") ? "data" : state.headers.has(path) ? "PORTED" : "open";
      yield* Console.log(`  ${own.padEnd(7)}${it.status.padEnd(8)}+${it.added} -${it.removed}  ${it.path}`);
    }
  }
  return true;
});

const [command, ...rest] = process.argv.slice(2);
const main: Effect.Effect<boolean, { message: string }> =
  command === "status" ? status(rest[0]) : command === "done" && rest.length > 0 ? done(rest) : command === "check" ? check
  : command === "changes" ? changes(rest[0], rest[1]) : Console.log(USAGE).pipe(Effect.as(command === undefined || command === "--help"));

process.exitCode = await Effect.runPromise(main.pipe(
  Effect.map((it) => (it ? 0 : 1)),
  Effect.catch((error) => Console.error(error.message).pipe(Effect.as(2))),
));
