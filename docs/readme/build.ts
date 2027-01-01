// Writes the measured numbers into the README and into benchmarks/RESULTS.md, and draws their charts.
//
//   bun run build                                   after new measurements in benchmarks/results, or a change here
//   bun run check                                   fails if something is out of date
//   bun run build --results <file> --out <folder>   tries results that are not final: both pages and their charts in the folder
import { Console, Data, Effect, Schema } from "effect"
import { mkdir, readdir } from "node:fs/promises"
import { basename, join, relative, resolve } from "node:path"
import { buildsTable, MAIN, mostPlayers, numbers, otherPairs, overview, remarks, Results, shownSystems, smallest, smallestLimits, table } from "./charts.ts"
import { THEMES } from "./svg.ts"

class ReadmeError extends Data.TaggedError("ReadmeError")<{ message: string }> {}

const root = join(import.meta.dir, "../.."), folder = join(root, "benchmarks/results")
const attempt = <A>(what: string, run: () => Promise<A>) =>
  Effect.tryPromise({ try: run, catch: (cause) => new ReadmeError({ message: `Can not ${what}: ${cause}` }) })

const readResults = (file: string) =>
  attempt(`read ${file}`, () => Bun.file(file).json()).pipe(
    Effect.flatMap(Schema.decodeUnknownEffect(Results)),
    Effect.mapError((cause) => new ReadmeError({ message: `${file} is not what it should be: ${cause}` })),
    Effect.map((results) => ({ file: basename(file), results }))
  )
interface Latest { readonly file: string; readonly results: Results }

/** The newest results that may be published, if there are any */
const latestResults = Effect.gen(function*() {
  const files = yield* attempt("list the results", () => readdir(folder)).pipe(Effect.orElseSucceed((): Array<string> => []))
  const all = yield* Effect.forEach(files.filter((it) => it.endsWith(".json")).sort(), (file) => readResults(join(folder, file)))
  return all.filter(({ results }) => results.status === "final").sort((a, b) => b.results.date.localeCompare(a.results.date))[0]
})

const themed = (images: string, name: string, alt: string) => `<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="${images}/${name}-dark.svg">
    <img src="${images}/${name}-light.svg" alt="${alt}" width="640">
  </picture>
</p>`

const SAMPLE = "**SAMPLE DATA, NOT MEASURED WELL ENOUGH TO PUBLISH**"
const nameOf = (pair: string) => pair.replace("-on-", " on ")

/** The part of the README: one look at what matters */
const readmeText = ({ results }: Latest) => {
  const found = smallestLimits(results), { memory_mb, processors } = results.scene, [client, server] = MAIN.split("-on-")
  return [
    `## ${found ? `${found.players} players in ${found.own}` : "In numbers"}`,
    ...(results.status === "trial" ? [SAMPLE] : []),
    ...(found ? [`A container with ${found.own} of memory is enough for ${found.players} players in our benchmark. ${found.java ? `Via on Java needs ${found.java}, with the best heap we found.` : ""}`.trim()] : []),
    themed("docs/images", "smallest", `The smallest container for ${found?.players ?? mostPlayers(results)} players, see the table below`),
    overview(results),
    `Less is better. Clients of ${client} play on a server of ${server}: what a real client and a real server said was recorded, and is played again for each player. Each proxy has ${processors} processors and, except in the first two rows, ${memory_mb.toLocaleString("en-US")} MB. Via on Java is [ViaProxy](https://github.com/ViaVersion/ViaProxy) 3.5.1 on Java 25, which has the original ViaVersion, ViaBackwards and ViaRewind inside. It runs with a tuned heap, and its size is without the Java that it needs. Vivianite is the static program, which Gate downloads and which is in the container. Java fills the heap that it gets, so the smallest container says more than the memory does. Measured on ${results.date} on ${results.machine.name}, and a real server with real players will differ.`,
    `**[All results](benchmarks/RESULTS.md)** also have ViaProxy without any tuning, and other versions. **Measure it yourself** with \`benchmarks/compare.sh --quick\`, or without \`--quick\` for the whole of it. [How it works](benchmarks/README.md)`
  ].join("\n\n")
}

