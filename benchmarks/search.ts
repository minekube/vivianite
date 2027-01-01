import { Effect } from "effect"

export interface Found {
  /** The index of the limit */
  readonly limit: number
  readonly flags: ReadonlyArray<string>
}

/**
 * Looks for the smallest limit that is enough in every round, with whatever flags are best for it.
 *
 * With each limit all flags are tried until some are enough in all rounds, so one lucky or unlucky run decides nothing.
 * The flags come in groups. The first one is searched over all limits, starting at a guess and going twice as far with
 * every try. The others only have to beat it, so they start right below.
 */
export const smallest = <E>(options: {
  readonly limits: number
  readonly guess: number
  readonly rounds: number
  readonly groups: ReadonlyArray<ReadonlyArray<ReadonlyArray<string>>>
  readonly survives: (limit: number, flags: ReadonlyArray<string>, round: number) => Effect.Effect<boolean, E>
  /** Whether these flags can not be enough either, as those that failed show. They are not tried then. */
  readonly isHopeless?: (limit: number, failed: ReadonlyArray<string>, flags: ReadonlyArray<string>) => boolean
}): Effect.Effect<Found | undefined, E> =>
  Effect.gen(function*() {
    const { groups, isHopeless = () => false, limits, rounds, survives } = options
    let last: ReadonlyArray<string> | undefined
    const tried = Effect.fn("tried")(function*(limit: number, group: ReadonlyArray<ReadonlyArray<string>>) {
      const failed: Array<ReadonlyArray<string>> = []
      // Those that were enough the last time first, as they save the others if they are again
      for (const flags of [...group].sort((a, b) => Number(b === last) - Number(a === last))) {
        if (failed.some((it) => isHopeless(limit, it, flags))) continue
        let passed = 0
        while (passed < rounds && (yield* survives(limit, flags, passed + 1))) passed++
        if (passed === rounds) {
          last = flags
          return { limit, flags }
        }
        failed.push(flags)
      }
      return undefined
    })

    const [first = [], ...others] = groups
    let found: Found | undefined
    let small = -1, enough = limits, step = 1, next = Math.min(limits - 1, Math.max(0, options.guess))
    while (enough - small > 1) {
      const passed = yield* tried(next, first)
      if (passed) {
        found = passed
        enough = next
      } else small = next
      next = small < 0 ? Math.max(0, enough - step) : enough === limits ? Math.min(limits - 1, small + step) : (small + enough) >> 1
      step *= 2
    }
    for (const group of others) {
      while (found && found.limit > 0) {
        const passed: Found | undefined = yield* tried(found.limit - 1, group)
        if (!passed) break
        found = passed
      }
    }
    return found
  })
