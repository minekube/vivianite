// How a packet gets through: one step for each version, and the same again the other way round
import { picture, rect, text, WIDTH, type Theme } from "./svg.ts"

export const howItWorks = (theme: Theme) => {
  const [accent] = theme.series
  const box = (y: number, name: string, detail: string) => [
    rect(40, y, WIDTH - 80, 74, theme.card, `rx="10" stroke="${theme.line}"`),
    text(WIDTH / 2, y + 32, name, { size: 21, weight: 600, anchor: "middle" }),
    text(WIDTH / 2, y + 57, detail, { size: 17, color: theme.muted, anchor: "middle" })
  ]
  // Both ways, with what is spoken in between
  const way = (y: number, spoken: string) => [
    `<path d="M150 ${y}v38m-6 -7l6 7l6 -7M174 ${y + 38}v-38m-6 7l6 -7l6 7" fill="none" stroke="${theme.muted}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>`,
    text(200, y + 26, spoken, { size: 17, color: theme.muted })
  ]
  const versions = ["1.8", "1.9", "1.12", "1.16", "1.20", "1.21", "26.4"]
  const gap = (WIDTH - 176) / (versions.length - 1)
  return picture(theme, WIDTH, 470, "Players join a proxy such as Gate, Vivianite translates every packet step by step, and the server sees a player of its own version", [
    ...box(1, "Players of any version", "through Gate, or another proxy that logs them in"),
    ...way(81, "Minecraft 1.8, as an example"),
    rect(40, 126, WIDTH - 80, 216, theme.card, `rx="10" stroke="${accent}" stroke-width="2"`),
    text(WIDTH / 2, 160, "Vivianite", { size: 23, weight: 700, anchor: "middle" }),
    text(WIDTH / 2, 187, "one step for each version, 102 of them in both directions", { size: 17, color: theme.muted, anchor: "middle" }),
    `<path d="M88 234H${WIDTH - 88}" stroke="${accent}" stroke-width="4" stroke-linecap="round"/>`,
    ...versions.flatMap((it, index) => [
      `<circle cx="${(88 + index * gap).toFixed(1)}" cy="234" r="9" fill="${theme.surface}" stroke="${accent}" stroke-width="4"/>`,
      text(88 + index * gap, 267, it, { size: 17, weight: 600, anchor: "middle" })
    ]),
    text(WIDTH / 2, 304, "blocks, items, entities, chunks, texts, sounds, recipes,", { size: 17, color: theme.muted, anchor: "middle" }),
    text(WIDTH / 2, 327, "and only what a step changes is read at all", { size: 17, color: theme.muted, anchor: "middle" }),
    ...way(348, "Minecraft 26.4.1"),
    ...box(393, "Java server", "sees a player of its own version")
  ])
}
