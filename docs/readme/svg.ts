// What all pictures have in common: colors, text and the frame

export interface Theme {
  readonly name: "light" | "dark"
  readonly surface: string
  readonly card: string
  readonly line: string
  readonly text: string
  readonly muted: string
  /** Vivianite, vialite, vialite tuned, ViaProxy as documented, ViaProxy tuned. Each pair was checked for color blindness on this surface. */
  readonly series: readonly [string, string, string, string, string]
}

export const THEMES: ReadonlyArray<Theme> = [
  {
    name: "light", surface: "#ffffff", card: "#f6f8fa", line: "#d1d9e0", text: "#1f2328", muted: "#59636e",
    series: ["#009e8c", "#005588", "#a01c3c", "#d9691e", "#6a4ce2"]
  },
  {
    name: "dark", surface: "#0d1117", card: "#151b23", line: "#3d444d", text: "#f0f6fc", muted: "#9198a1",
    series: ["#1fa99b", "#1a6fd0", "#b0325a", "#d9691e", "#9887ef"]
  }
]

const FONT = `-apple-system, BlinkMacSystemFont, "Segoe UI", "Noto Sans", Helvetica, Arial, sans-serif`

export const escape = (text: string) => text.replace(/[&<>"]/g, (it) => `&#${it.charCodeAt(0)};`)

/** The pictures are 640 wide, so that text of 18 can still be read on a phone. */
export const WIDTH = 640

export interface TextOptions {
  readonly size?: number
  readonly weight?: number
  readonly color?: string
  readonly anchor?: "start" | "middle" | "end"
}

export const text = (x: number, y: number, content: string, options: TextOptions = {}) => {
  const { size = 18, weight = 400, color = "currentColor", anchor = "start" } = options
  return `<text x="${x}" y="${y}" font-size="${size}" font-weight="${weight}" fill="${color}" text-anchor="${anchor}">${escape(content)}</text>`
}

export const rect = (x: number, y: number, width: number, height: number, fill: string, more = "") =>
  `<rect x="${x}" y="${y}" width="${width}" height="${height}" fill="${fill}"${more && ` ${more}`}/>`

/** A bar with a round end, straight where it starts */
export const bar = (x: number, y: number, width: number, height: number, fill: string) => {
  const radius = Math.min(4, width)
  const right = x + width
  return `<path fill="${fill}" d="M${x} ${y}H${right - radius}Q${right} ${y} ${right} ${y + radius}V${y + height - radius}Q${right} ${y + height} ${right - radius} ${y + height}H${x}Z"/>`
}

export const picture = (theme: Theme, width: number, height: number, title: string, body: ReadonlyArray<string>) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}" width="${width}" height="${height}" role="img" color="${theme.text}" font-family="${escape(FONT)}">
<title>${escape(title)}</title>
${body.filter(Boolean).join("\n")}
</svg>
`
