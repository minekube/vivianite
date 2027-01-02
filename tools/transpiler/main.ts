/**
 * Writes the steps in crates/vivianite/src/generated from the Java of the pinned upstreams.
 *
 * What it can't translate is refused with its place in Java and is `NotPorted` in Rust. A function in crates/vivianite/src/by_hand stands
 * for such a method or handler if a comment says so: `// Instead of: Class.method/2 #1a2b3c4d`, for a handler with `PACKET` behind the
 * method that registers it. The number is that of the Java, so that a change of it is seen.
 */

import { Console, Data, Effect } from "effect";
import { mkdir, readdir, rm } from "node:fs/promises";
import { join } from "node:path";
import { type Class, type Node, Program } from "./src/tree.ts";
import { HEADER, type Item, type Refusal, StepWriter } from "./src/step.ts";
import { Versions } from "./src/versions.ts";
import { type ByHand, type Known, stepOf, Vivianite } from "./src/world.ts";

class TranspilerError extends Data.TaggedError("TranspilerError")<{ readonly message: string }> {}

const ROOT = join(import.meta.dir, "../..");
const SOURCE = join(ROOT, "crates/vivianite/src");
const TARGET = join(SOURCE, "generated");
const WORK = join(ROOT, "target/transpiler/generated");

/** The steps that there is Rust for, by their packages in Java */
const STEPS = ["v26_1to26_2", "v26_2to26_1", "v26_3to26_4", "v26_4to26_4_1", "v26_4_1to26_4", "v26_4to26_3",
  "v1_21_5to1_21_6", "v1_21_6to1_21_7", "v1_21_7to1_21_6", "v1_21_7to1_21_9",
  "v1_21_9to1_21_11", "v1_21_11to1_21_9", "v1_21_11to26_1", "v26_1to1_21_11",
  "v1_21_9to1_21_7", "v26_2to26_3", "v26_3to26_2", "v1_21_6to1_21_5", "v1_21_5to1_21_4", "v1_21_4to1_21_5", "v1_21_2to1_21_4", "v1_21_4to1_21_2", "v1_21to1_21_2", "v1_21_2to1_21", "v1_20_5to1_21", "v1_21to1_20_5", "v1_20_3to1_20_5", "v1_20_5to1_20_3", "v1_20_2to1_20_3", "v1_20_3to1_20_2", "v1_20to1_20_2", "v1_20_2to1_20", "v1_19_4to1_20", "v1_20to1_19_4", "v1_19_1to1_19_3", "v1_19_3to1_19_1", "v1_19to1_19_1", "v1_19_1to1_19", "v1_18_2to1_19", "v1_19to1_18_2", "v1_18to1_18_2", "v1_18_2to1_18", "v1_17_1to1_18", "v1_18to1_17_1", "v1_17to1_17_1", "v1_17_1to1_17", "v1_16_4to1_17", "v1_17to1_16_4", "v1_16_1to1_16_2", "v1_16_2to1_16_1", "v1_16_3to1_16_4", "v1_16_4to1_16_3", "v1_16_2to1_16_3", "v1_16_3to1_16_2", "v1_16to1_16_1", "v1_16_1to1_16", "v1_15_2to1_16", "v1_16to1_15_2", "v1_15_1to1_15_2", "v1_15_2to1_15_1", "v1_15to1_15_1", "v1_15_1to1_15", "v1_14_4to1_15", "v1_15to1_14_4",
  "v1_7_6_10to1_7_2_5", "v1_8to1_7_6_10", "v1_8to1_9", "v1_9to1_8", "v1_9to1_9_1", "v1_9_1to1_9", "v1_9_1to1_9_3", "v1_9_3to1_9_1", "v1_9_3to1_10", "v1_10to1_9_3", "v1_10to1_11", "v1_11to1_10", "v1_11to1_11_1", "v1_11_1to1_11", "v1_11_1to1_12", "v1_12to1_11_1", "v1_12to1_12_1", "v1_12_1to1_12", "v1_12_1to1_12_2", "v1_12_2to1_12_1",
  "v1_12_2to1_13", "v1_13to1_12_2", "v1_13to1_13_1", "v1_13_1to1_13", "v1_13_1to1_13_2", "v1_13_2to1_13_1", "v1_13_2to1_14", "v1_14to1_13_2", "v1_14to1_14_1", "v1_14_1to1_14", "v1_14_1to1_14_2", "v1_14_2to1_14_1", "v1_14_2to1_14_3", "v1_14_3to1_14_2", "v1_14_3to1_14_4", "v1_14_4to1_14_3", "v1_19_3to1_19_4", "v1_19_4to1_19_3"];

