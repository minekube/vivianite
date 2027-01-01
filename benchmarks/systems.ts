// What is compared, and how each of it is started
export interface Variant {
  readonly id: string
  readonly name: string
  readonly version: string
  /** The name of the Dockerfile in images/ */
  readonly image: string
  readonly program: string
  /** With the memory of the container in MB */
  readonly command: (server: string, flags: ReadonlyArray<string>, address: string) => ReadonlyArray<string>
  /** The flags with which it is usually measured */
  readonly flags: ReadonlyArray<string>
  /** More flags that are tried for each limit */
  readonly limits?: (limit: number) => ReadonlyArray<ReadonlyArray<string>>
  /** Where somebody has to look who wants to know why there are two of it */
  readonly only?: "main"
  /** Only measured, and its image only made, if `--systems` names it */
  readonly isExtra?: true
}

const config = (_: string, flags: ReadonlyArray<string>) => [...flags, "--config", "/config.json"]

/** As Gate and everybody else has it behind a proxy of their own: nobody is asked for an account */
const viaproxy = (more: ReadonlyArray<string>) => (server: string, flags: ReadonlyArray<string>, address: string) => [
  ...flags, "-jar", "/viaproxy.jar", "cli", "--bind-address", "0.0.0.0:25565", "--target-address", address, // Without the quotes, 26.3 would be a number for it
  "--target-version", `"${server}"`,
  "--auth-method", "NONE", "--proxy-online-mode", "false", ...more
]

const SHARES = [55, 40, 70]
const COMPACT = "-XX:+UseCompactObjectHeaders"

export const VARIANTS: ReadonlyArray<Variant> = [
  { id: "vivianite", name: "Vivianite", version: "this commit, static with musl", image: "vivianite-musl", program: "/vivianite", command: config, flags: [], limits: () => [[]] },
  { id: "vivianite-glibc", name: "Vivianite with glibc", version: "this commit, with glibc", image: "vivianite-glibc", program: "/vivianite", command: config, flags: [], only: "main" },
  { id: "vialite", name: "vialite", version: "0.3.15 (ViaProxy 3.5.1, GraalVM)", image: "vialite", program: "/vialite", command: config, flags: [], isExtra: true },
  {
    id: "vialite-tuned", name: "vialite, tuned", version: "0.3.15 (ViaProxy 3.5.1, GraalVM)", image: "vialite", program: "/vialite", command: config, isExtra: true,
    flags: ["-Xmx1024m"], limits: (limit) => SHARES.map((share) => [`-Xmx${Math.floor(limit * share / 100)}m`])
  },
  { id: "viaproxy", name: "ViaProxy on a JVM", version: "3.5.1, Java 25", image: "viaproxy", program: "/viaproxy.jar", command: viaproxy([]), flags: [], only: "main" },
  {
    id: "viaproxy-tuned", name: "ViaProxy on a JVM, tuned", version: "3.5.1, Java 25", image: "viaproxy", program: "/viaproxy.jar",
    // The way to the proxy in front is on the same machine, so Vivianite doesn't compress there either
    command: viaproxy(["--compression-threshold=-1"]), flags: ["-XX:+UseSerialGC", COMPACT, "-Xmx1024m"],
    limits: (limit) => SHARES.map((share) => ["-XX:+UseSerialGC", COMPACT, `-Xmx${Math.floor(limit * share / 100)}m`])
  }
]
