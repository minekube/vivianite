// Containers with the prefix vivbench-run-, which are gone when their scope ends
import { Data, Effect } from "effect"
import { cpus, platform } from "node:os"

export class DockerError extends Data.TaggedError("DockerError")<{ command: string; output: string }> {
  override get message() {
    return `${this.command}: ${this.output}`
  }
}

/** Runs docker and returns what it says on both outputs, so the log of a container is complete. */
export const docker = (...args: ReadonlyArray<string>) => execute(["docker", ...args])

export const execute = (command: ReadonlyArray<string>) =>
  Effect.callback<string, DockerError>((resume) => {
    const process = Bun.spawn([...command], { stdout: "pipe", stderr: "pipe", stdin: "ignore" })
    Promise.all([new Response(process.stdout).text(), new Response(process.stderr).text(), process.exited]).then(
      ([out, error, code]) =>
        resume(code === 0 ? Effect.succeed(out + error) : Effect.fail(new DockerError({ command: command.join(" "), output: (error || out).trim() }))),
      (cause) => resume(Effect.fail(new DockerError({ command: command.join(" "), output: String(cause) })))
    )
    return Effect.sync(() => process.kill())
  })

/** One proxy with its players at a time. Several lanes share the machine, and each has processors of its own. */
export interface Lane {
  readonly index: number
  /** Of the proxy and of the players, for `--cpuset-cpus`. Without, the system decides. */
  readonly pinned?: { readonly proxy: string; readonly players: string }
}

/** Containers have fixed addresses, as Java remembers for a while that a name was unknown */
export const proxyOf = ({ index }: Lane) => `10.253.${78 + index}.2`
export const playersOf = ({ index }: Lane) => `10.253.${78 + index}.3`

/** Without a way to the internet. Nobody needs it here. */
export const network = ({ index }: Lane) => Effect.acquireRelease(
  docker("network", "create", "--internal", "--subnet", `10.253.${78 + index}.0/24`, `vivbench-run-${index}`).pipe(Effect.as(`vivbench-run-${index}`)),
  (name) => Effect.ignore(docker("network", "rm", name))
)

export const container = (name: string, options: ReadonlyArray<string>, image: string, args: ReadonlyArray<string>) =>
  Effect.acquireRelease(
    docker("create", "--name", `vivbench-run-${name}`, ...options, image, ...args).pipe(Effect.as(`vivbench-run-${name}`)),
    (id) => Effect.ignore(docker("rm", "-f", "-v", id))
  )

export const inspect = Effect.fn("inspect")(function*(name: string) {
  const [found] = JSON.parse(yield* docker("inspect", name))
  return found
})

/** For the names of the results. They only have to tell apart what is measured here on the same day. */
export const machineName = (architecture: string) =>
  platform() === "darwin" ? (cpus()[0]?.model ?? "unknown").toLowerCase().replaceAll(" ", "-") : `linux-${architecture}`