/** benchmarks/RESULTS.md, with everything that was measured */
const resultsText = (latest: Latest | undefined) => {
  const head = ["<!-- Written by docs/readme/build.ts, don't change it by hand -->\n# Vivianite and Via on Java in numbers"]
  if (!latest) return [...head, "There are no final results yet. [README.md](README.md) says how to measure."].join("\n\n") + "\n"
  const { file, results } = latest, { machine, scene } = results, more = remarks(results), builds = buildsTable(results), most = mostPlayers(results)
  const session = (pair: string) => {
    const it = results.sessions.find((it) => it.pair === pair)
    return it ? `To join, a player gets ${it.join_packets.toLocaleString("en-US")} packets (${(it.join_kb / 1000).toFixed(1)} MB) from the server, and then ${Math.round(it.packets_per_second)} in a second (${Math.round(it.kb_per_second)} KB). The client sends ${Math.round(it.client_packets_per_second)}.` : ""
  }
  return [
    ...head,
    ...(results.status === "trial" ? [SAMPLE] : []),
    "All numbers behind the short table in the [README](../README.md). What is compared, what each number means, what they don't tell and how to repeat them is in [README.md](README.md) here.",
    `Measured on ${results.date} on ${machine.name}: ${machine.processor}, ${machine.cores} processors, ${machine.memory_gb} GB, ${machine.system}. Each proxy had ${scene.processors} processors and ${scene.memory_mb.toLocaleString("en-US")} MB${scene.lanes > 1 ? `, and ${scene.lanes} were measured at the same time, each on processors of its own` : ""}. Vivianite is the commit \`${results.commit.slice(0, 9)}\`. [Every single run](results/${file})`,
    "Less is better everywhere. All numbers are the median of at least three runs, with the lowest and the highest. Java takes the heap that it is allowed to have, so the smallest container says more about what is needed than the memory does.",
    ...(more.length ? [more.join(" ")] : []),
    `## ${nameOf(MAIN)}`,
    session(MAIN),
    themed("../docs/images", "numbers", `Vivianite and Via on Java in numbers with ${most} players, see the table below`),
    table(results, MAIN),
    "Both forms of ViaProxy are the original Via on Java. The tuned one is in the README and in the picture.",
    ...otherPairs(results).flatMap((pair) => [`## ${nameOf(pair)}`, session(pair), table(results, pair)]),
    ...(builds ? ["## The two programs for Linux", "Gate downloads the static one, which runs everywhere. It is the one in all tables above.", builds] : []),
    "## What was started",
    shownSystems(results).map(({ command, id, version }) => `- \`${id}\`, ${version}: \`${command.join(" ")}\``).join("\n")
  ].join("\n\n") + "\n"
}

const program = Effect.gen(function*() {
  const option = (name: string) => {
    const at = process.argv.indexOf(name)
    return at < 0 ? undefined : process.argv[at + 1]
  }
  const [trial, out] = [option("--results"), option("--out")]
  if (trial !== undefined && (out === undefined || !relative(resolve(out), root))) {
    return yield* new ReadmeError({ message: "--results needs --out with another folder, as they must not get into the README" })
  }
  const latest = trial === undefined ? yield* latestResults : yield* readResults(resolve(trial))
  const target = out ?? root, images = join(target, "docs/images")
  const files: Array<readonly [string, string]> = latest ? THEMES.flatMap((theme) => [
    [join(images, `smallest-${theme.name}.svg`), smallest(theme, latest.results)] as const,
    [join(images, `numbers-${theme.name}.svg`), numbers(theme, latest.results)] as const
  ]) : []
  const old = yield* attempt("read the README", () => Bun.file(join(root, "README.md")).text())
  const parts = old.split(/(?<=<!-- numbers:start[^\n]*-->\n)[^]*?(?=<!-- numbers:end -->)/)
  if (parts.length !== 2) return yield* new ReadmeError({ message: "The README has no place for the numbers" })
  files.push([join(target, "README.md"), `${parts[0]}${latest ? `${readmeText(latest)}\n` : ""}${parts[1]}`])
  files.push([join(target, "benchmarks/RESULTS.md"), resultsText(latest)])
  const changed = yield* Effect.filter(files, ([file, content]) =>
    attempt(`read ${file}`, async () => !(await Bun.file(file).exists()) || (await Bun.file(file).text()) !== content))
  if (process.argv.includes("--check")) {
    if (changed.length === 0) return yield* Console.log("The numbers are up to date")
    return yield* new ReadmeError({ message: `Out of date, run \`bun run build\` in docs/readme:\n${changed.map(([file]) => file).join("\n")}` })
  }
  yield* Effect.forEach([images, join(target, "benchmarks")], (it) => attempt("make the folders", () => mkdir(it, { recursive: true })))
  yield* Effect.forEach(changed, ([file, content]) => attempt(`write ${file}`, () => Bun.write(file, content)))
  yield* Console.log(`${changed.length} of ${files.length} files changed`)
})

await Effect.runPromise(program.pipe(
  Effect.catch((error) => Console.error(error.message).pipe(Effect.andThen(Effect.sync(() => { process.exitCode = 1 }))))
))
