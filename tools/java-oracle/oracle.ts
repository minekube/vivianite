#!/usr/bin/env bun
/** Asks the real ViaVersion, ViaBackwards and ViaRewind, and compares Vivianite with them. */

import { join, resolve } from "path";
import { mkdir, rename, rm } from "fs/promises";
import { Console, Data, Effect } from "effect";

const USAGE = `Usage: bun run oracle [command]

  compare [effort]   Ask Java and compare all of it with Rust. This is the default, with an effort of 100
  cover [folder]     Which lines of the steps no answer in target/oracle/<folder> reaches, into target/coverage/missed.txt. Needs llvm-tools
                     of the same Rust: \`rustup component add llvm-tools\`, or unpacked into target/coverage/llvm.
  store              Renew the small set of answers in this directory, which the tests compare without Java
  packets            Generate crates/vivianite/src/packets.rs from the packets of the pinned version
  replay <record>    Compare a connection that the program has recorded (option record of its file)
  steps              Write down which packets each step reads, for tools/port-analyzer`;

/** ViaProxy ships exactly the versions that are pinned under upstream/ */
const JAR = "https://github.com/ViaVersion/ViaProxy/releases/download/v3.5.1/ViaProxy-3.5.1.jar";
const SHA256 = "d2e5a69bea90e3b5d9e1c8be182070f9af22b008d1ba2ddae998bd3961be660c";

// Sines of `StrictMath`. Those of the processor differ in the last bit from one computer to the next.
const EXACT = ["-XX:+UnlockDiagnosticVMOptions", "-XX:DisableIntrinsic=_dsin,_dcos,_dtan,_dexp,_dlog,_dlog10,_dpow"];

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
  yield* run(["java", ...EXACT, "-Xmx1g", "-cp", "classes:viaproxy.jar", main, "run", ...args], { cwd: TARGET, output });
});

const compare = (effort: string) => Effect.gen(function* () {
  const answers = join(TARGET, "answers");
  yield* java("Oracle", [answers, effort]);
  yield* run(["cargo", "test", "--workspace", "--locked", "--test", "java", "--", "--nocapture"], { cwd: ROOT, env: { VIVIANITE_ANSWERS: answers } });
});

const replay = (record: string) => Effect.gen(function* () {
  const answers = join(TARGET, "replay");
  yield* java("Oracle", [answers, "1", "replay", resolve(record)]);
  yield* run(["cargo", "test", "-p", "vivianite", "--locked", "--test", "java", "sessions", "--", "--nocapture"], { cwd: ROOT, env: { VIVIANITE_ANSWERS: answers } });
});

const text = (command: string[], env: Record<string, string> = {}) => attempt(command[0]!, async () => {
  const child = Bun.spawn(command, { cwd: ROOT, env: { ...process.env, ...env }, stdout: "pipe", stderr: "pipe" });
  const [out, error, code] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text(), child.exited]);
  if (code !== 0) throw new Error(error.slice(-2000));
  return out + error;
});

/** A line of a closing bracket or of nothing but \`Ok\` says nothing */
const SAYS_NOTHING = /^([)}\]?;,]*|_ => \{\}|(return )?Ok\(\(\)\);?|\} else \{)$/;

