// The header: crystals of vivianite out of blocks, and the name in the same blocks
import { picture, rect, text, type Theme } from "./svg.ts"

const LETTERS: Record<string, ReadonlyArray<string>> = {
  V: ["10001", "10001", "10001", "10001", "01010", "01010", "00100"],
  I: ["111", "010", "010", "010", "010", "010", "111"],
  A: ["01110", "10001", "10001", "11111", "10001", "10001", "10001"],
  N: ["10001", "11001", "10101", "10101", "10011", "10001", "10001"],
  T: ["11111", "00100", "00100", "00100", "00100", "00100", "00100"],
  E: ["11111", "10000", "10000", "11110", "10000", "10000", "11111"]
}

const WIDTH = 960
const HEIGHT = 340
const BLOCK = 10

const COLORS = {
  light: {
    sky: ["#e3f3f2", "#eef1f8"], name: ["#0a3f5c", "#0b4f6b", "#0c6079", "#0d7385", "#11868f", "#1a9a99", "#27aea2"], text: "#33424a",
    // From the side in the light to the one in the shade
    crystal: ["#8fe3d2", "#3cbcb0", "#158f97", "#0d6a82", "#0a4766"], rock: ["#6d6058", "#584d48", "#463e3c", "#373133"]
  },
  dark: {
    sky: ["#08141d", "#101a2b"], name: ["#c8fff0", "#98f2df", "#66dfcf", "#3ec8c0", "#27aeb3", "#1f92a8", "#22779c"], text: "#c5d3dc",
    crystal: ["#b9fbe9", "#52d6c4", "#1ea3a6", "#12738c", "#0d4b6e"], rock: ["#5a4f4c", "#463e3e", "#352f33", "#282429"]
  }
} as const

/** Always the same numbers, so that the picture only changes with this file */
const random = (seed: number) => () => {
  seed = (seed * 1664525 + 1013904223) >>> 0
  return seed / 2 ** 32
}

const mix = (from: string, to: string, share: number) => {
  const channel = (color: string, at: number) => parseInt(color.slice(at, at + 2), 16)
  return `#${[1, 3, 5].map((at) => Math.round(channel(from, at) + (channel(to, at) - channel(from, at)) * share).toString(16).padStart(2, "0")).join("")}`
}

/** Where a crystal comes out of the rock, how it leans (degrees), how long and how wide it is. The ones behind come first. */
const CRYSTALS = [
  [678, 300, -38, 150, 21], [850, 300, 36, 165, 22], [716, 300, -20, 225, 26], [814, 300, 21, 215, 25],
  [764, 305, 0, 272, 33], [694, 312, -52, 96, 17], [800, 312, 46, 104, 18], [742, 315, -12, 130, 20], [784, 315, 13, 112, 18]
] as const

export const header = (theme: Theme) => {
  const colors = COLORS[theme.name]
  const next = random(7)
  const body = [
    `<defs><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${colors.sky[0]}"/><stop offset="1" stop-color="${colors.sky[1]}"/></linearGradient>
<clipPath id="frame"><rect width="${WIDTH}" height="${HEIGHT}" rx="16"/></clipPath></defs>`,
    `<g clip-path="url(#frame)">`,
    rect(0, 0, WIDTH, HEIGHT, "url(#sky)")
  ]
  if (theme.name === "dark") {
    for (let i = 0; i < 46; i++) {
      const [x, y, opacity] = [Math.floor(next() * WIDTH), Math.floor(next() * 200), (0.25 + next() * 0.5).toFixed(2)]
      // Not between the letters
      if (x > 540 || y < 76) body.push(rect(x, y, 2, 2, "#ffffff", `opacity="${opacity}"`))
    }
  }

  const cells = new Map<string, string>()
  CRYSTALS.forEach(([x, y, lean, length, half], index) => {
    const [sin, cos] = [Math.sin(lean * Math.PI / 180), Math.cos(lean * Math.PI / 180)]
    for (let top = 0; top < HEIGHT; top += BLOCK) {
      for (let left = 520; left < WIDTH; left += BLOCK) {
        const [dx, dy] = [left + BLOCK / 2 - x, y - top - BLOCK / 2]
        const [along, across] = [dx * sin + dy * cos, dx * cos - dy * sin]
        // The point is a wedge, as the real ones are blades
        if (along < 0 || Math.abs(across) > half || along > length - Math.abs(across + half * 0.3) * 0.9) continue
        const side = (across + half) / (2 * half)
        const face = side < 0.2 ? 0 : side < 0.45 ? 1 : side < 0.72 ? 2 : 3
        const depth = index < 4 ? 0.22 : 0
        const shade = mix(colors.crystal[face]!, colors.crystal[4], depth + (1 - along / length) * 0.3 + next() * 0.1)
        cells.set(`${left} ${top}`, shade)
      }
    }
  })
  for (const [at, color] of cells) {
    const [x, y] = at.split(" ").map(Number)
    body.push(rect(x!, y!, BLOCK, BLOCK, color))
  }

  // The rock they grow on
  for (let x = 540; x < WIDTH; x += BLOCK) {
    const away = Math.abs(x + BLOCK / 2 - 768)
    const top = 278 + Math.floor((away / 18) + next() * 1.8) * 5
    for (let y = Math.ceil(top / BLOCK) * BLOCK; y < HEIGHT; y += BLOCK) {
      const layer = Math.min(colors.rock.length - 1, Math.floor((y - top) / 14 + next() * 1.2))
      body.push(rect(x, y, BLOCK, BLOCK, mix(colors.rock[layer]!, next() > 0.93 ? colors.crystal[1] : "#000000", next() * 0.16 + 0.02)))
    }
  }

  let x = 48
  for (const letter of "VIVIANITE") {
    const rows = LETTERS[letter]!
    rows.forEach((row, line) =>
      [...row].forEach((cell, column) => {
        if (cell !== "1") return
        body.push(rect(x + column * BLOCK, 88 + line * BLOCK, BLOCK, BLOCK, mix(colors.name[line]!, "#000000", next() * 0.08)))
      })
    )
    x += (rows[0]!.length + 1) * BLOCK
  }
  body.push(
    text(48, 206, "Minecraft 1.7 to 26.4 on one server.", { size: 27, weight: 600, color: colors.text }),
    text(48, 238, "ViaVersion, ported to Rust.", { size: 22, color: colors.text }),
    "</g>"
  )
  return picture(theme, WIDTH, HEIGHT, "Vivianite: Minecraft 1.7 to 26.4 on one server. ViaVersion, ported to Rust.", body)
}
