#!/usr/bin/env bun
/** Asks the real ViaVersion, ViaBackwards and ViaRewind, and compares Vivianite with them. */

import { join } from "path";
import { mkdir, rename } from "fs/promises";
import { Console, Data, Effect } from "effect";

const USAGE = `Usage: bun run oracle [command]

  compare [effort]   Ask Java and compare all of it with Rust. This is the default, with an effort of 100
  store              Renew the small set of answers in this directory, which the tests compare without Java
  steps              Write down which packets each step reads, for tools/port-analyzer`;

/** ViaProxy ships exactly the versions that are pinned under upstream/ */
const JAR = "https://github.com/ViaVersion/ViaProxy/releases/download/v3.5.1/ViaProxy-3.5.1.jar";
const SHA256 = "d2e5a69bea90e3b5d9e1c8be182070f9af22b008d1ba2ddae998bd3961be660c";

const ROOT = join(import.meta.dir, "../..");
const TARGET = join(ROOT, "target/oracle");
const STORED = join(import.meta.dir, "answers");

class OracleError extends Data.TaggedError("OracleError")<{ message: string }> {}

const attempt = <A>(what: string, run: () => Promise<A>) =>
  Effect.tryPromise({ try: run, catch: (error) => new OracleError({ message: `${what}: ${error}` }) });

const run = (command: string[], options: { cwd: string; env?: Record<string, string>; output?: string }) =>
  attempt(command[0]!, async () => {
    const child = Bun.spawn(command, {
      cwd: options.cwd,
      env: { ...process.env, ...options.env },
      stdout: options.output ? Bun.file(options.output) : "inherit",
      stderr: "inherit",
    });
    const code = await child.exited;
    if (code !== 0) throw new Error(`exit code ${code}`);
  });

const hashOf = async (path: string) => new Bun.CryptoHasher("sha256").update(await Bun.file(path).arrayBuffer()).digest("hex");

const jar = attempt("The jar of ViaProxy", async () => {
  const path = join(TARGET, "viaproxy.jar");
  if ((await Bun.file(path).exists()) && (await hashOf(path)) === SHA256) return;
  await mkdir(TARGET, { recursive: true });
  const response = await fetch(JAR);
  if (!response.ok) throw new Error(`${JAR} answered ${response.status}`);
  await Bun.write(`${path}.new`, response);
  const hash = await hashOf(`${path}.new`);
  if (hash !== SHA256) throw new Error(`the download has the SHA-256 ${hash}`);
  await rename(`${path}.new`, path);
});

const java = (main: string, args: string[], output?: string) => Effect.gen(function* () {
  yield* jar;
  const sources = [...new Bun.Glob("*.java").scanSync(import.meta.dir)].map((it) => join(import.meta.dir, it));
  yield* run(["javac", "-nowarn", "-cp", "viaproxy.jar", "-d", "classes", ...sources], { cwd: TARGET });
  yield* run(["java", "-Xmx1g", "-cp", "classes:viaproxy.jar", main, "run", ...args], { cwd: TARGET, output });
});

const compare = (effort: string) => Effect.gen(function* () {
  const answers = join(TARGET, "answers");
  yield* java("Oracle", [answers, effort]);
  yield* run(["cargo", "test", "--workspace", "--locked", "--test", "java", "--", "--nocapture"], { cwd: ROOT, env: { VIVIANITE_ANSWERS: answers } });
});

const [command = "compare", effort = "100"] = process.argv.slice(2);
const main: Effect.Effect<unknown, OracleError> =
  command === "compare" && /^[1-9]\d*$/.test(effort) ? compare(effort)
  : command === "store" ? java("Oracle", [STORED, "10"])
  : command === "steps" ? java("Steps", [], join(TARGET, "steps.tsv"))
  : Effect.fail(new OracleError({ message: USAGE }));

process.exitCode = await Effect.runPromise(main.pipe(
  Effect.as(0),
  Effect.catch((error) => Console.error(error.message).pipe(Effect.as(1))),
));
