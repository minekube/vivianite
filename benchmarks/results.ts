// The format of results/<date>-<machine>.json. README.md explains it for readers, this is what is checked.
import { Data, Effect, Schema } from "effect"
import { rename } from "node:fs/promises"
import { fileURLToPath } from "node:url"

const Optional = <S extends Schema.Top>(schema: S) => Schema.optionalKey(schema)

export const Machine = Schema.Struct({
  name: Schema.String,
  processor: Schema.String,
  architecture: Schema.String,
  cores: Schema.Number,
  memory_gb: Schema.Number,
  system: Schema.String,
  /** Of the machine the containers run on, which is a virtual one on a Mac */
  kernel: Schema.String,
  docker: Schema.String
})

export const System = Schema.Struct({
  id: Schema.String,
  name: Schema.String,
  version: Schema.String,
  /** What was started, with all flags */
  command: Schema.Array(Schema.String),
  image: Schema.String,
  /** All files of the image. The program is the binary or the jar, without a JRE. */
  image_mb: Schema.Number,
  program_mb: Schema.Number
})

/** What was recorded, and is played for each player */
export const Session = Schema.Struct({
  /** `<client>-on-<server>` */
  pair: Schema.String,
  sha256: Schema.String,
  /** What the server sends */
  join_packets: Schema.Number,
  join_kb: Schema.Number,
  round_seconds: Schema.Number,
  packets_per_second: Schema.Number,
  kb_per_second: Schema.Number,
  /** What the client sends */
  client_packets_per_second: Schema.Number
})

const common = { system: Schema.String, pair: Schema.String, round: Schema.Number, started: Schema.String, /** Of the machine, the highest one */ load: Schema.Number, problem: Optional(Schema.String) }

export const Playing = Schema.Struct({
  players: Schema.Number,
  container_mb: Schema.Number,
  rss_mb: Schema.Number,
  kernel_mb: Schema.Number,
  cpu_ms_per_player_second: Schema.Number,
  join_median_ms: Schema.Number,
  trip_median_ms: Schema.Number,
  trip_p99_ms: Schema.Number,
  trip_max_ms: Schema.Number,
  trips: Schema.Number,
  /** For one player in a second: what the server sent, and what the client got. Less than usual was sent if the proxy didn't take it. */
  sent: Schema.Number,
  received: Schema.Number,
  /** The share of the time in which all processors were used that there are. For the players it says that they were too slow themselves. */
  held_back: Schema.Number,
  players_held_back: Schema.Number
})

export const SceneRun = Schema.Struct({
  kind: Schema.Literal("scene"),
  ...common,
  idle_mb: Optional(Schema.Number),
  idle_rss_mb: Optional(Schema.Number),
  left_mb: Optional(Schema.Number),
  steps: Schema.Array(Playing),
  /** Packets that a client got until it stood in the world, and in a whole round of the session: the median of all players */
  join_packets: Optional(Schema.Number),
  round_packets: Optional(Schema.Number)
})

export const StartRun = Schema.Struct({
  kind: Schema.Literal("start"),
  ...common,
  /** From the start of the container until the port is open, and until the first player has his world */
  ready_ms: Optional(Schema.Number),
  first_player_ms: Optional(Schema.Number)
})

export const LimitRun = Schema.Struct({
  kind: Schema.Literal("limit"),
  ...common,
  players: Schema.Number,
  limit_mb: Schema.Number,
  flags: Schema.Array(Schema.String),
  enough: Schema.Boolean,
  trip_median_ms: Optional(Schema.Number),
  refaults_per_second: Optional(Schema.Number)
})

export const Run = Schema.Union([SceneRun, StartRun, LimitRun])

export const Summary = Schema.Struct({
  metric: Schema.String,
  unit: Schema.String,
  system: Schema.String,
  pair: Schema.String,
  players: Optional(Schema.Number),
  median: Schema.Number,
  min: Schema.Number,
  max: Schema.Number,
  runs: Schema.Number,
  /** Of `smallest_limit`, those that were best */
  flags: Optional(Schema.Array(Schema.String))
})

const Step = Schema.Struct({ players: Schema.Number, warm_up: Schema.Number, seconds: Schema.Number })

