// The charts and tables of benchmarks/results. Every number in them comes from there.
import { Schema } from "effect"
import { bar, picture, text, WIDTH, type Theme } from "./svg.ts"

const Optional = <S extends Schema.Top>(schema: S) => Schema.optionalKey(schema)

const Summary = Schema.Struct({
  metric: Schema.String, unit: Schema.String, system: Schema.String, pair: Schema.String, players: Optional(Schema.Number),
  median: Schema.Number, min: Schema.Number, max: Schema.Number, runs: Schema.Number, flags: Optional(Schema.Array(Schema.String))
})
type Summary = typeof Summary.Type

const Step = Schema.Struct({ players: Schema.Number, warm_up: Schema.Number, seconds: Schema.Number })

/** The part of benchmarks/results.ts that is shown here */
export const Results = Schema.Struct({
  schema: Schema.Literal(1),
  status: Schema.Literals(["trial", "final"]),
  date: Schema.String,
  commit: Schema.String,
  machine: Schema.Struct({ name: Schema.String, processor: Schema.String, cores: Schema.Number, memory_gb: Schema.Number, system: Schema.String }),
  scene: Schema.Struct({
    processors: Schema.Number, memory_mb: Schema.Number, lanes: Schema.Number, steps: Schema.Array(Step), other_steps: Schema.Array(Step)
  }),
  sessions: Schema.Array(Schema.Struct({
    pair: Schema.String, join_packets: Schema.Number, join_kb: Schema.Number, packets_per_second: Schema.Number, kb_per_second: Schema.Number,
    client_packets_per_second: Schema.Number
  })),
  systems: Schema.Array(Schema.Struct({
    id: Schema.String, version: Schema.String, command: Schema.Array(Schema.String), image_mb: Schema.Number, program_mb: Schema.Number
  })),
  summary: Schema.Array(Summary),
  runs: Schema.Array(Schema.Struct({
    kind: Schema.String, system: Schema.String, pair: Schema.String, round: Schema.Number, problem: Optional(Schema.String),
    steps: Optional(Schema.Array(Schema.Struct({ players: Schema.Number, held_back: Schema.Number })))
  }))
})
export type Results = typeof Results.Type

/** In a fixed order, so that each keeps its color */
const SYSTEMS = [
  { id: "vivianite", short: "Vivianite" },
  { id: "viaproxy-tuned", short: "ViaProxy, tuned" },
  { id: "viaproxy", short: "ViaProxy" }
] as const
type System = { readonly id: string; readonly short: string }

/** The README and the pictures compare with the original in Java, with the better of its two heaps */
const BEST: ReadonlyArray<System> = [SYSTEMS[0], { ...SYSTEMS[1], short: "Via on Java" }]
const BUILDS: ReadonlyArray<System> = [{ id: "vivianite", short: "Static, with musl" }, { id: "vivianite-glibc", short: "With glibc" }]

/** As in benchmarks/results.ts */
export const MAIN = "1.21.4-on-26.3"
const ROUNDS = 3

const nameOf = (pair: string) => pair.replace("-on-", " on ")
const scenesOf = (results: Results, system: string, pair: string) => results.runs.filter((run) => run.kind === "scene" && run.system === system && run.pair === pair)
const has = (results: Results, pair: string) => ({ id }: System) => scenesOf(results, id, pair).length > 0

/** A file can have more, if somebody asked for it */
export const shownSystems = ({ systems }: Results) => systems.filter(({ id }) => [...SYSTEMS, ...BUILDS].some((it) => it.id === id))

export const mostPlayers = ({ scene }: Results) => scene.steps.at(-1)!.players

/** The other pairs of which the two of the README have all runs. What a machine had no time for anymore isn't shown. */
export const otherPairs = (results: Results) =>
  [...new Set(results.runs.flatMap((run) => run.kind === "scene" && run.pair !== MAIN ? [run.pair] : []))].filter((pair) => {
    return BEST.every(({ id }) => scenesOf(results, id, pair).length >= ROUNDS)
  })

const number = new Intl.NumberFormat("en-US", { maximumFractionDigits: 1 })
const small = new Intl.NumberFormat("en-US", { maximumFractionDigits: 2 })
const whole = new Intl.NumberFormat("en-US", { maximumFractionDigits: 0 })
export const show = (value: number, unit: string): string =>
  unit === "ms" && value >= 1000 ? `${number.format(value / 1000)} s` : `${(value < 1 ? small : value < 10 ? number : whole).format(value)} ${unit}`

interface Cell {
  readonly system: System
  readonly value?: Summary
  /** What to say if there is no number */
  readonly instead: string
}

interface Row {
  readonly title: string
  readonly cells: ReadonlyArray<Cell>
}

