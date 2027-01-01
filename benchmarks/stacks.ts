// Folded stacks (`a;b;c 123`) by the innermost functions that are our own: bun stacks.ts <file> <MB|calls> [how many lines] [how deep]
const [file = "", unit = "MB", lines = "28", depth = "3"] = process.argv.slice(2)
const isOurs = (it: string) => /vivianite/.test(it) && !/^<?(tokio|core|std|alloc)\[/.test(it)
const short = (it: string) => it.replace(/\[[0-9a-f]{16}\]/g, "").replaceAll("vivianite::", "").replace(/^<(.*)>::/, "$1::")
const sums = new Map<string, number>()
let all = 0
for (const line of (await Bun.file(file).text()).split("\n")) {
  const at = line.lastIndexOf(" "), count = Number(line.slice(at + 1))
  if (at < 0 || !count) continue
  const ours = line.slice(0, at).split(";").filter(isOurs).reverse().slice(0, Number(depth)).map((it) => short(it).slice(0, 110))
  const key = ours.join("\n                <- ") || "not ours"
  sums.set(key, (sums.get(key) ?? 0) + count)
  all += count
}
const show = (value: number) => unit === "MB" ? `${(value / 1e6).toFixed(2)} MB` : `${value}`
console.log(`${show(all)} in all${unit === "MB" ? "" : ` ${unit}`}`)
for (const [key, value] of [...sums].sort((a, b) => b[1] - a[1]).slice(0, Number(lines))) console.log(`${show(value).padStart(11)} ${(value / all * 100).toFixed(1).padStart(4)}% ${key}`)