const cover = (folder: string) => Effect.gen(function* () {
  const coverage = join(ROOT, "target/coverage");
  yield* attempt("target/coverage", () => mkdir(coverage, { recursive: true }));
  const sysroot = (yield* text(["rustc", "--print", "sysroot"])).trim();
  const found = [sysroot, join(coverage, "llvm")].flatMap((it) => {
    try {
      return [...new Bun.Glob("**/bin/llvm-cov").scanSync(it)].map((one) => join(it, one, ".."));
    } catch {
      return []; // Nobody has unpacked it
    }
  })[0];
  if (!found) return yield* new OracleError({ message: "llvm-cov is neither a part of this Rust nor in target/coverage/llvm" });
  const env = {
    CARGO_TARGET_DIR: join(coverage, "build"), CARGO_INCREMENTAL: "0", CARGO_PROFILE_DEV_DEBUG: "0", RUSTFLAGS: "-Cinstrument-coverage",
    LLVM_PROFILE_FILE: join(coverage, "raw/%m.profraw"), VIVIANITE_ANSWERS: join(TARGET, folder),
  };
  yield* attempt("target/coverage/raw", () => rm(join(coverage, "raw"), { recursive: true, force: true }));
  const built = yield* text(["cargo", "test", "-j2", "-p", "vivianite", "--locked", "--test", "java", "--no-run"], env);
  const binary = join(ROOT, /Executable .*\((.*)\)/.exec(built)![1]!.replace(`${ROOT}/`, ""));
  yield* text([binary], env);
  const profile = join(coverage, "all.profdata");
  const raw = [...new Bun.Glob("*.profraw").scanSync(join(coverage, "raw"))].map((it) => join(coverage, "raw", it));
  yield* text([join(found, "llvm-profdata"), "merge", "-sparse", ...raw, "-o", profile]);
  const about = [binary, `-instr-profile=${profile}`, "--use-color=false", ...["generated", "by_hand", "rewriter", "text", "json.rs"].map((it) => `crates/vivianite/src/${it}`)];
  const lines = yield* text([join(found, "llvm-cov"), "show", ...about]);
  const missed: string[] = [];
  let file = "", last = 0;
  for (const line of lines.split("\n")) {
    if (line.startsWith("/") && line.endsWith(":")) [file, last] = [line.slice(0, -1).split("/src/").pop()!, 0];
    const [, number, times, code] = /^ *(\d+)\| *([\d.kMG]*)\|(.*)$/.exec(line) ?? [];
    if (times !== "0" || SAYS_NOTHING.test(code!.trim())) continue;
    if (Number(number) !== last + 1) missed.push(`== ${file}:${number}`);
    last = Number(number);
    missed.push(`  ${code!.trim()}`);
  }
  yield* attempt("missed.txt", () => Bun.write(join(coverage, "missed.txt"), `${missed.join("\n")}\n`));
  const total = (yield* text([join(found, "llvm-cov"), "report", ...about])).split("\n").find((it) => it.startsWith("TOTAL"))!.split(/ +/);
  yield* Console.log(`${Number(total[7]) - Number(total[8])} of ${total[7]} lines reached, ${total[9]}. The others are in target/coverage/missed.txt`);
});

/** ClientboundPackets1_9_3 -> clientbound_play_1_9_3 */
const moduleName = (set: string, direction: string, state: string) =>
  [direction === "to-client" ? "clientbound" : "serverbound", state.toLowerCase(), ...(/Packets(\d.*)$/.exec(set)?.slice(1) ?? [])].join("_");

const PACKETS = `//! Generated by \`bun run oracle packets\` in tools/java-oracle from what the running Java registers. Do not edit.

use crate::packet::{Direction, PacketSet, PacketType, State};

macro_rules! packets {
    ($($module:ident $java:ident $direction:ident $state:ident: $($packet:ident)*;)*) => {
        $(
            #[doc = concat!("\`", stringify!($java), "\`")]
            pub mod $module {
                use super::*;

                #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
                enum Id {
                    $($packet),*
                }

                $(pub const $packet: PacketType =
                    PacketType { name: stringify!($packet), id: Id::$packet as u8, state: State::$state, direction: Direction::$direction };)*

                pub const ALL: &PacketSet = &PacketSet {
                    name: stringify!($java),
                    direction: Direction::$direction,
                    state: State::$state,
                    types: &[$($packet),*],
                };
            }
        )*

        /// Every set of packets, by its name in Java
        pub const SETS: &[&PacketSet] = &[$($module::ALL),*];
    };
}

packets! {
`;

const packets = Effect.gen(function* () {
  yield* java("Oracle", [STORED, "5"]);
  const lines = (yield* attempt("packets.txt", () => Bun.file(join(STORED, "packets.txt")).text())).trim().split("\n");
  const sets = lines.map((line) => {
    const [set, direction, state, ...names] = line.split(" ") as [string, string, string, ...string[]];
    const title = (it: string) => it[0]! + it.slice(1).toLowerCase();
    return `    ${moduleName(set, direction, state)} ${set} ${direction === "to-client" ? "Clientbound" : "Serverbound"} ${title(state)}: ${names.join(" ")};\n`;
  });
  yield* attempt("packets.rs", () => Bun.write(join(ROOT, "crates/vivianite/src/packets.rs"), `${PACKETS}${sets.join("")}}\n`));
});

const [command = "compare", argument] = process.argv.slice(2);
const effort = argument ?? "100";
const main: Effect.Effect<unknown, OracleError> =
  command === "compare" && /^[1-9]\d*$/.test(effort) ? compare(effort)
  : command === "replay" && argument !== undefined ? replay(argument)
  : command === "cover" ? cover(argument ?? "answers")
  : command === "store" ? java("Oracle", [STORED, "5"])
  : command === "packets" ? packets
  : command === "steps" ? java("Steps", [], join(TARGET, "steps.tsv"))
  : Effect.fail(new OracleError({ message: USAGE }));

process.exitCode = await Effect.runPromise(main.pipe(
  Effect.as(0),
  Effect.catch((error) => Console.error(error.message).pipe(Effect.as(1))),
));