const rowsOf = (results: Results, pair: string, systems: ReadonlyArray<System>) => {
  const shown = systems.filter(has(results, pair))
  return (title: string, metric: string, players?: number): Row => ({
    title,
    cells: shown.map((system): Cell => {
      const { id } = system
      const value = results.summary.find((it) => it.metric === metric && it.system === id && it.pair === pair && it.players === players)
      // The median of the good runs would hide that one wasn't
      if (value && value.runs < (results.status === "trial" ? 1 : ROUNDS)) return { system, instead: players !== undefined && metric !== "smallest_limit" && lostAt(results, id, pair, players) ? "lost players" : "too few runs" }
      if (value) return { system, value, instead: "" }
      if (metric === "smallest_limit") return { system, instead: id === "viaproxy" ? "see tuned" : `not with ${whole.format(results.scene.memory_mb)} MB` }
      return { system, instead: players !== undefined && lostAt(results, id, pair, players) ? "lost players" : "not measured" }
    })
  })
}

const lostAt = (results: Results, system: string, pair: string, players: number) =>
  scenesOf(results, system, pair).some((run) => run.problem && !run.steps?.some((it) => it.players === players))

const sizes = (results: Results, pair: string, systems: ReadonlyArray<System>): Row => ({
  title: "Size of the program",
  cells: systems.filter(has(results, pair)).map((system): Cell => {
    const size = results.systems.find(({ id }) => id === system.id)?.program_mb
    return { system, instead: "unknown", ...(size === undefined ? {} : { value: { metric: "program", unit: "MB", system: system.id, pair, median: size, min: size, max: size, runs: ROUNDS } }) }
  })
})

/** Everything about one pair */
const allRows = (results: Results, pair: string, systems: ReadonlyArray<System>): ReadonlyArray<Row> => {
  const row = rowsOf(results, pair, systems), counts = (pair === MAIN ? results.scene.steps : results.scene.other_steps).map((it) => it.players)
  const each = (title: (players: number) => string, metric: string) => counts.map((players) => row(title(players), metric, players))
  return [
    ...(pair === MAIN ? each((players) => `Smallest container for ${players} players`, "smallest_limit") : []),
    row("Memory before anybody plays", "memory_idle"),
    ...each((players) => `Memory with ${players} players`, "memory_playing"),
    ...counts.slice(-1).map((players) => row(`Memory when all ${players} have left`, "memory_left", players)),
    ...each((players) => `Processor time per player and second, ${players} players`, "cpu_per_player_second"),
    ...each((players) => `Round trip through the proxy, ${players} players`, "round_trip_median"),
    ...each((players) => `The slowest 1 % of the round trips, ${players} players`, "round_trip_p99"),
    ...each((players) => `Until a player stands in the world, ${players} players`, "join_median"),
    ...(pair === MAIN ? [row("From the start until the port is open", "ready"), row("From the start until somebody plays", "first_player"), sizes(results, pair, systems)] : [])
  ].filter(({ cells }) => cells.some(({ value }) => value))
}

const markdown = (head: ReadonlyArray<string>, lines: ReadonlyArray<ReadonlyArray<string>>) =>
  [`| ${head.join(" | ")} |`, `| --- |${head.slice(1).map(() => " ---: |").join("")}`, ...lines.map((line) => `| ${line.join(" | ")} |`)].join("\n")

const inFull = ({ instead, value }: Cell) => {
  if (!value) return instead
  const [median, min, max] = [value.median, value.min, value.max].map((it) => show(it, value.unit))
  const flags = value.flags?.filter((it) => it.startsWith("-Xmx")).map((it) => ` with \`${it}\``).join("") ?? ""
  // The unit once is enough, if it is the same
  const lowest = min!.split(" ")[1] === max!.split(" ")[1] ? min!.split(" ")[0] : min
  return `${min === max ? median : `${median} (${lowest} to ${max})`}${flags}`
}

const tableOf = (rows: ReadonlyArray<Row>) =>
  rows.length ? markdown(["", ...rows[0]!.cells.map(({ system }) => system.short)], rows.map(({ cells, title }) => [title, ...cells.map(inFull)])) : ""

export const table = (results: Results, pair: string) => tableOf(allRows(results, pair, SYSTEMS))

/** The two programs of Vivianite for Linux */
export const buildsTable = (results: Results) => BUILDS.every(has(results, MAIN)) ? tableOf(allRows(results, MAIN, BUILDS).filter(({ title }) => !title.startsWith("Smallest"))) : ""

