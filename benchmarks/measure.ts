// Turns what the containers wrote into numbers
import { median, rounded, type Playing } from "./results.ts"

export interface Sample {
  readonly time: number
  readonly container: number
  readonly rss: number
  readonly kernel: number
  readonly refaults: number
  /** Since the start, in microseconds */
  readonly cpu: number
  /** Since the start: periods of the scheduler, and those in which the limit of processors was reached */
  readonly periods: number
  readonly full: number
  readonly playersPeriods: number
  readonly playersFull: number
}

/** The lines of watch.sh, which have kB, as MB of a million bytes */
export const samples = (log: string): Array<Sample> => {
  const lines = log.split("\n").map((line) => line.trim().split(" "))
  const names = lines.find(([first]) => first === "time") ?? []
  const megabytes = (kilobytes: number) => kilobytes * 1024 / 1e6
  return lines.filter((line) => line.length === names.length && /^\d+$/.test(line[0]!)).map((line) => {
    const row = Object.fromEntries(names.map((name, index) => [name, Number(line[index])])) as Record<string, number>
    if (!row.current) throw new Error("watch.sh can't read the memory of the container")
    const counted = row.kernel! > 0, files = row.current! - row.inactive_file!
    return {
      time: row.time!,
      container: megabytes(counted ? files : files + row.calculated!),
      rss: megabytes(row.rss!),
      kernel: megabytes(counted ? row.kernel! : row.calculated!),
      refaults: row.refaults!,
      cpu: row.cpu_us!,
      periods: row.periods!,
      full: row.full!,
      playersPeriods: row.players_periods!,
      playersFull: row.players_full!
    }
  })
}

/** A line of the simulated players: what happened, when, and its numbers */
export interface Event {
  readonly event: string
  readonly time: number
  readonly [more: string]: unknown
}

export const events = (log: string): Array<Event> => log.split("\n").filter((line) => line.startsWith("{")).map((line) => JSON.parse(line) as Event)

const between = (all: ReadonlyArray<Sample>, from: number, to: number) => all.filter(({ time }) => time > from && time <= to)

/** On the line between the two samples around this time */
const at = (all: ReadonlyArray<Sample>, time: number, of: (sample: Sample) => number) => {
  const after = all.findIndex((sample) => sample.time >= time)
  if (after <= 0) return of((after === 0 ? all[0] : all.at(-1))!)
  const [a, b] = [all[after - 1]!, all[after]!]
  return of(a) + (of(b) - of(a)) * (time - a.time) / (b.time - a.time)
}

export const memoryIn = (all: ReadonlyArray<Sample>, from: number, to: number, of: "container" | "rss" | "kernel" = "container") => {
  const now = between(all, from, to)
  return now.length ? rounded(median(now.map((sample) => sample[of]))) : undefined
}

export const refaults = (all: ReadonlyArray<Sample>, from: number, to: number) => {
  const [first, last] = [between(all, from, to)[0], between(all, from, to).at(-1)]
  return first && last && last.time > first.time ? Math.round((last.refaults - first.refaults) / (last.time - first.time) * 1000) : 0
}

/** The steps that went to their end, each with the time in which it counted */
export const steps = (all: ReadonlyArray<Sample>, lines: ReadonlyArray<Event>): Array<Playing> =>
  lines.flatMap((line, index): Array<Playing> => {
    const begin = lines.slice(0, index).findLast(({ event }) => event === "begin")
    if (line.event !== "step" || !begin || !all.length) return []
    const number = (name: string) => rounded(Number(line[name] ?? NaN), 3)
    const grown = (of: (sample: Sample) => number) => at(all, line.time, of) - at(all, begin.time, of)
    const share = (full: (sample: Sample) => number, periods: (sample: Sample) => number) => rounded(grown(full) / Math.max(1, grown(periods)), 3)
    const players = number("players")
    return [{
      players,
      container_mb: memoryIn(all, begin.time, line.time)!,
      rss_mb: memoryIn(all, begin.time, line.time, "rss")!,
      kernel_mb: memoryIn(all, begin.time, line.time, "kernel")!,
      cpu_ms_per_player_second: rounded(grown(({ cpu }) => cpu) / (line.time - begin.time) / players, 3),
      join_median_ms: number("join_median"), trip_median_ms: number("trip_median"), trip_p99_ms: number("trip_p99"), trip_max_ms: number("trip_max"),
      trips: number("trips"), sent: number("sent"), received: number("received"),
      held_back: share(({ full }) => full, ({ periods }) => periods),
      players_held_back: share(({ playersFull }) => playersFull, ({ playersPeriods }) => playersPeriods)
    }]
  })
