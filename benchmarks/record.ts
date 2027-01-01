#!/usr/bin/env bun
// Records how a real client plays on a real server, for run.ts. Needs the lab of tools/real-clients, and some minutes for each pair.
import { Console, Effect } from "effect"
import { existsSync } from "node:fs"
import { mkdir, writeFile } from "node:fs/promises"
import { join } from "node:path"
import { CLIENT, docker, files, isBefore, isOnline, LAB, LabError, LIMITS, NETWORK, order, PROXY, quiet, ROOT, SERVER, startClient, startServer, waitFor } from "../tools/real-clients/main.ts"
import { numbered } from "../tools/real-clients/play.ts"

const USAGE = "Usage: VIVIANITE_LAB=vivbench bun record.ts <version of the client> <version of the server>"
const TAP = PROXY.replace(/proxy$/, "tap")
const IMAGE = "debian:bookworm-slim"
const BUILT = join(ROOT, "target/bench/glibc/release")

/** A platform in the air, so that no hill and no lake is in the way. The player walks along its middle and back, and the mobs are behind a fence on both sides. */
const HEIGHT = 120, LENGTH = 130, MOBS = 40
const WALK = 24_000

const PREPARE = [
  ...["doMobSpawning", "spawn_mobs", "doDaylightCycle", "advance_time", "doWeatherCycle", "advance_weather", "mobGriefing", "mob_griefing", "doTileDrops", "block_drops",
    "doMobLoot", "mob_drops", "doEntityDrops", "entity_drops", "sendCommandFeedback", "send_command_feedback", "commandBlockOutput", "command_block_output", "logAdminCommands", "log_admin_commands"].map((it) => `gamerule ${it} false`),
  // The dead would fall into the sun of the day
  "time set 14000", "weather clear", `setworldspawn 0 ${HEIGHT} 0`, `forceload add -26 -5 26 ${LENGTH}`, "gamemode creative @a", "gamemode 1 @a",
  `fill -25 ${HEIGHT - 1} -4 25 ${HEIGHT - 1} ${LENGTH} stone`,
  ...[-26, -3, 3, 26].map((x) => `fill ${x} ${HEIGHT} -4 ${x} ${HEIGHT + 2} ${LENGTH} glass`), ...[-5, LENGTH + 1].map((z) => `fill -26 ${HEIGHT} ${z} 26 ${HEIGHT + 2} ${z} glass`), `tp @a 0.5 ${HEIGHT} 0.5 0 0`
]

const KINDS = ["cow", "sheep", "pig", "chicken", "zombie", "skeleton", "creeper", "rabbit", "mooshroom", "horse"]

const summon = (server: string) => {
  const named = (it: string) => isBefore(server, "1.11") ? ({ horse: "EntityHorse", mooshroom: "MushroomCow" }[it] ?? it[0]!.toUpperCase() + it.slice(1)) : it
  const player = isBefore(server, "1.11") ? "Player" : "player"
  return [
    `kill @e[type=!${player}]`, "difficulty easy",
    ...Array.from({ length: MOBS }, (_, it) => `summon ${named(KINDS[it % KINDS.length]!)} ${(it % 2 ? 1 : -1) * (6 + it * 7 % 17)} ${HEIGHT} ${2 + it * 3} {PersistenceRequired:1b}`),
    `kill @e[type=${isBefore(server, "1.11") ? "Item" : "item"}]`
  ]
}

/** What happens around the player in a second, besides the mobs. What a version doesn't know it refuses. */
const second = (now: number): ReadonlyArray<string> => {
  const z = (now * 7) % LENGTH, block = ["stone", "dirt", "glass", "glowstone"][now % 4]
  return [
    `setblock 4 ${HEIGHT + 4} ${z} ${block}`, `setblock 5 ${HEIGHT + 4} ${z} ${now % 2 ? "chest" : "air"}`, `setblock -4 ${HEIGHT + 4} ${z} redstone_block`, `setblock -4 ${HEIGHT + 4} ${z} air`,
    `particle minecraft:flame 2 ${HEIGHT + 1} ${z} 1 1 1 0 20`, `particle flame 2 ${HEIGHT + 1} ${z} 1 1 1 0 20`,
    `playsound minecraft:block.note_block.harp master @a 0 ${HEIGHT} ${z}`, `playsound note.harp @a 0 ${HEIGHT} ${z}`,
    `scoreboard players set Points bench ${now}`, `scoreboard players set Deaths bench ${now % 7}`,
    ...now % 3 === 0 ? [`title @a actionbar {"text":"${now} seconds","color":"gold"}`, `say somebody says something, for the ${now}. time`] : [],
    ...now % 5 === 0 ? ["give @a diamond_sword 1", "give @a cooked_beef 3", "effect give @a speed 2 0", "effect @a speed 2 0"] : []
  ]
}