/** The short table of the README */
export const overview = (results: Results) => {
  const row = rowsOf(results, MAIN, BEST), most = mostPlayers(results)
  const rows = [
    ...results.scene.steps.map(({ players }) => row(`**Smallest container for ${players} players**`, "smallest_limit", players)),
    row("Memory before anybody plays", "memory_idle"),
    row(`Memory, ${most} players`, "memory_playing", most),
    row(`Processor time per player and second, ${most} players`, "cpu_per_player_second", most),
    row(`Round trip through the proxy, ${most} players`, "round_trip_median", most),
    row(`The slowest 1 % of them, ${most} players`, "round_trip_p99", most),
    row(`Until a player stands in the world, ${most} players`, "join_median", most),
    row("From the start until somebody plays", "first_player"),
    sizes(results, MAIN, BEST)
  ]
  const cell = ({ instead, value }: Cell, isStrong: boolean) => {
    const said = (value ? show(value.median, value.unit) : instead).replaceAll(" ", "&nbsp;")
    return isStrong ? `**${said}**` : said
  }
  return markdown(["", ...rows[0]!.cells.map(({ system }) => system.short)], rows.map(({ cells, title }) => [title, ...cells.map((it) => cell(it, title.startsWith("**")))]))
}

/** The numbers of the headline, with the most players for which Vivianite has one */
export const smallestLimits = (results: Results) => {
  for (const { players } of results.scene.steps.toReversed()) {
    const [own, java] = rowsOf(results, MAIN, BEST)("", "smallest_limit", players).cells
    if (own?.value) return { players, own: show(own.value.median, "MB"), java: java?.value && show(java.value.median, "MB") }
  }
  return undefined
}

const sample = (theme: Theme, { status }: Results, height: number) =>
  status === "final" ? "" :
    `<g transform="rotate(-18 ${WIDTH / 2} ${height / 2})">${text(WIDTH / 2, height / 2 + 24, "SAMPLE DATA", { size: 78, weight: 800, color: theme.text, anchor: "middle" }).replace("<text ", `<text opacity="0.16" `)}</g>`

const colorOf = (theme: Theme, { id }: System) => theme.series[SYSTEMS.findIndex((it) => it.id === id)]!

/** Only the smallest container for the most players, as that says most in one look */
export const smallest = (theme: Theme, results: Results) =>
  bars(theme, results, results.scene.steps.slice(-1).map(({ players }) => rowsOf(results, MAIN, BEST)(`Smallest container for ${players} players`, "smallest_limit", players)),
    "The smallest container for Vivianite and for Via on Java, less is better")

/** Small bars, each group on its own scale, as they have different units */
export const numbers = (theme: Theme, results: Results) => {
  const most = mostPlayers(results), row = rowsOf(results, MAIN, BEST)
  return bars(theme, results, [
    row(`Memory with ${most} players`, "memory_playing", most),
    row(`Processor time per player and second, ${most} players`, "cpu_per_player_second", most),
    row(`Round trip through the proxy, ${most} players`, "round_trip_median", most),
    row("From the start until somebody plays", "first_player")
  ], "Vivianite and Via on Java in numbers, less is better everywhere")
}

const bars = (theme: Theme, results: Results, shown: ReadonlyArray<Row>, title: string) => {
  const left = 144, longest = WIDTH - left - 96
  let y = 20
  const body: Array<string> = []
  for (const { cells, title } of shown) {
    const largest = Math.max(...cells.map(({ value }) => value?.median ?? 0))
    body.push(text(0, y, title, { size: 19, weight: 600 }))
    y += 14
    for (const { instead, system, value } of cells) {
      body.push(text(0, y + 15, system.short, { size: 17, color: theme.muted }))
      if (value) {
        const width = Math.max(3, value.median / largest * longest)
        body.push(bar(left, y, width, 18, colorOf(theme, system)), text(left + width + 8, y + 15, show(value.median, value.unit), { size: 17, weight: 600 }))
      } else body.push(text(left, y + 15, instead, { size: 17 }))
      y += 24
    }
    y += 32
  }
  const height = y - 28
  return picture(theme, WIDTH, height, title, [...body, sample(theme, results, height)])
}

/** Who lost players, and who waited for a processor: then a round trip is partly a queue and no speed */
export const remarks = (results: Results) =>
  [MAIN, ...otherPairs(results)].flatMap((pair) => SYSTEMS.flatMap(({ id, short }) => {
    const runs = scenesOf(results, id, pair), bad = runs.filter((run) => run.problem)
    const steps = pair === MAIN ? results.scene.steps : results.scene.other_steps
    return [
      ...(bad.length ? [`${short} lost players in ${bad.length} of ${runs.length} runs of ${nameOf(pair)}: ${bad[0]!.problem!.replace(/: \[.*$/, "")}.`] : []),
      ...steps.flatMap(({ players }) => {
        const most = Math.max(0, ...runs.flatMap((run) => run.steps?.filter((it) => it.players === players).map((it) => it.held_back) ?? []))
        return most > 0.05 ? [`With ${players} players of ${nameOf(pair)}, ${short} had to wait for a processor in up to ${Math.round(most * 100)} % of the time, so its round trips are partly waiting.`] : []
      })
    ]
  }))