const USAGE = `bun run transpile <command>
  read              reads the Java again, after the pins have moved
  generate          writes all steps
  check             whether they are what the Java gives
  stats [steps]     how much of the steps is translated, and what the next shapes would bring. A pattern or nothing for all of them.
  refused <steps>   each refused place, or with \`shapes\` behind it what they have in common`;

const attempt = <A>(message: string, action: () => Promise<A>) =>
  Effect.tryPromise({ try: action, catch: (error) => new TranspilerError({ message: `${message}: ${error instanceof Error ? error.message : String(error)}` }) });
const read = (path: string) => attempt(path, () => Bun.file(join(ROOT, path)).text());

const run = (command: string[], cwd = ROOT) => attempt(command[0]!, async () => {
  const child = Bun.spawn(command, { cwd, stdout: "pipe", stderr: "pipe" });
  const [text, error, code] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text(), child.exited]);
  if (code !== 0) throw new Error(error.slice(0, 6000));
  return text;
});

const matches = (text: string, pattern: RegExp) => [...text.matchAll(pattern)];

/** The Java of a method or a handler as a number that doesn't change with its place in the file */
const content = (node: Node): string => {
  const text = JSON.stringify(node, (key, value) => (["l", "e", "loops", "lambdas", "handled"].includes(key) ? undefined : value));
  return new Bun.CryptoHasher("sha256").update(text).digest("hex").slice(0, 8);
};

