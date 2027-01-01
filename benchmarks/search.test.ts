import { expect, test } from "bun:test"
import { Effect } from "effect"
import { smallest } from "./search.ts"

const search = (survives: (limit: number, flags: string, round: number) => boolean, guess: number, ...groups: Array<Array<string>>) => {
  const tries: Array<string> = []
  const found = Effect.runSync(smallest({
    limits: 31, guess, rounds: 3, groups: groups.map((group) => group.map((flag) => [flag])),
    survives: (limit, [flag], round) => Effect.sync(() => {
      tries.push(`${limit} ${flag} ${round}`)
      return survives(limit, flag!, round)
    })
  }))
  return { found, tries }
}

test("finds the smallest limit from every guess, with three rounds of it", () => {
  for (const guess of [-1, 0, 7, 12, 30]) {
    const { found, tries } = search((limit) => limit >= 12, guess, ["a"])
    expect(found).toEqual({ limit: 12, flags: ["a"] })
    expect(tries.filter((it) => it.startsWith("12 ")).length).toBe(3)
    expect(tries.length).toBeLessThan(30)
  }
})

test("flags that are enough once by luck don't hide others that always are", () => {
  const { found } = search((limit, flag, round) => limit >= 20 || limit >= 15 && (flag === "b" || limit === 15 && round === 1), 15, ["a", "b"])
  expect(found).toEqual({ limit: 15, flags: ["b"] })
})

test("flags that can not be enough either are not tried", () => {
  const tries: Array<number> = []
  // A heap of 60 is needed, and more than the limit is too much
  const found = Effect.runSync(smallest({
    limits: 100, guess: 40, rounds: 1, groups: [[55, 75, 35, 65, 45, 85].map((share) => [`${share}`])],
    survives: (limit, [share]) => Effect.sync(() => { tries.push(limit); return Number(share) >= 60 && Number(share) <= limit }),
    isHopeless: (limit, [failed], [share]) => Number(failed) > limit ? Number(share) > Number(failed) : Number(share) < Number(failed)
  }))
  expect(found).toEqual({ limit: 65, flags: ["65"] })
  expect(tries.filter((it) => it === 64).length).toBeLessThan(5)
})

test("another group only counts if it needs less", () => {
  expect(search((limit, flag) => limit >= (flag === "b" ? 9 : 12), 12, ["a"], ["b"]).found).toEqual({ limit: 9, flags: ["b"] })
  expect(search((limit, flag) => limit >= (flag === "b" ? 14 : 12), 12, ["a"], ["b"]).found).toEqual({ limit: 12, flags: ["a"] })
})

test("says so if nothing is enough, or everything", () => {
  expect(search(() => false, 5, ["a"], ["b"]).found).toBeUndefined()
  expect(search(() => true, 5, ["a"]).found).toEqual({ limit: 0, flags: ["a"] })
})
