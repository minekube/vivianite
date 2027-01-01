// The cards of our other projects at the end of the README: a small scene out of blocks for each of them.
// Like the buttons, one picture works on a light and a dark page.
import { picture, rect, text, THEMES } from "./svg.ts"

const WIDTH = 480
const HEIGHT = 270

type Cube = readonly [x: number, y: number, z: number, color: string, size?: number]

/** Lighter for a share above 0, darker below */
const shade = (color: string, share: number) => {
  const to = share > 0 ? 255 : 0
  return `#${[1, 3, 5].map((at) => {
    const from = parseInt(color.slice(at, at + 2), 16)
    return Math.round(from + (to - from) * Math.abs(share)).toString(16).padStart(2, "0")
  }).join("")}`
}

/** Cubes seen from above and from the side. x goes to the right, y to the left, both towards us, and z up. */
const blocks = (cubes: ReadonlyArray<Cube>, at: readonly [number, number], side: number) => {
  const [dx, dy] = [side * 0.866, side * 0.5]
  return [...cubes].sort((a, b) => a[0] + a[1] + a[2] - b[0] - b[1] - b[2]).map(([x, y, z, color, size = 1]) => {
    const [w, h, up] = [dx * size, dy * size, side * size]
    const [cx, cy] = [at[0] + (x - y) * dx, at[1] + (x + y) * dy - z * side]
    const point = (px: number, py: number) => `${(cx + px).toFixed(1)} ${(cy + py).toFixed(1)}`
    const face = (fill: string, ...points: ReadonlyArray<string>) => `<path fill="${fill}" stroke="${fill}" stroke-width=".6" d="M${points.join("L")}Z"/>`
    return face(shade(color, 0.22), point(0, -h - up / 2), point(w, -up / 2), point(0, h - up / 2), point(-w, -up / 2))
      + face(color, point(-w, -up / 2), point(0, h - up / 2), point(0, h + up / 2), point(-w, up / 2))
      + face(shade(color, -0.28), point(w, -up / 2), point(0, h - up / 2), point(0, h + up / 2), point(w, up / 2))
  })
}

const range = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, index) => from + index)
const grid = (half: number) => range(-half, half).flatMap((x) => range(-half, half).map((y) => [x, y] as const))
/** The same pattern each time, without a source of random numbers */
const speck = (x: number, y: number, z = 0) => Math.abs(x * 7 + y * 13 + z * 5 + x * y * 3) % 5
/** A floating piece of land, thinner at its edge */
const island = (half: number, top: readonly [string, string], ground: string): ReadonlyArray<Cube> =>
  grid(half).filter(([x, y]) => Math.hypot(x, y) < half + 0.4).flatMap(([x, y]) => [
    [x, y, 0, top[speck(x, y) < 2 ? 1 : 0]] as Cube,
    ...range(1, Math.max(1, Math.round((half - Math.hypot(x, y)) * 0.9))).map((z) => [x, y, -z, shade(ground, speck(x, y, z) < 2 ? -0.15 : 0)] as Cube)
  ])

const gate = () => {
  const stone = (y: number, z: number) => shade("#e8dcc0", speck(0, y, z) < 2 ? -0.1 : 0)
  return blocks([
    ...island(4, ["#3f4650", "#4b535f"], "#2c3138"),
    ...range(1, 5).flatMap((z) => [-2, 2].map((y) => [0, y, z, stone(y, z)] as Cube)),
    ...range(-2, 2).map((y) => [0, y, 6, stone(y, 6)] as Cube),
    ...range(1, 5).flatMap((z) => range(-1, 1).map((y) => [0, y, z, speck(1, y, z) < 2 ? "#ffd08a" : "#ffb03a"] as Cube)),
    [3, -1, 1, "#4cc3ee", 0.8], [3, 1, 1, "#a55cf0", 0.8], [-3, -1, 1, "#5fd08a", 0.8]
  ], [240, 130], 14.5)
}

