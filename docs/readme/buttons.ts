// The download buttons under the header, with the look of those on the website. One picture works on a light and a dark page,
// and two fit next to each other on a phone, where GitHub leaves 293 pixels of 360.
import { picture, rect, text, THEMES } from "./svg.ts"

const WIDTH = 142
const HEIGHT = 48

/** Lucide's download, its power sign for what has no file, and its box */
const ICONS = {
  download: "M12 15V3M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5",
  power: "M12 2v10M18.4 6.6a9 9 0 1 1-12.77.04",
  box: "M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16ZM3.3 7l8.7 5 8.7-5M12 22V12"
} as const

interface Button {
  readonly title: string
  readonly note: string
  readonly icon: keyof typeof ICONS
  /** The green ones need no download by hand, the dark ones are files */
  readonly main: boolean
}

const BUTTONS: Record<string, Button> = {
  gate: { title: "Gate", note: "Built in", icon: "power", main: true },
  container: { title: "Container", note: "amd64, arm64", icon: "box", main: true },
  "linux-amd64": { title: "Linux", note: "amd64", icon: "download", main: false },
  "linux-arm64": { title: "Linux", note: "arm64", icon: "download", main: false },
  windows: { title: "Windows", note: "amd64, .exe", icon: "download", main: false },
  macos: { title: "macOS", note: "Apple chips", icon: "download", main: false }
}

const draw = ({ icon, main, note, title }: Button) => {
  const [fill, line, color, quiet, circle] = main
    ? ["#0f7f86", "#0f7f86", "#ffffff", "#d3f5ef", "#0b6069"]
    : ["#24292f", "#57606a", "#ffffff", "#c9d1d9", "#3d444d"]
  return picture(THEMES[0]!, WIDTH, HEIGHT, `${title}, ${note}`, [
    rect(0.5, 0.5, WIDTH - 1, HEIGHT - 1, fill, `rx="${(HEIGHT - 1) / 2}" stroke="${line}"`),
    `<circle cx="24" cy="24" r="13" fill="${circle}"/>`,
    `<path transform="translate(16.2 16.2) scale(0.65)" d="${ICONS[icon]}" fill="none" stroke="${color}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>`,
    text(44, 22, title, { size: 14.5, weight: 650, color }),
    text(44, 37, note, { size: 11.5, color: quiet })
  ])
}

/** The name of each file, and its picture */
export const buttons = () => Object.entries(BUTTONS).map(([name, button]) => [`get-${name}.svg`, draw(button)] as const)