const record = Effect.fn("record")(function*(client: string, server: string) {
  const name = `${client}-on-${server}`, folder = join(import.meta.dir, "sessions", name)
  yield* files(() => mkdir(folder, { recursive: true }))
  yield* startServer(server, {
    LEVEL_TYPE: isBefore(server, "1.13") ? "DEFAULT" : "minecraft:normal", SEED: "4711", VIEW_DISTANCE: "8", SIMULATION_DISTANCE: "8", MEMORY: "1800M", DIFFICULTY: "peaceful"
  }, "bench-")
  const config = join(LAB, "bench.json")
  yield* files(() => writeFile(config, JSON.stringify({ backends: [{ name: "lab", address: `${TAP}:25566`, bind: "0.0.0.0:25565", version: server }] })))
  const start = (name: string, options: ReadonlyArray<string>, command: ReadonlyArray<string>) =>
    quiet(["rm", "-f", name]).pipe(Effect.andThen(docker(["run", "-d", "--name", name, ...LIMITS, ...options, IMAGE, ...command])))
  yield* start(PROXY, ["-v", `${BUILT}/vivianite:/vivianite:ro`, "-v", `${config}:/config.json:ro`], ["/vivianite", "--config", "/config.json"])
  yield* start(TAP, ["-v", `${BUILT}/vivianite-load:/load:ro`, "-v", `${folder}:/out`],
    ["/load", "record", "--client", `0.0.0.0:25565=${PROXY}:25565`, "--server", `0.0.0.0:25566=${SERVER}:25565`, "--out", "/out"])

  // Before the player comes too, so that what the server sends at first is only what belongs to this place
  yield* order(server, ["difficulty peaceful", ...PREPARE])
  yield* Effect.sleep("5 seconds")
  yield* order(server, PREPARE)
  // Nobody answers a client before it has loaded everything, see main.ts of the lab
  yield* docker(["pause", TAP])
  yield* startClient(client, TAP, true, 8)
  yield* waitFor("the client", docker(["logs", CLIENT]), (it) => it.includes("Connecting to"), 600)
    .pipe(Effect.andThen(Effect.sleep("12 seconds")), Effect.ensuring(quiet(["unpause", TAP])))
  yield* waitFor("the player", isOnline.pipe(Effect.map(String)), (it) => it === "true", 200)
  yield* Console.log(`${name}: the player is there`)
  yield* Effect.sleep("5 seconds")
  const press = (command: string) => docker(["exec", "-i", CLIENT, "sh", "-c", "cat > /tmp/in"], `${isBefore(client, "1.13") ? numbered(command) : command}\n`)
  yield* order(server, [...PREPARE, `scoreboard objectives add bench dummy`, "scoreboard objectives setdisplay sidebar bench"])
  yield* Effect.sleep("5 seconds")
  yield* order(server, summon(server))
  yield* Effect.sleep("3 seconds")

  const walk = Effect.fn("walk")(function*(z: number, direction: number) {
    yield* order(server, [`tp @a 0.5 ${HEIGHT} ${z}.5 ${direction} 0`])
    yield* press(`key w --duration ${WALK}`)
    yield* Effect.sleep(WALK + 800)
  })
  const around = Effect.gen(function*() {
    for (let now = 0; ; now++) {
      yield* Effect.all([order(server, second(now)), Effect.sleep("1 second")], { concurrency: 2 })
    }
  })
  yield* order(server, ["say bench-loop-begin"])
  yield* Effect.raceFirst(around, walk(0, 0).pipe(Effect.andThen(walk(Math.round(WALK / 1000 * 4.3), 180)), Effect.andThen(order(server, [`tp @a 0.5 ${HEIGHT} 0.5 0 0`, "clear @a"]))))
  yield* Effect.sleep("3 seconds")
  yield* order(server, ["say bench-loop-end"])
  yield* Effect.sleep("2 seconds")
  if (!(yield* isOnline)) return yield* new LabError({ message: "the player has gone" })
  yield* quiet(["rm", "-f", CLIENT])
  yield* Effect.sleep("3 seconds")
  yield* Console.log(yield* docker(["logs", TAP]))
  yield* Console.log(yield* docker(["logs", PROXY]))
  yield* Console.log(yield* docker(["run", "--rm", "-v", `${BUILT}/vivianite-load:/load:ro`, "-v", `${folder}:/${name}:ro`, IMAGE, "/load", "look", "--session", `/${name}`]))
})

const [client, server] = process.argv.slice(2)
const main = Effect.gen(function*() {
  if (!client || !server) return yield* new LabError({ message: USAGE })
  if (!existsSync(join(BUILT, "vivianite-load"))) return yield* new LabError({ message: "Build it first: bun run.ts build" })
  yield* record(client, server).pipe(Effect.ensuring(
    Effect.forEach([CLIENT, TAP, PROXY, SERVER], (it) => quiet(["rm", "-f", "-v", it])).pipe(Effect.andThen(quiet(["network", "rm", NETWORK])))))
})
Effect.runPromise(main.pipe(Effect.catch((it) => Console.error(it.message).pipe(Effect.andThen(Effect.sync(() => process.exit(1)))))))