export const Results = Schema.Struct({
  schema: Schema.Literal(1),
  status: Schema.Literals(["trial", "final"]),
  /** Why it is a trial */
  missing: Schema.Array(Schema.String),
  date: Schema.String,
  /** Of this repository, for Vivianite and for the players */
  commit: Schema.String,
  clean: Schema.Boolean,
  machine: Machine,
  scene: Schema.Struct({
    processors: Schema.Number, memory_mb: Schema.Number,
    /** How many proxies were measured at the same time, and whether each had processors of its own */
    lanes: Schema.Number, pinned: Schema.Boolean,
    /** Of 20 players and of 100: how long they play before anything counts, and how long it counts then, in seconds */
    steps: Schema.Array(Step),
    /** The same for all pairs but the one in the headline */
    other_steps: Schema.Array(Step)
  }),
  sessions: Schema.Array(Session),
  systems: Schema.Array(System),
  summary: Schema.Array(Summary),
  runs: Schema.Array(Run)
})

export type Machine = typeof Machine.Type
export type System = typeof System.Type
export type Session = typeof Session.Type
export type Playing = typeof Playing.Type
export type SceneRun = typeof SceneRun.Type
export type StartRun = typeof StartRun.Type
export type LimitRun = typeof LimitRun.Type
export type Run = typeof Run.Type
export type Summary = typeof Summary.Type
export type Results = typeof Results.Type

/** So many runs a number needs before anybody may read it */
export const ROUNDS = 3
/** The one in the headline: limits are only searched for this one, and all systems play it */
export const MAIN = "1.21.4-on-26.3"
/** The two that are compared in the README: without them nothing is final, the others are only shown if they are complete */
export const HEADLINE: ReadonlyArray<string> = ["vivianite", "viaproxy-tuned"]
/** The players would be the reason, and not the proxy */
const PLAYERS_BUSY = 0.05

export const folder = fileURLToPath(new URL("results/", import.meta.url))

export class ResultsError extends Data.TaggedError("ResultsError")<{ message: string }> {}

export const median = (values: ReadonlyArray<number>) => {
  const sorted = [...values].sort((a, b) => a - b), half = sorted.length >> 1
  return sorted.length % 2 ? sorted[half]! : (sorted[half - 1]! + sorted[half]!) / 2
}

export const rounded = (value: number, digits = 1) => Number(value.toFixed(digits))

/** Whether a limit held all players in every round that was played with the same flags */
export const smallestLimit = (runs: ReadonlyArray<Run>, system: string, players: number, rounds: number) => {
  const own = runs.filter((run): run is LimitRun => run.kind === "limit" && run.system === system && run.players === players)
  const groups = Map.groupBy(own, (run) => `${run.limit_mb} ${run.flags.join(" ")}`)
  return [...groups.values()].filter((it) => it.filter(({ enough }) => enough).length >= rounds && it.every(({ enough }) => enough))
    .sort((a, b) => a[0]!.limit_mb - b[0]!.limit_mb || b.length - a.length)[0]?.[0]
}

/** The numbers that count, out of all runs. Who has lost a player has numbers only for what was done before that. */
export const summarize = (runs: ReadonlyArray<Run>): Array<Summary> => {
  const found = new Map<string, { summary: Omit<Summary, "median" | "min" | "max" | "runs">; values: Array<number> }>()
  const add = (metric: string, unit: string, { pair, system }: Run, value: number | undefined, players?: number) => {
    if (value === undefined) return
    const key = [metric, system, pair, players].join()
    const entry = found.get(key) ?? { summary: { metric, unit, system, pair, ...(players === undefined ? {} : { players }) }, values: [] }
    entry.values.push(value)
    found.set(key, entry)
  }
  for (const run of runs) {
    if (run.problem && run.kind !== "scene") continue
    if (run.kind === "scene") {
      const most = run.steps.at(-1)?.players
      add("memory_idle", "MB", run, run.idle_mb)
      add("rss_idle", "MB", run, run.idle_rss_mb)
      if (!run.problem) add("memory_left", "MB", run, run.left_mb, most)
      for (const step of run.steps) {
        add("memory_playing", "MB", run, step.container_mb, step.players)
        add("rss_playing", "MB", run, step.rss_mb, step.players)
        add("cpu_per_player_second", "ms", run, step.cpu_ms_per_player_second, step.players)
        add("join_median", "ms", run, step.join_median_ms, step.players)
        if (step.players_held_back > PLAYERS_BUSY) continue
        add("round_trip_median", "ms", run, step.trip_median_ms, step.players)
        add("round_trip_p99", "ms", run, step.trip_p99_ms, step.players)
      }
    } else if (run.kind === "start") {
      add("ready", "ms", run, run.ready_ms)
      add("first_player", "ms", run, run.first_player_ms)
    }
  }
  const all: Array<Summary> = [...found.values()].map(({ summary, values }) => ({
    ...summary, median: rounded(median(values), 2), min: Math.min(...values), max: Math.max(...values), runs: values.length
  }))
  const limits = runs.filter((run) => run.kind === "limit")
  for (const key of new Set(limits.map((run) => `${run.system} ${run.players}`))) {
    const [system = "", players = ""] = key.split(" ")
    const best = smallestLimit(runs, system, Number(players), 1)
    if (!best) continue
    const same = limits.filter((run) => run.system === system && run.players === best.players && run.limit_mb === best.limit_mb && `${run.flags}` === `${best.flags}`)
    all.push({ metric: "smallest_limit", unit: "MB", system, pair: best.pair, players: best.players, median: best.limit_mb, min: best.limit_mb, max: best.limit_mb, runs: same.length, flags: best.flags })
  }
  return all
}

