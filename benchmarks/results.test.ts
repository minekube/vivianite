import { expect, test } from "bun:test"
import { samples, steps } from "./measure.ts"
import { HEADLINE, MAIN, type Results, type Run, smallestLimit, summarize, whyTrial } from "./results.ts"

const step = { players: 20, container_mb: 4, rss_mb: 9, kernel_mb: 1, cpu_ms_per_player_second: 2, join_median_ms: 60, trip_median_ms: 1.5, trip_p99_ms: 4, trip_max_ms: 9, trips: 600, sent: 180, received: 180, held_back: 0, players_held_back: 0 }
const scene = (system: string, round: number, more: object = {}): Run => ({ kind: "scene", system, pair: MAIN, round, started: "", load: 1, idle_mb: 1, left_mb: 2, steps: [step], join_packets: 4000, round_packets: 10_000, ...more })
const limit = (limit_mb: number, round: number, enough: boolean, flags: Array<string> = []): Run => ({ kind: "limit", system: "a", pair: MAIN, round, started: "", load: 1, players: 20, limit_mb, flags, enough })
const results = (runs: Array<Run>) => ({ clean: true, runs }) as unknown as Results
const plan = HEADLINE.map((system) => ({ kind: "scene" as const, system, pair: MAIN }))

test("who loses players only has the numbers from before that", () => {
  const summary = summarize([scene("a", 1), scene("a", 2, { problem: "a player is gone", steps: [] })])
  const runs = (metric: string) => summary.find((it) => it.metric === metric)?.runs
  expect([runs("memory_idle"), runs("memory_playing"), runs("memory_left")]).toEqual([2, 1, 1])
})

test("round trips don't count if the players had too little time themselves", () => {
  const summary = summarize([scene("a", 1, { steps: [{ ...step, players_held_back: 0.2 }] })])
  expect(summary.some(({ metric }) => metric === "round_trip_median")).toBe(false)
  expect(summary.some(({ metric }) => metric === "cpu_per_player_second")).toBe(true)
})

test("a limit has to be enough in every round", () => {
  const runs = [limit(8, 1, true), limit(8, 2, false), limit(12, 1, true), limit(12, 2, true), limit(12, 3, true), limit(16, 1, true)]
  expect(smallestLimit(runs, "a", 20, 3)?.limit_mb).toBe(12)
  expect(smallestLimit(runs, "b", 20, 1)).toBeUndefined()
})

test("results are final when all is there, and all systems did the same", () => {
  const three = (system: string, more: object = {}) => [1, 2, 3].map((round) => scene(system, round, more))
  const [a, b] = HEADLINE as [string, string]
  expect(whyTrial(results([...three(a), ...three(b)]), plan)).toEqual([])
  expect(whyTrial(results([...three(a), scene(b, 1)]), plan)).toEqual([{ isNeeded: true, why: `scene of ${b}, ${MAIN}: 1 of 3 runs` }])
  expect(whyTrial(results([...three(a), ...three(b, { round_packets: 9_000 })]), plan).some(({ isNeeded }) => isNeeded)).toBe(true)
  // Another system may miss, and is only not shown then
  expect(whyTrial(results([...three(a), ...three(b)]), [...plan, { kind: "scene", system: "c", pair: MAIN }]).map(({ isNeeded }) => isNeeded)).toEqual([false])
})

test("a smaller limit that was only tried once keeps the larger one from being final", () => {
  const [a] = HEADLINE as [string], limits = [1, 2, 3].map((round) => ({ ...limit(12, round, true), system: a }))
  const wanted = [{ kind: "limit" as const, system: a, pair: MAIN, players: 20 }]
  expect(whyTrial(results(limits), wanted)).toEqual([])
  expect(whyTrial(results([...limits, { ...limit(8, 1, true), system: a }]), wanted)).toHaveLength(1)
})

test("the lines of the containers become numbers", () => {
  const head = "time current inactive_file kernel refaults oom_kill cpu_us periods full players_periods players_full rss calculated"
  const log = [head, ...[0, 1, 2, 3, 4].map((it) => `${it * 1000} 5000 1000 100 0 0 ${it * 40_000} ${it * 10} 0 ${it * 10} ${it} 6000 500`)].join("\n")
  const [found] = steps(samples(log), [{ event: "begin", time: 1000, players: 20 }, { event: "step", time: 3000, players: 20, trips: 5 }])
  // 80 ms for 20 players in 2 seconds, and the kernel was counted already
  expect(found).toMatchObject({ players: 20, cpu_ms_per_player_second: 2, container_mb: 4.1, held_back: 0, players_held_back: 0.1 })
})
