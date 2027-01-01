// Draws the pictures of the README that have no measured numbers in them: `bun run pictures`, and `bun run pictures --check`
import { Console, Data, Effect } from "effect"
import { join } from "node:path"
import { buttons } from "./buttons.ts"
import { cards } from "./cards.ts"
import { howItWorks } from "./diagrams.ts"
import { header } from "./header.ts"
import { THEMES } from "./svg.ts"

class PictureError extends Data.TaggedError("PictureError")<{ message: string }> {}

const images = join(import.meta.dir, "../images")
const files = [
  ...buttons(),
  ...cards(),
  ...THEMES.flatMap((theme) => [
    [`header-${theme.name}.svg`, header(theme)] as const,
    [`how-it-works-${theme.name}.svg`, howItWorks(theme)] as const
  ])
]
const attempt = <A>(what: string, run: () => Promise<A>) =>
  Effect.tryPromise({ try: run, catch: (cause) => new PictureError({ message: `Can not ${what}: ${cause}` }) })

const program = Effect.gen(function*() {
  for (const [name, content] of files) {
    const file = Bun.file(join(images, name))
    if (!process.argv.includes("--check")) yield* attempt(`write ${name}`, () => Bun.write(file, content))
    else if ((yield* attempt(`read ${name}`, () => file.text())) !== content) {
      return yield* new PictureError({ message: `${name} is out of date, run \`bun run pictures\` in docs/readme` })
    }
  }
  yield* Console.log(`${files.length} pictures`)
})

await Effect.runPromise(program)