const geyserite = () => blocks([
  ...island(5, ["#e9e2d2", "#d8ceb8"], "#8d7f6c"),
  ...grid(2).filter(([x, y]) => Math.hypot(x, y) > 0.5 && Math.hypot(x, y) < 2.3).map(([x, y]) => [x, y, 1, "#c9bda4"] as Cube),
  ...range(1, 7).map((z) => [0, 0, z, z % 2 ? "#5cc8ec" : "#8adcf5"] as Cube),
  ...([[1, 0, 7], [-1, 0, 7], [0, 1, 7], [0, -1, 7], [0, 0, 8], [1, 1, 6], [-1, 1, 7.4], [1, -1, 7.4]] as const)
    .map(([x, y, z]) => [x, y, z, speck(x, y) < 2 ? "#d8f4fd" : "#a9e6f8"] as Cube),
  [2.6, -0.6, 5.6, "#d8f4fd", 0.6], [-0.6, 2.6, 5.2, "#8adcf5", 0.6], [2.4, 2, 3.4, "#a9e6f8", 0.5], [3, -2.4, 3.6, "#8adcf5", 0.45]
], [240, 138], 12)

const vivianite = () => {
  const crystal = (x: number, y: number, height: number, lean: number): ReadonlyArray<Cube> => range(1, height).map((z) => {
    const color = ["#0d6a82", "#158f97", "#27aea2", "#3cbcb0", "#66dfcf", "#98f2df", "#c8fff0"][Math.min(6, Math.floor(z * 7 / (height + 1)))]!
    return [x + lean * z, y - lean * z, z, color, z === height ? 0.6 : 1]
  })
  return blocks([
    ...island(4, ["#5a4f4c", "#6d6058"], "#3a3335"),
    ...crystal(0, 0, 8, 0), ...crystal(1, 0, 6, 0.12), ...crystal(0, 1, 6, -0.12), ...crystal(2, -1, 4, 0.25), ...crystal(-1, 2, 4, -0.25), ...crystal(1, 1, 3, 0)
  ], [240, 136], 13)
}

const connect = () => {
  const globe = range(-4, 4).flatMap((z) => grid(4).filter(([x, y]) => Math.hypot(x, y, z) < 4.5 && Math.hypot(x, y, z) > 3.2).map(([x, y]): Cube => {
    const land = Math.sin(x * 0.9 + z * 0.5) + Math.cos(y * 0.8 - z * 0.7) > 0.75
    return [x, y, z, land ? "#4fb477" : speck(x, y, z) < 2 ? "#2f6fd0" : "#3a7fe0"]
  }))
  const way = (path: string) => `<path d="${path}" fill="none" stroke="#f59312" stroke-width="2.5" stroke-dasharray="1 7" stroke-linecap="round"/>`
  return [
    ...blocks(globe, [240, 103], 11.5),
    way("M92 128Q150 40 236 52"), way("M388 128Q330 40 244 52"), way("M92 128Q190 200 240 150"), way("M388 128Q290 200 240 150"),
    ...blocks([[0, 0, 0, "#a55cf0"]], [84, 130], 20), ...blocks([[0, 0, 0, "#5fd08a"]], [396, 130], 20),
    ...blocks([[0, 0, 0, "#f59312"]], [240, 50], 13), ...blocks([[0, 0, 0, "#f59312"]], [240, 152], 13)
  ]
}

const minekube = () => blocks([
  ...island(5, ["#62b866", "#55a85b"], "#7a5a3e"),
  // a house, a tower and a game
  ...range(1, 2).flatMap((z) => grid(1).map(([x, y]) => [x - 2, y + 2, z, "#e8dcc0"] as Cube)),
  ...grid(1).map(([x, y]) => [x - 2, y + 2, 3, "#c4554d"] as Cube), [-2, 2, 4, "#c4554d"],
  ...range(1, 5).map((z) => [-1, -3, z, z === 5 ? "#35efd0" : "#8d96a3"] as Cube),
  [3, 0, 1, "#4cc3ee"], [3, 2, 1, "#a55cf0"], [2, 3, 1, "#f3d250"],
  ...range(0, 7).map((at) => [at % 2 + 0.5, Math.floor(at / 2) % 2 + 0.5 - 1, 4.6 + Math.floor(at / 4), speck(at, 1) < 2 ? "#ffb347" : "#f59312"] as Cube)
], [240, 128], 12)