/** All do the same with the same packets. Who differs by more has dropped some. Via sends a few by its own clock, and a join that takes longer gets more or fewer of these. */
const SAME = { join_packets: 0.03, round_packets: 0.01 }

/** What is missing. They are only a trial if some of it `isNeeded` for the headline. What else has too few runs isn't shown. */
export const whyTrial = (results: Omit<Results, "status" | "missing" | "summary">, plan: ReadonlyArray<{ readonly kind: Run["kind"]; readonly system: string; readonly pair: string; readonly players?: number }>) => {
  const reasons: Array<{ isNeeded: boolean; why: string }> = []
  const say = (pair: string, why: string, system = HEADLINE[0]!) => reasons.push({ isNeeded: pair === MAIN && HEADLINE.includes(system), why })
  if (!results.clean) say(MAIN, "the checkout had changes that are in no commit")
  for (const { kind, pair, players, system } of plan) {
    const own = results.runs.filter((run) => run.kind === kind && run.system === system && run.pair === pair)
    if (kind === "limit") {
      // None is enough for who loses players with the whole memory. Then that is the result.
      const failsAnyway = results.runs.some((run) => run.kind === "scene" && run.system === system && run.pair === pair && run.problem)
      // One that was enough once and wasn't repeated could be the smaller one
      const [once, best] = [1, ROUNDS].map((rounds) => smallestLimit(results.runs, system, players!, rounds)?.limit_mb)
      if (best === undefined ? !failsAnyway : once !== best) say(pair, `the smallest limit of ${system} with ${players} players has no ${ROUNDS} runs`, system)
    } else if (own.length < ROUNDS) say(pair, `${kind} of ${system}, ${pair}: ${own.length} of ${ROUNDS} runs`, system)
  }
  for (const pair of new Set(plan.map((it) => it.pair))) {
    for (const name of ["join_packets", "round_packets"] as const) {
      const runs = results.runs.filter((run): run is SceneRun => run.kind === "scene" && run.pair === pair && run[name] !== undefined)
      const usual = median(runs.map((run) => run[name]!))
      for (const run of runs) {
        if (Math.abs(run[name]! / usual - 1) > SAME[name]) say(pair, `${name} of ${run.system}, ${pair}, round ${run.round}: ${run[name]}, and ${usual} of the others`)
      }
    }
  }
  return reasons
}

export const read = (file: string) =>
  Effect.tryPromise({ try: () => Bun.file(file).json(), catch: (cause) => new ResultsError({ message: `${file}: ${cause}` }) }).pipe(
    Effect.flatMap(Schema.decodeUnknownEffect(Results)),
    Effect.mapError((cause) => new ResultsError({ message: `${file}: ${cause}` }))
  )

export const write = (file: string, results: Results) =>
  Schema.decodeUnknownEffect(Results)(JSON.parse(JSON.stringify(results))).pipe(
    Effect.flatMap(() => Effect.tryPromise(async () => {
      await Bun.write(`${file}.new`, JSON.stringify(results, null, 1) + "\n")
      await rename(`${file}.new`, file)
    })),
    Effect.mapError((cause) => new ResultsError({ message: `${file}: ${cause}` }))
  )