/** `// Instead of: Class.method/2 PACKET #1a2b3c4d`, for the step that the file is named after */
const readByHand = Effect.gen(function* () {
  const all = new Map<string, ByHand>();
  const partly = new Set<string>();
  const needs: { step: string; method: string }[] = [];
  const code: string[] = [];
  const folder = join(SOURCE, "by_hand");
  for (const file of (yield* attempt(folder, () => readdir(folder, { recursive: true }))).sort()) {
    if (!file.endsWith(".rs") || file === "mod.rs") continue;
    const path = file.replace(/(\/mod)?\.rs$/, "").split("/");
    const step = path[0]!;
    const text = yield* read(`crates/vivianite/src/by_hand/${file}`);
    code.push(text);
    const lines = text.split("\n");
    for (const [index, line] of lines.entries()) {
      partly.add(/^\/\/ Partly from: (.*)$/.exec(line)?.[1] ?? "");
      const method = /^\/\/ Needs: ([\w.]+\/\d+|\w+\.[A-Z_]+)$/.exec(line)?.[1];
      if (method) needs.push({ step, method });
      const it = /^ *\/\/ Instead of: ([\w.]+\/\d+|[A-Z]\w*)(?: ([\w/]+))? #(\w+)$/.exec(line);
      if (!it) {
        if (line.includes("Instead of:")) yield* new TranspilerError({ message: `${file}:${index + 1} says nothing that can be read` });
        continue;
      }
      const head = lines.slice(index).find((one) => /^ *pub(?:\(crate\))? (fn|struct) /.test(one)) ?? "";
      const name = /^ *pub(?:\(crate\))? (?:fn|struct) (\w+)/.exec(head)?.[1];
      if (!name) return yield* new TranspilerError({ message: `${file}:${index + 1} is about no function` });
      all.set(`${step} ${it[1]}${it[2] ? `#${it[2]}` : ""}`, { path: ["crate::by_hand", ...path].join("::"), name, content: it[3]!, isPart: head.includes("-> Result<&'a mut Compound, Error>"), takesNothing: head.split(/, (?=\w+: )/).map((one) => one.includes(": Option<&")).reverse(), isHandle: /^#\[derive\(.*\bCopy\b/.test(lines.slice(index + 1).find((one) => !/^\/\//.test(one)) ?? "") && head.includes("struct"), keepsReceiver: /\(context: &mut Context<'_>, this: &(?!mut )/.test(head), takesContext: /^pub\(crate\) fn \w+\((context|_): &mut Context<'_>, /.test(head) });
    }
  }
  return { all, partly, needs, code };
});

const load = Effect.gen(function* () {
  const settings = new Map<string, string>();
  for (const via of ["ViaVersion/common/src/main/resources/assets/viaversion", "ViaBackwards/common/src/main/resources/assets/viabackwards", "ViaRewind/common/src/main/resources/assets/viarewind"]) {
    for (const [, key, value] of matches(yield* read(`upstream/${via}/config.yml`), /^([\w-]+): *(["']?)(.*?)\2 *$/gm).map((it) => [it[0], it[1], it[3]] as const)) settings.set(key!, value!);
  }
  const { all: byHand, partly, needs, code } = yield* readByHand;
  const sets = matches(yield* read("crates/vivianite/src/packets.rs"), /^    (\w+) (\w+) (Clientbound|Serverbound) (\w+): ([^;]+);/gm);
  const known: Known = {
    packets: new Map(sets.map((it) => [it[2]!, it[1]!])),
    sets: new Map(sets.map((it) => [it[1]!, { direction: it[3]!, state: it[4]!, names: new Set(it[5]!.split(/\s+/)) }])),
    types: new Map(matches(yield* read("crates/vivianite/src/types/mod.rs"), /^    ([A-Z][A-Z_\d]*): ([^=]+) = (.*);$/gm).map((it) =>
      [it[1]!, { optional: /^(Optional|CompoundTag$|AnyTag|OptionalTag|OptionalVarInt)/.test(it[2]!), type: it[2]!, value: it[3]! }] as const).concat([["HASHED_ITEM", { optional: false, type: "HashedItemType", value: "HashedItemType" }]])),
    components: new Set(matches(yield* read("crates/vivianite/src/item/components.rs"), /^    ([A-Z][A-Z_\d]*) "/gm).map((it) => it[1]!)),
    componentNames: new Map(matches(yield* read("crates/vivianite/src/item/components.rs"), /^    ([A-Z][A-Z_\d]*) "([^"]+)"/gm).map((it) => [it[1]!, it[2]!] as const)),
    tables: new Set(matches(yield* read("crates/vivianite/src/data/tables.rs"), /^pub static (\w+):/gm).map((it) => it[1]!)),
    versions: new Set(),
    byHand,
    partlyByHand: partly,
    needs,
    codeByHand: code,
    settings,
  };
  const tree = join(ROOT, "target/transpiler/tree.jsonl");
  if (!(yield* attempt(tree, () => Bun.file(tree).exists()))) yield* run(["sh", "tools/transpiler/read.sh"]);
  const program = new Program(yield* read("target/transpiler/tree.jsonl"));
  const versions = new Versions(program, known.components);
  for (const it of versions.known.keys()) known.versions.add(`TYPES_${it}`);
  const world = new Vivianite(program, known);
  return { world, known, versions };
});

interface Generated {
  /** By the path below `generated` */
  files: Map<string, string>;
  steps: { name: string; refusals: Refusal[]; statements: number }[];
}

const REFERENCE = /crate::generated::(\w+)::(\w+)::(\w+)/g;

/** What is by hand often calls a module by a shorter name */
const withFullNames = (code: string): string => {
  const names = [...code.matchAll(/^use (crate::generated::\w+::(\w+))(?: as (\w+)|::\{([^}]*)\})?;$/gm)].flatMap(([, path, module, alias, inside]) => [
    ...(inside === undefined || /\bself\b/.test(inside) ? [[alias ?? module!, path!] as const] : []),
    ...(inside ?? "").split(",").map((it) => it.trim()).filter((it) => it && it !== "self").map((it) => [it, `${path}::${it}`] as const),
  ]);
  return names.reduce((sum, [name, path]) => `${sum}\n${[...code.matchAll(new RegExp(`(?<![\\w:])${name}(::\\w+)?`, "g"))].map((it) => `${path}${it[1] ?? ""}`).join("\n")}`, code);
};

const translate = (world: Vivianite, steps: string[]) => Effect.gen(function* () {
  const written = steps.map((name) => {
    const step = world.steps.get(name)!;
    const before = world.handlers.length;
    const writer = new StepWriter(world, step);
    const { root } = writer.write();
    for (const it of world.known.needs) if (it.step === step.name) writer.need(it.method);
    const refusals = [...writer.refusals, ...world.handlers.slice(before).map((it) => ({ file: it.of.file.split("/").at(-1)!, line: it.at.l, shape: it.shape, statements: it.statements }))];
    return { step, root, refusals };
  });
  const items = new Map<string, Item>();
  const add = (it: Item) => items.set(`${it.module}::${it.name}`, it);
  for (const it of world.written.values()) {
    if (it.code && !it.byHand) add({ module: it.module, name: it.name, code: it.code, line: it.method.node.l, file: it.method.of.file });
  }
  for (const [name, code] of world.structs) {
    const of = world.program.classes.get(name)!;
    if (code) add({ module: world.moduleOf(of), name: world.name(of), code, line: 0, file: of.file });
  }
  for (const [name, { module, code }] of world.statics) add({ module, name: /(?:static|fn) (\w+)/.exec(code)![1]!, code, line: -1, file: world.program.classes.get(name.slice(0, name.lastIndexOf(".")))?.file ?? null });
  for (const it of world.extras.values()) add({ line: 1e6, file: null, ...it });

  // Only what a step reaches
  const reached = new Map<string, Item>();
  const open = [...written.map((it) => it.root), ...world.known.codeByHand.map((it) => [...withFullNames(it).matchAll(REFERENCE)].filter((one) => items.has(one[0]) || written.some((own) => own.step.name === one[1])).map((one) => one[0]).join("\n"))];
  const missing = new Set<string>();
  for (const code of open) {
    for (const it of code.matchAll(REFERENCE)) {
      const item = items.get(it[0]);
      if (!item) missing.add(`Nothing is called ${it[0]}, only ${[...items.keys()].filter((one) => one.startsWith(`crate::generated::${it[1]}::`) && one.endsWith(`::${it[3]}`)).join(", ") || [...world.written.values()].filter((one) => one.module === `crate::generated::${it[1]}::${it[2]}` && one.name.startsWith(it[3]!)).map((one) => one.name).join(", ") || "what is elsewhere"}`);
      if (!item || reached.has(it[0])) continue;
      reached.set(it[0], item);
      open.push(item.code);
    }
  }
  if (missing.size > 0) return yield* new TranspilerError({ message: [...missing].join("\n") });
  const modules = Map.groupBy(reached.values(), (it) => it.module);
  const files = new Map<string, string>();
  const folders = new Map<string, string[]>();
  const refusedFiles = new Set(written.flatMap((it) => it.refusals.map((one) => one.file)));
  const title = (all: (string | null)[]) => [...new Set(all.filter((it) => it !== null))].map((file) => {
    const of = [...world.program.classes.values()].filter((it) => it.file === file).flatMap((it) => it.methods);
    // A class that all share has more than what one step asks for
    const isWhole = !world.known.partlyByHand.has(file) && !refusedFiles.has(file.split("/").at(-1)!) && (stepOf(file) !== null || of.every((it) => reached.has(`${world.moduleOf(it.of)}::${it.name}`)));
    return `// ${isWhole ? "Ported" : "Partly"} from: ${file}`;
  }).join("\n");
  for (const [module, all] of modules) {
    const [, , folder, name] = module.split("::") as [string, string, string, string];
    all.sort((a, b) => a.line - b.line || a.name.localeCompare(b.name));
    const code = all.map((it) => it.code).join("\n\n").replaceAll(`${module}::`, "");
    const uses = ["use crate::java::prelude::*;", ...(folder !== "api" && /\bRULES\b/.test(code) ? ["use super::RULES;"] : [])];
    files.set(`${folder}/${name}.rs`, `${HEADER}\n${title(all.map((it) => it.file))}\n\n${uses.join("\n")}\n\n${code}\n`);
    folders.set(folder, [...(folders.get(folder) ?? []), name]);
  }
  for (const { step, root } of written) {
    const modules = (folders.get(step.name) ?? []).sort().map((it) => `mod ${it};`);
    files.set(`${step.name}/mod.rs`, `${HEADER}\n${title([step.protocol.file])}\n\n${modules.map((it) => `pub(crate) ${it}`).join("\n")}\n\nuse crate::java::prelude::*;\n\n${root}\n`);
  }
  // What all share, and parts of steps that aren't here themselves
  for (const [folder, all] of folders) {
    if (!files.has(`${folder}/mod.rs`)) files.set(`${folder}/mod.rs`, `${HEADER}\n\n${all.sort().map((it) => `pub(crate) mod ${it};`).join("\n")}\n`);
  }
  const all = [...new Set([...files.keys()].map((it) => it.split("/")[0]!))].sort();
  files.set("mod.rs", `${HEADER}
//! Nothing that can panic is allowed here either. Only what is a matter of taste isn't asked for.
#![allow(unused_imports, unused_mut, unused_variables, unused_parens, unused_braces, unreachable_code, unused_assignments, dead_code)]
#![allow(clippy::style, clippy::complexity, clippy::pedantic, clippy::perf, clippy::manual_unwrap_or_default, clippy::vec_init_then_push)]

${[...all, "versions"].map((it) => `pub(crate) mod ${it};`).join("\n")}

/// All steps that are translated
pub(crate) static STEPS: &[&dyn crate::protocol::Protocol] = &[
${written.map(({ step }) => `&${step.name}::${step.protocol.simple},`).join("\n")}
];
`);
  const done = (name: string) => [...world.written.values()].filter((it) => it.code && !it.byHand && it.step?.name === name).reduce((sum, it) => sum + it.statements, 0);
  return { files, steps: written.map((it) => ({ name: it.step.name, refusals: it.refusals, statements: done(it.step.name) })) } satisfies Generated;
});

/** Whether everything that is written by hand still stands for the same Java */
const checkByHand = (world: Vivianite, known: Known) => Effect.gen(function* () {
  const problems: string[] = [];
  for (const [title, it] of known.byHand) {
    // Only what is by hand itself asks for some of them
    const node = world.usedByHand.get(it) ?? world.methodOf(title);
    if (!node) problems.push(`${title} stands for nothing`);
    else if (content(node) !== it.content) problems.push(`${title}: the Java is #${content(node)}`);
    for (const [own, other] of world.sharedByHand) if (own === it && content(other) !== it.content) problems.push(`${title}: stands for other Java too, #${content(other)}`);
  }
  if (problems.length > 0) yield* new TranspilerError({ message: problems.join("\n") });
});

const generateAll = Effect.gen(function* () {
  const { world, known, versions } = yield* load;
  const all = yield* translate(world, STEPS);
  for (const [version, { message }] of versions.refused) yield* new TranspilerError({ message: `${version}: ${message}` });
  all.files.set("versions.rs", `${HEADER}\n${versions.files().map((it) => `// Ported from: ${it}`).join("\n")}\n\nuse crate::chunk::*;\nuse crate::entity_data::Kind;\nuse crate::item::components::*;\nuse crate::item::{Components, ItemFormat, LazyComponents};\nuse crate::particle::*;\nuse crate::data::tables;\nuse crate::version_types::VersionTypes;\nuse std::sync::LazyLock;\n\n${versions.code()}\n`);
  yield* checkByHand(world, known);
  // rustfmt finds the files through the modules
  yield* attempt(WORK, () => rm(WORK, { recursive: true, force: true }));
  for (const [path, code] of all.files) yield* attempt(path, () => Bun.write(join(WORK, path), code));
  yield* run(["rustfmt", "--edition", "2024", "--config-path", join(ROOT, "rustfmt.toml"), join(WORK, "mod.rs")]);
  const files = new Map<string, string>();
  for (const path of all.files.keys()) files.set(path, yield* attempt(path, () => Bun.file(join(WORK, path)).text()));
  return { ...all, files };
});

const existing = attempt(TARGET, async () => (await readdir(TARGET, { recursive: true })).filter((it) => it.endsWith(".rs")).sort()).pipe(Effect.catch(() => Effect.succeed([] as string[])));

const summary = ({ files, steps }: Generated) => Effect.gen(function* () {
  for (const { name, refusals, statements } of steps) {
    const lost = refusals.reduce((sum, it) => sum + it.statements, 0);
    yield* Console.log(`${name}: ${statements} statements translated${refusals.length > 0 ? `, ${refusals.length} places refused with ${lost} statements` : ""}`);
  }
  yield* Console.log(`${files.size} files with ${[...files.values()].reduce((sum, it) => sum + it.split("\n").length - 1, 0)} lines`);
});

const generate = Effect.gen(function* () {
  const all = yield* generateAll;
  for (const path of yield* existing) if (!all.files.has(path)) yield* attempt(path, () => rm(join(TARGET, path)));
  for (const [path, code] of all.files) {
    yield* attempt(path, () => mkdir(join(TARGET, path, ".."), { recursive: true }));
    yield* attempt(path, () => Bun.write(join(TARGET, path), code));
  }
  yield* summary(all);
});

const check = Effect.gen(function* () {
  const { files } = yield* generateAll;
  const known = yield* existing;
  const wrong = known.filter((it) => !files.has(it));
  for (const [path, code] of files) {
    if (!known.includes(path) || (yield* attempt(path, () => Bun.file(join(TARGET, path)).text())) !== code) wrong.push(path);
  }
  if (wrong.length > 0) yield* new TranspilerError({ message: `Not what the Java gives, run \`bun run transpile generate\`:\n${wrong.join("\n")}` });
  yield* Console.log(`${files.size} files are what the Java gives`);
});

const chosen = (world: Vivianite, pattern: string | undefined) => [...world.steps.keys()].filter((it) => new RegExp(pattern ?? ".").test(it));

/** All methods of the steps, whether something reaches them or not */
const stats = (pattern: string | undefined) => Effect.gen(function* () {
  const { world } = yield* load;
  const steps = new Set(chosen(world, pattern));
  const SKIPPED = /^(<init>|createPacketTypesProvider|get\w*Rewriter|types|mappedTypes|createStorables|equals|hashCode|toString)$/;
  const own = (of: Class) => steps.has(stepOf(of.file) ?? "");
  const all = [...world.program.classes.values()].filter(own).flatMap((of) => of.methods.filter((it) => it.node.body && !SKIPPED.test(it.name) && !of.name.includes(".At")).map((it) =>
    world.write(it, world.steps.get(stepOf(of.file)!) ?? null, of.name)));
  const sum = (of: { statements: number }[]) => of.reduce((all, it) => all + it.statements, 0);
  const good = all.filter((it) => !it.refused);
  const lost = world.handlers.filter((it) => own(it.of));
  const percent = (it: number) => `${(100 * it / Math.max(sum(all), 1)).toFixed(1)} %`;
  yield* Console.log(`${steps.size} steps: ${good.length} of ${all.length} methods, ${sum(good) - sum(lost)} of ${sum(all)} statements (${percent(sum(good) - sum(lost))}), ${lost.length} handlers refused`);
  const shapes = new Map<string, { count: number; statements: number; at: string }>();
  for (const it of [...all.filter((one) => one.refused).map((one) => ({ ...one.refused!, statements: one.statements })), ...lost]) {
    const known = shapes.get(it.shape) ?? { count: 0, statements: 0, at: `${it.of.file.split("/").at(-1)}:${it.at.l}` };
    shapes.set(it.shape, { ...known, count: known.count + 1, statements: known.statements + it.statements });
  }
  for (const [shape, it] of [...shapes].sort((a, b) => b[1].statements - a[1].statements).slice(0, 60)) {
    yield* Console.log(`${String(it.statements).padStart(6)}${String(it.count).padStart(5)}  ${shape}  ${it.at}`);
  }
});

const refused = (pattern: string | undefined, isByShape: boolean) => Effect.gen(function* () {
  const { world } = yield* load;
  const { steps } = yield* translate(world, chosen(world, pattern));
  if (isByShape) {
    const shapes = Map.groupBy(steps.flatMap((it) => it.refusals), (it) => it.shape);
    const rows = [...shapes].map(([shape, all]) => ({ shape, all, places: new Set(all.map((it) => `${it.file}:${it.line}`)) }));
    for (const { shape, all, places } of rows.sort((a, b) => b.all.length - a.all.length)) {
      yield* Console.log(`${String(all.length).padStart(4)} ${String(all.reduce((sum, it) => sum + it.statements, 0)).padStart(5)}  ${shape}  ${[...places].slice(0, 4).join(" ")}${places.size > 4 ? ` +${places.size - 4}` : ""}`);
    }
    for (const { name, refusals, statements } of steps) yield* Console.log(`${name}: ${statements} statements translated, ${refusals.length} places refused`);
    return;
  }
  for (const { name, refusals, statements } of steps) {
    yield* Console.log(`${name}: ${statements} statements translated`);
    for (const it of refusals) yield* Console.log(`  ${it.file}:${it.line} ${it.shape} (${it.statements})`);
  }
});

const [command, argument, more] = process.argv.slice(2);
const main: Effect.Effect<void, TranspilerError> =
  command === "read" ? Effect.asVoid(run(["sh", "tools/transpiler/read.sh"])) : command === "generate" ? generate : command === "check" ? check :
  command === "stats" ? stats(argument) : command === "refused" && argument ? refused(argument, more === "shapes") : Effect.fail(new TranspilerError({ message: USAGE }));

process.exitCode = await Effect.runPromise(main.pipe(
  Effect.as(0),
  Effect.catch((error) => Console.error(error.message).pipe(Effect.as(1))),
));