const craftless = () => [
  rect(118, 24, 244, 152, "#0d1117", `rx="10" stroke="#3d444d"`),
  rect(118, 24, 244, 24, "#21262d", `rx="10"`),
  ...["#f0655b", "#f3bd4f", "#5fc35a"].map((color, index) => `<circle cx="${134 + index * 15}" cy="36" r="4" fill="${color}"/>`),
  ...([[66, 64, "#35d6b4"], [82, 96, "#8b949e"], [98, 44, "#35d6b4"], [114, 78, "#8b949e"], [130, 58, "#35d6b4"], [146, 88, "#8b949e"]] as const)
    .map(([y, width, color]) => rect(134, y, width, 6, color, `rx="3"`)),
  // who plays there without a person
  ...blocks([[0, 0, 0, "#4cc3ee"], [-0.62, 0.62, -0.1, "#3cb0dc", 0.26], [0.62, -0.62, -0.1, "#3cb0dc", 0.26]], [290, 108], 56),
  // its face, on the side that looks at the code
  `<g transform="matrix(.866 .5 0 1 241.5 80)">${[13, 35].map((x) => `<circle cx="${x}" cy="27" r="5.5" fill="#12303d"/><circle cx="${x - 1.6}" cy="25" r="2" fill="#ffffff"/>`).join("")}<path d="M20 35q4 4 8 0" fill="none" stroke="#12303d" stroke-width="2.2" stroke-linecap="round"/><path d="M5 35h5M39 35h5" stroke="#f08cb4" stroke-width="3.5" stroke-linecap="round"/></g>`
]

const more = () => blocks(grid(2).map(([x, y]) => {
  const color = ["#f59312", "#35d6b4", "#4cc3ee", "#a55cf0", "#5fd08a"][speck(x, y)]!
  return [x * 1.45, y * 1.45, [0, 0.6, 0.2, 1, 0.4][speck(y, x)]!, color] as Cube
}), [240, 112], 20)

const CARDS: Record<string, { readonly title: string; readonly note: string; readonly glow: string; readonly scene: () => ReadonlyArray<string> }> = {
  gate: { title: "Gate", note: "The proxy for your network, Java and Bedrock", glow: "#5a3a12", scene: gate },
  geyserite: { title: "Geyserite", note: "Bedrock players on your Java server", glow: "#17475a", scene: geyserite },
  vivianite: { title: "Vivianite", note: "Any Minecraft version on your Java server", glow: "#0f4f52", scene: vivianite },
  connect: { title: "Connect", note: "Your server at home, online for everyone", glow: "#1f3566", scene: connect },
  minekube: { title: "Minekube", note: "The open way to build game platforms", glow: "#24502f", scene: minekube },
  craftless: { title: "Craftless", note: "The real game, played by programs", glow: "#3c3553", scene: craftless },
  more: { title: "Everything else", note: "All our projects on GitHub", glow: "#3a3f47", scene: more }
}

/** The name of each file, and its picture */
export const cards = () => Object.entries(CARDS).map(([name, { glow, note, scene, title }]) =>
  [`see-${name}.svg`, picture(THEMES[1]!, WIDTH, HEIGHT, `${title}: ${note}`, [
    `<defs><radialGradient id="glow" cx=".5" cy=".4" r=".62"><stop stop-color="${glow}"/><stop offset="1" stop-color="#16191f"/></radialGradient></defs>`,
    rect(0.5, 0.5, WIDTH - 1, HEIGHT - 1, "url(#glow)", `rx="16" stroke="#3d444d"`),
    ...scene(),
    text(24, 226, title, { size: 25, weight: 700, color: "#ffffff" }),
    text(24, 251, note, { size: 17, color: "#c3cad3" }),
    `<path d="M440 219h14m-6 -6l6 6l-6 6" fill="none" stroke="#c3cad3" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/>`
  ])] as const
)
