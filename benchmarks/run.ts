#!/usr/bin/env bun
// Measures Vivianite, vialite and ViaProxy. README.md says how, `bun run.ts --help` with which options.
import { Console, Effect, Schedule } from "effect"
import { existsSync, mkdirSync } from "node:fs"
import { cp, readdir, writeFile } from "node:fs/promises"
import { cpus, loadavg, platform, release, totalmem } from "node:os"
import { basename, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { parseArgs } from "node:util"
import { CLIENTS, container, docker, DockerError, execute, inspect, machineName, network, PROXY } from "./docker.ts"
import { events, memoryIn, refaults, samples, steps, type Event } from "./measure.ts"
import {
  folder, type LimitRun, MAIN, median, read, type Results, ROUNDS, rounded, type Run, type SceneRun, type Session, smallestLimit, type StartRun, summarize, type System, whyTrial, write
} from "./results.ts"
import { smallest } from "./search.ts"
import { SERVER_ADDRESS, type Variant, VARIANTS } from "./systems.ts"

const USAGE = `bun run.ts [build] [scene] [start] [limits]     without a name all of them

  --systems <a,b>    ${VARIANTS.map((it) => it.id).join(", ")}
  --pairs <a,b>      the folders in sessions/, which record.ts writes (default: all of them)
  --rounds <n>       ${ROUNDS}, every one has another order
  --quick            one round of ${MAIN}, and everything is shorter. Only to see that all of it works
  --flags <a,b>      instead of the usual ones of the systems, to look for better ones
  --jobs <n>         2, how many processors the builds use
  --machine <text>   what the machine is, if its processor doesn't say enough
  --out <file>       results/<date>-<machine>.json. If it is there, only what is missing is measured`

const { positionals, values: options } = parseArgs({
  args: Bun.argv.slice(2),
  allowPositionals: true,
  options: {
    help: { type: "boolean" }, quick: { type: "boolean", default: false }, systems: { type: "string" }, pairs: { type: "string" }, rounds: { type: "string" },
    flags: { type: "string" }, jobs: { type: "string", default: "2" }, machine: { type: "string" }, out: { type: "string" }
  }
})
if (options.help) {
  console.log(USAGE)
  process.exit(0)
}

const here = fileURLToPath(new URL(".", import.meta.url)), root = resolve(here, ".."), built = join(root, "target/bench")
const sessions = join(here, "sessions"), images = join(here, "images")
const does = (part: string) => positionals.length === 0 || positionals.includes(part)
const rounds = Number(options.rounds ?? (options.quick ? 1 : ROUNDS))

/** In seconds. Java compiles most of its code when the first players come, so they play for longest before anything counts. */
const STEPS = options.quick ? [{ players: 20, warm_up: 10, seconds: 10 }] : [{ players: 20, warm_up: 45, seconds: 20 }, { players: 100, warm_up: 15, seconds: 20 }]
const LIMIT_STEP = { warm_up: 10, seconds: 10 }
const [PROCESSORS, MEMORY] = [4, 2048]
const [IDLE, REST] = [8, 10]
const LIMITS = [6, 8, 12, 16, 20, 24, 32, 40, 48, 64, 80, 96, 128, 160, 192, 256, 320, 384, 512, 640, 768, 1024, 1536, MEMORY]
/** Pages of 4 kB in a second. With more of them the proxy reads its own program from the disk all the time. */
const THRASHING = 250
/** Less than this of what it should has gone through, as the proxy didn't take it */
const ENOUGH = 0.97

const heapOf = (flags: ReadonlyArray<string>) => Number(flags.join(" ").match(/-Xmx(\d+)m/)?.[1] ?? 0)
const quietly = <A, E>(effect: Effect.Effect<A, E>) => effect.pipe(Effect.ignore)

/** The programs of this checkout, as they are released: in containers, for the processor of this computer */
const build = Effect.gen(function*() {
  for (const [name, image, before, packages] of [["glibc", "rust:1.100-bookworm", "true", "-p vivianite-proxy -p vivianite-load"], ["musl", "rust:1.100-alpine", "apk add -q musl-dev", "-p vivianite-proxy"]] as const) {
    const target = join(built, name)
    mkdirSync(target, { recursive: true })
    yield* Console.log(`builds ${name}`)
    yield* docker("run", "--rm", "--name", "vivbench-build", "--cpus", options.jobs, "-v", `${root}:/src:ro`, "-v", `${target}:/out`, "-v", "vivbench-cargo:/usr/local/cargo/registry",
      "-e", "CARGO_TARGET_DIR=/out", "-e", "CARGO_INCREMENTAL=0", "-w", "/src", image, "sh", "-c", `${before} && nice -n 19 cargo build -q --release --locked -j${options.jobs} ${packages}`)
  }
})

const file = <A>(run: () => Promise<A>) => Effect.tryPromise({ try: run, catch: (it) => new DockerError({ command: "a file", output: String(it) }) })

const architecture = Effect.runSync(Effect.sync(() => process.arch === "arm64" ? "arm64" : "amd64"))
const VIALITE = {
  arm64: "44909f7716b61b38b82b3a676cd60fee4e982b20c07ef26f91d2c26a4f0bdf5c",
  amd64: "91095652124f3170cee5712bcbec5b096b0c6bef8b129d885e607234b3a47a80"
}[architecture]!

const makeImages = Effect.gen(function*() {
  const context = join(built, "context")
  for (const [image, from, program] of [["tools", "glibc", "vivianite-load"], ["vivianite-musl", "musl", "vivianite"], ["vivianite-glibc", "glibc", "vivianite"], ["vialite"], ["viaproxy"]]) {
    const own = join(context, image!)
    mkdirSync(own, { recursive: true })
    if (from) yield* file(() => cp(join(built, from, "release", program!), join(own, program!)))
    yield* docker("build", "-q", "-t", `vivbench-${image}`, "--build-arg", `ARCH=${architecture}`, "--build-arg", `SHA256=${VIALITE}`, "-f", join(images, `${image}.Dockerfile`), own)
  }
})

const cold = Effect.fn("cold")(function*(variant: Variant) {
  const it = yield* container("cold", ["--network", "none", "--mount", `type=image,source=vivbench-${variant.image},target=/image`, "-v", `${images}/cold.sh:/cold.sh:ro`, "--entrypoint", "bash"], "vivbench-tools", ["/cold.sh"])
  const said = yield* docker("start", "--attach", it)
  // More than this would make everything look smaller than it is
  if (!(Number(said.match(/^cached [\d.]+ ([\d.]+)$/m)?.[1] ?? NaN) <= 2)) return yield* new DockerError({ command: "cold.sh", output: `the files of ${variant.id} stay in the page cache: ${said}` })
})

interface Play {
  readonly variant: Variant
  readonly pair: string
  readonly flags: ReadonlyArray<string>
  readonly memory: number
  readonly steps: ReadonlyArray<typeof STEPS[number]>
  readonly idle: number
  readonly rest: number
}

/** One proxy with its players. Everything that was written, nothing is judged yet. */
const play = (it: Play) =>
  Effect.scoped(Effect.gen(function*() {
    yield* Effect.scoped(cold(it.variant))
    const name = yield* network
    const server = it.pair.split("-on-")[1]!
    yield* file(() => writeFile(join(built, "config.json"), JSON.stringify({ backends: [{ name: "lab", address: SERVER_ADDRESS, bind: "0.0.0.0:25565", version: server }] })))
    const memory = `${it.memory * 1e6}b`
    const proxy = yield* container("proxy", ["--network", name, "--ip", PROXY, "--memory", memory, "--memory-swap", memory, "--cpus", `${PROCESSORS}`, "-v", `${built}/config.json:/config.json:ro`],
      `vivbench-${it.variant.image}`, it.variant.command(server, it.flags))
    const players = yield* container("players", ["--network", name, "--ip", CLIENTS, "--memory", "2g", "--cpus", `${PROCESSORS}`, "--ulimit", "nofile=65536", "--init", "-v", `${sessions}:/sessions:ro`], "vivbench-tools", [
      "/load", "play", "--session", `/sessions/${it.pair}`, "--proxy", `${PROXY}:25565`, "--listen", "0.0.0.0:25565",
      "--steps", it.steps.map((it) => `${it.players}:${it.warm_up}:${it.seconds}`).join(), "--idle", `${it.idle}`, "--rest", `${it.rest}`
    ])
    let load = loadavg()[0]!
    yield* Effect.forkScoped(Effect.repeat(Effect.sync(() => { load = Math.max(load, loadavg()[0]!) }), Schedule.spaced("5 seconds")))
    yield* docker("start", players)
    yield* docker("logs", players).pipe(Effect.filterOrFail((log) => log.includes("\"loaded\""), (log) => new DockerError({ command: "the players", output: log })), Effect.retry({ schedule: Schedule.spaced("100 millis"), times: 300 }))
    yield* docker("start", proxy)
    const watch = yield* container("watch", ["--cgroupns", "host", "-v", "/sys/fs/cgroup:/cg:ro", "--pid", `container:${proxy}`, "--network", `container:${proxy}`, "--cap-add", "SYS_PTRACE", "-v", `${images}/watch.sh:/watch.sh:ro`, "--entrypoint", "bash"],
      "vivbench-tools", ["/watch.sh", (yield* inspect(proxy)).Id, (yield* inspect(players)).Id])
    yield* quietly(docker("start", watch))
    const late = yield* Effect.raceAllFirst([
      docker("wait", players).pipe(Effect.as(false)),
      docker("wait", proxy).pipe(Effect.andThen(Effect.sleep("3 seconds")), Effect.as(false)),
      Effect.sleep("10 minutes").pipe(Effect.as(true))
    ])
    const { State: state } = yield* inspect(proxy), { State: played } = yield* inspect(players)
    const log = yield* docker("logs", players), said = events(log)
    const isWell = said.some(({ event }) => event === "end") && played.ExitCode === 0 && state.Running
    const proxyLog = yield* docker("logs", "--tail", "400", proxy)
    const problem = isWell ? undefined
      : state.OOMKilled ? "the system ended it, as it needed more memory"
      : !state.Running ? `it ended with code ${state.ExitCode}`
      : late ? "it took too long"
      : log.split("\n").findLast((line) => line !== "" && !line.startsWith("{") && !line.startsWith("note:"))?.slice(0, 300) ?? "unknown"
    return { load: rounded(load), started: Date.parse(state.StartedAt), said, samples: samples(yield* docker("logs", watch)), problem, proxyLog }
  }))

type Played = Effect.Success<ReturnType<typeof play>>

const common = ({ variant, pair }: Play, round: number, { load, problem, started }: Played) => ({
  system: variant.id, pair, round, started: new Date(started).toISOString(), load, ...(problem ? { problem } : {})
})
const timeOf = (said: ReadonlyArray<Event>, event: string) => said.find((it) => it.event === event)?.time

const toScene = (it: Play, round: number, result: Played): SceneRun => {
  const { said, samples: all } = result, [idle, left, end] = ["idle", "left", "end"].map((event) => timeOf(said, event))
  const before = idle === undefined ? undefined : memoryIn(all, idle - 4000, idle), rss = idle === undefined ? undefined : memoryIn(all, idle - 4000, idle, "rss")
  const after = left === undefined || end === undefined ? undefined : memoryIn(all, end - 4000, end)
  const middle = (name: string) => {
    const [, median] = (said.find(({ event }) => event === "left")?.[name] ?? []) as ReadonlyArray<number | null>
    return median ? { [name]: median } : {}
  }
  return {
    kind: "scene", ...common(it, round, result),
    ...(before === undefined ? {} : { idle_mb: before }), ...(rss === undefined ? {} : { idle_rss_mb: rss }), ...(after === undefined ? {} : { left_mb: after }),
    steps: steps(all, said), ...middle("join_packets"), ...middle("round_packets")
  }
}

const toStart = (it: Play, round: number, result: Played): StartRun => {
  const [ready, first] = ["ready", "first"].map((event) => timeOf(result.said, event))
  return { kind: "start", ...common(it, round, result), ...(ready ? { ready_ms: ready - result.started } : {}), ...(first ? { first_player_ms: first - result.started } : {}) }
}

/** What each session is, from the tool that plays it */
const describeSession = Effect.fn("describeSession")(function*(pair: string) {
  const said = yield* docker("run", "--rm", "-v", `${sessions}:/sessions:ro`, "vivbench-tools", "/load", "look", "--session", `/sessions/${pair}`, "--json", "yes")
  const hash = new Bun.CryptoHasher("sha256")
  for (const side of ["client.rec", "server.rec"]) hash.update(yield* file(() => Bun.file(join(sessions, pair, side)).arrayBuffer()))
  return { pair, sha256: hash.digest("hex"), ...JSON.parse(said) } as Session
})

const describe = Effect.fn("describe")(function*(variant: Variant) {
  const image = `vivbench-${variant.image}`, size = Effect.fn(function*(path: string, options: ReadonlyArray<string>) {
    const bytes = yield* docker("run", "--rm", "--mount", `type=image,source=${image},target=/image`, "vivbench-tools", "sh", "-c", `du -s${options.join("")}B1 ${path} | cut -f1`)
    return rounded(Number(bytes) / 1e6)
  })
  const found = yield* inspect(image)
  return {
    id: variant.id, name: variant.name, version: variant.version, command: [...found.Config.Entrypoint, ...variant.command("<server>", variant.flags)], image: found.Id,
    image_mb: yield* size("/image", []), program_mb: yield* size(`/image${variant.program}`, ["L"])
  } as System
})

const main = Effect.gen(function*() {
  if (does("build")) yield* build
  if (positionals.length === 1 && positionals[0] === "build") return
  yield* makeImages
  const pairs = options.pairs?.split(",") ?? (options.quick ? [MAIN] : (yield* file(() => readdir(sessions))).sort((a, b) => Number(b === MAIN) - Number(a === MAIN)))
  const ids = options.systems?.split(",")
  const variants = VARIANTS.filter(({ id }) => !ids || ids.includes(id)).map((it) => options.flags ? { ...it, flags: options.flags.split(",") } : it)
  const info = JSON.parse(yield* docker("info", "--format", "json"))
  const date = new Date().toLocaleDateString("sv")
  const out = resolve(options.out ?? join(folder, `${date}-${machineName(info.Architecture)}${options.quick ? "-quick" : ""}.json`))
  const changed = (yield* execute(["git", "-C", root, "status", "--porcelain", "--", "crates", "Cargo.toml", "Cargo.lock", "benchmarks/*.ts", "benchmarks/images"])).trim()
  const now = {
    schema: 1 as const, date, commit: (yield* execute(["git", "-C", root, "log", "-1", "--format=%H", "--", "crates", "Cargo.toml", "Cargo.lock", "benchmarks/*.ts", "benchmarks/images"])).trim(), clean: changed === "",
    machine: {
      name: options.machine ?? basename(out, ".json"), processor: cpus()[0]?.model ?? "unknown", architecture: info.Architecture, cores: cpus().length, memory_gb: Math.round(totalmem() / 2 ** 30),
      system: platform() === "darwin" ? `macOS ${(yield* execute(["sw_vers", "-productVersion"])).trim()}, Docker in ${info.OperatingSystem}` : `${info.OperatingSystem}, ${release()}`, kernel: info.KernelVersion, docker: info.ServerVersion
    },
    scene: { processors: PROCESSORS, memory_mb: MEMORY, steps: STEPS },
    sessions: yield* Effect.forEach(pairs, describeSession),
    systems: yield* Effect.forEach(variants, describe)
  }
  const runs: Array<Run> = []
  if (existsSync(out)) {
    const old = yield* read(out)
    for (const { id, image } of now.systems) {
      const same = old.systems.find((it) => it.id === id)
      if (same && same.image !== image) return yield* new DockerError({ command: out, output: `${id} was another image there. Take another file.` })
    }
    runs.push(...old.runs)
  }
  // Those with two forms of the same only play the one that is in the headline
  const playing = (pair: string) => variants.filter((it) => pair === MAIN || it.only !== "main" || ids)
  const searched = variants.filter((it) => it.limits)
  const COUNTS = STEPS.map((it) => it.players)
  const plan = [
    ...pairs.flatMap((pair) => playing(pair).map(({ id }) => ({ kind: "scene" as const, system: id, pair }))),
    ...variants.map(({ id }) => ({ kind: "start" as const, system: id, pair: MAIN })),
    ...searched.flatMap(({ id }) => COUNTS.map((players) => ({ kind: "limit" as const, system: id, pair: MAIN, players })))
  ]
  const keep = Effect.fn("keep")(function*(run: Run) {
    runs.push(run)
    const results = { ...now, runs }
    const missing = whyTrial(results, plan)
    yield* write(out, { ...results, status: missing.length ? "trial" : "final", missing, summary: summarize(runs) } as Results)
  })
  const say = (text: string) => Console.log(`${new Date().toLocaleTimeString("sv")} ${text}`)
  const ofKind = (kind: Run["kind"], system: string, pair: string, round: number) => runs.some((run) => run.kind === kind && run.system === system && run.pair === pair && run.round === round)
  const explain = ({ problem, proxyLog }: Played) => problem ? Console.log(`    ${problem}\n${proxyLog.split("\n").slice(-8).map((it) => `      ${it.slice(0, 300)}`).join("\n")}`) : Effect.void

  for (let round = 1; round <= rounds; round++) {
    // Every round begins with another one, and every second one goes backwards
    const order = <A>(all: ReadonlyArray<A>) => {
      const turned = [...all.slice(round - 1), ...all.slice(0, round - 1)]
      return round % 2 ? turned : turned.reverse()
    }
    if (does("start")) {
      for (const variant of order(variants)) {
        if (ofKind("start", variant.id, MAIN, round)) continue
        const it: Play = { variant, pair: MAIN, flags: variant.flags, memory: MEMORY, steps: [{ players: 1, warm_up: 0, seconds: 1 }], idle: 0, rest: 0 }
        const result = yield* play(it), run = toStart(it, round, result)
        yield* keep(run)
        yield* say(`start ${round} ${variant.id}: ready after ${run.ready_ms} ms, the first player after ${run.first_player_ms} ms`)
        yield* explain(result)
      }
    }
    if (does("scene")) {
      for (const pair of pairs) {
        for (const variant of order(playing(pair))) {
          if (ofKind("scene", variant.id, pair, round)) continue
          const it: Play = { variant, pair, flags: variant.flags, memory: MEMORY, steps: STEPS, idle: IDLE, rest: REST }
          const result = yield* play(it), run = toScene(it, round, result)
          yield* keep(run)
          yield* say(`scene ${round} ${pair} ${variant.id}: idle ${run.idle_mb} MB, left ${run.left_mb} MB, load ${run.load}, packets ${run.join_packets} + ${run.round_packets}`)
          for (const step of run.steps) {
            yield* Console.log(`    ${step.players}: ${step.container_mb} MB (rss ${step.rss_mb}), ${step.cpu_ms_per_player_second} ms cpu, trip ${step.trip_median_ms} / ${step.trip_p99_ms} / ${step.trip_max_ms} ms, join ${step.join_median_ms} ms, sent ${step.sent}, received ${step.received}, held back ${step.held_back} / ${step.players_held_back}`)
          }
          yield* explain(result)
        }
      }
    }
  }

  if (does("limits")) {
    for (const variant of searched) {
      // From few to many, as who fails with few has no chance with many
      for (const players of COUNTS) {
        if (smallestLimit(runs, variant.id, players, rounds)) continue
        const usual = runs.flatMap((run) => run.kind === "scene" && run.system === variant.id && run.pair === MAIN && !run.problem ? run.steps.filter((it) => it.players === players) : [])
        if (!usual.length) {
          yield* say(`limit of ${variant.id} with ${players} players: it doesn't hold them with ${MEMORY} MB, or has not played the scene`)
          continue
        }
        const [trip, packets] = [median(usual.map((it) => it.trip_median_ms)), median(usual.map((it) => it.sent))]
        const survives = Effect.fn("survives")(function*(index: number, flags: ReadonlyArray<string>, round: number) {
          const limit = LIMITS[index]!
          const known = runs.find((run) => run.kind === "limit" && run.system === variant.id && run.players === players && run.limit_mb === limit && `${run.flags}` === `${flags}` && run.round === round)
          if (known?.kind === "limit") return known.enough
          const it: Play = { variant, pair: MAIN, flags, memory: limit, steps: [{ players, ...LIMIT_STEP }], idle: 0, rest: 0 }
          const result = yield* play(it), [step] = steps(result.samples, result.said)
          const end = timeOf(result.said, "step"), again = end ? refaults(result.samples, end - LIMIT_STEP.seconds * 1000, end) : 0
          // The same loop is at another place in a shorter run, so somewhat less can be sent then
          const enough = !result.problem && step !== undefined && step.trip_median_ms <= 2 * trip + 20 && again <= THRASHING && step.sent >= ENOUGH * 0.8 * packets
          const run: LimitRun = {
            kind: "limit", ...common(it, round, result), players, limit_mb: limit, flags, enough,
            ...(step ? { trip_median_ms: step.trip_median_ms } : {}), refaults_per_second: again
          }
          yield* keep(run)
          yield* say(`limit ${variant.id} ${players} players, ${limit} MB ${flags.join(" ")}: ${enough ? "enough" : "not enough"}${step ? `, trip ${step.trip_median_ms} ms, ${again} pages/s, sent ${step.sent}` : ""}${result.problem ? `, ${result.problem}` : ""}`)
          return enough
        })
        const guess = LIMITS.findIndex((it) => it >= median(usual.map((it) => it.container_mb)) * 0.7)
const shares = variant.limits!(MEMORY).map((_, index) => [`${index}`])
        const flagsFor = (limit: number, [share]: ReadonlyArray<string>) => variant.limits!(LIMITS[limit]!)[Number(share)]!
        yield* smallest({
          limits: LIMITS.length, guess, rounds, groups: [shares], survives: (limit, share, round) => survives(limit, flagsFor(limit, share), round),
          // If the heap was too large for its container, a larger one is as well. If it was too small, a smaller one is.
          isHopeless: (limit, failed, share) => {
            const [before, now] = [failed, share].map((it) => heapOf(flagsFor(limit, it)))
            const wasTooLarge = runs.some((run) => run.kind === "limit" && run.system === variant.id && run.players === players && run.limit_mb === LIMITS[limit] && `${run.flags}` === `${flagsFor(limit, failed)}` && run.problem?.startsWith("the system"))
            return wasTooLarge ? now! > before! : now! < before!
          }
        })
      }
    }
  }
  const missing = whyTrial({ ...now, runs }, plan)
  yield* say(missing.length ? `a trial:\n  ${missing.join("\n  ")}` : "final")
  yield* Console.log(out)
})

const stopped = new AbortController()
for (const signal of ["SIGINT", "SIGTERM"] as const) process.on(signal, () => stopped.abort())
Effect.runPromise(main, { signal: stopped.signal }).catch((error) => {
  console.error(error instanceof Error ? error.message : error)
  process.exit(1)
})
