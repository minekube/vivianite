#!/usr/bin/env bun
/**
 * Lets a real Minecraft client join a real server of another version through the program, and has the server show it everything it knows.
 * All three run in containers. The client is started by HeadlessMc: it is the game as it is sold, only drawing does nothing.
 */

import { existsSync } from "fs";
import { copyFile, mkdir, writeFile } from "fs/promises";
import { join } from "path";
import { Console, Data, Duration, Effect, Schedule } from "effect";
import { steps } from "./play.ts";
import { groups, PREPARE, type Reports } from "./show.ts";

const USAGE = `Usage: bun run join <version of the client> <version of the server> [option ...]
       bun run join build     Builds the program for the container, once before the others and after each change

  --direct       Without the program, to see what a client says about its own version
  --java         Through ViaProxy, the Java that we are compared with
  --gate         With Gate in front, which starts the program as it starts vialite
  --play         With a mod for its keys: the client walks, digs, builds, trades items, hits, eats and more, and the server says whether it saw that
  --program=<path>  Another program that is called in the same way, as vialite
  --record       Writes down what came in, into target/lab/records
  --only=<name>  Only groups whose name has this in it
  --keep         Leave server and client running`;

export const ROOT = join(import.meta.dir, "../..");
export const LAB = join(ROOT, "target/lab");
const BUILT = join(ROOT, "target/linux");
export const PROGRAM = join(BUILT, "release/vivianite");
const GATE = "ghcr.io/minekube/gate:v0.87.0";
const LAUNCHER = "https://github.com/headlesshq/headlessmc/releases/download/3.0.0-RC9/headlessmc.jar";
const LAUNCHER_SHA256 = "a343a7c51e48c566a5cd408bd0012ddf091ea105ecc31daff00af600d3a7218a";
/** With another name, several of them can run beside each other */
const NAME = process.env.VIVIANITE_LAB ?? "vivianite";
export const NETWORK = `${NAME}-lab`;
export const [SERVER, PROXY, CLIENT] = [`${NAME}-server`, `${NAME}-proxy`, `${NAME}-client`] as const;
/** The name of an account without one */
const PLAYER = "Offline";

export class LabError extends Data.TaggedError("LabError")<{ message: string }> {}

export const docker = (args: readonly string[], input = "") => Effect.tryPromise({
  try: async () => {
    const process = Bun.spawn(["docker", ...args], { stdin: new Blob([input]), stdout: "pipe", stderr: "pipe" });
    const [output, errors, code] = await Promise.all([new Response(process.stdout).text(), new Response(process.stderr).text(), process.exited]);
    if (code !== 0) throw new Error(`docker ${args.slice(0, 6).join(" ")}: ${errors.trim().slice(-600)}`);
    return output + errors;
  },
  catch: (it) => new LabError({ message: String(it) }),
});
export const quiet = (args: readonly string[]) => docker(args).pipe(Effect.ignore);
export const files = <T>(run: () => Promise<T>) => Effect.tryPromise({ try: run, catch: (it) => new LabError({ message: String(it) }) });

export const isBefore = (version: string, other: string) => {
  const [one, two] = [version, other].map((it) => it.split(".").map(Number));
  const index = [0, 1, 2].find((it) => (one![it] ?? 0) !== (two![it] ?? 0));
  return index !== undefined && (one![index] ?? 0) < (two![index] ?? 0);
};

/** The program as it is released, but only for this computer */
const build = Effect.gen(function* () {
  yield* files(() => mkdir(BUILT, { recursive: true }));
  yield* docker(["run", "--rm", "--cpus", "2", "-v", `${ROOT}:/src:ro`, "-v", `${BUILT}:/out`, "-v", "vivianite-cargo:/usr/local/cargo/registry", "-e", "CARGO_TARGET_DIR=/out", "-e", "CARGO_INCREMENTAL=0", "-w", "/src",
    "rust:1.100-alpine", "sh", "-c", "apk add -q musl-dev && cargo build -q --release --locked -j2 -p vivianite-proxy"]);
});

/** HeadlessMc. It downloads the games from Mojang, into target/lab too. */
const launcher = Effect.suspend(() => download(LAUNCHER, LAUNCHER_SHA256, join(LAB, "headlessmc.jar"))).pipe(Effect.as(join(LAB, "headlessmc.jar")));

/** Graphics.java. Built with the Java of this computer, which the oracle needs too */
const graphics = Effect.gen(function* () {
  const [folder, jar] = [join(LAB, "graphics"), join(LAB, "hmc/graphics.jar")];
  const run = (...command: readonly string[]) => files(async () => {
    const process = Bun.spawn([...command], { cwd: folder, stdout: "ignore", stderr: "pipe" });
    if ((await process.exited) !== 0) throw new Error(`${command[0]}: ${(await new Response(process.stderr).text()).slice(0, 600)}`);
  });
  yield* files(() => mkdir(folder, { recursive: true }));
  yield* files(() => writeFile(join(folder, "manifest.txt"), "Premain-Class: Graphics\n"));
  yield* run("jar", "xf", yield* launcher, "patcher/lwjgl/headlessmc-lwjgl.jar");
  yield* run("javac", "--release", "21", "-cp", "patcher/lwjgl/headlessmc-lwjgl.jar", "-d", "out", join(import.meta.dir, "Graphics.java"));
  yield* run("jar", "cfm", jar, "manifest.txt", "-C", "out", ".");
  return "-javaagent:/home/lab/graphics.jar";
});

const imageOf = (version: string) => `itzg/minecraft-server:${isBefore(version, "1.17") ? "java8" : "java25"}`;
export const LIMITS = ["--network", NETWORK, "--cpus", "2"];

/** `more`: other settings than those for showing things, in a world of their own with this name */
export const startServer = Effect.fn(function* (version: string, more: Readonly<Record<string, string>> = {}, world = "") {
  yield* quiet(["network", "create", NETWORK]);
  yield* quiet(["rm", "-f", SERVER]);
  const folder = join(LAB, `server-${world}${version}`);
  yield* files(() => mkdir(folder, { recursive: true }));
  const settings = {
    EULA: "TRUE", TYPE: "VANILLA", VERSION: version, ONLINE_MODE: "FALSE", MEMORY: "900M", VIEW_DISTANCE: "5", SIMULATION_DISTANCE: "4", SPAWN_PROTECTION: "0", ENABLE_RCON: "true",
    RCON_PASSWORD: "lab", MODE: "creative", LEVEL_TYPE: isBefore(version, "1.13") ? "FLAT" : "minecraft:flat", ENABLE_COMMAND_BLOCK: "TRUE", ENFORCE_SECURE_PROFILE: "FALSE", OPS: PLAYER,
    MAX_TICK_TIME: "-1", ENABLE_AUTOPAUSE: "FALSE", PAUSE_WHEN_EMPTY_SECONDS: "0", ALLOW_FLIGHT: "TRUE", BROADCAST_RCON_TO_OPS: "FALSE", CREATE_CONSOLE_IN_PIPE: "TRUE", ...more,
  };
  yield* docker(["run", "-d", "--name", SERVER, ...LIMITS, "-m", "1500m", ...Object.entries(settings).flatMap((it) => ["-e", it.join("=")]), "-v", `${folder}:/data`, imageOf(version)]);
  yield* waitFor("the server", docker(["logs", SERVER]), (log) => log.includes("RCON running"), 240);
});

export const waitFor = <E>(what: string, look: Effect.Effect<string, E>, isThere: (text: string) => boolean, seconds: number) =>
  look.pipe(Effect.filterOrFail(isThere, () => new LabError({ message: `${what} isn't there after ${seconds} seconds` })), Effect.retry({ schedule: Schedule.spaced("1 second"), times: seconds }));

/** What this version has, from the server itself. Before 1.13 it can't say it. */
const reportsOf = Effect.fn(function* (version: string) {
  if (isBefore(version, "1.13")) return undefined;
  const folder = join(LAB, `reports-${version}`);
  if (!existsSync(join(folder, "reports/registries.json"))) {
    const main = "net.minecraft.data.Main", jar = `/data/minecraft_server.${version}.jar`;
    const how = isBefore(version, "1.18") ? ["-cp", jar, main] : [`-DbundlerMainClass=${main}`, "-jar", jar];
    yield* docker(["run", "--rm", "--cpus", "2", "-v", `${join(LAB, `server-${version}`)}:/data:ro`, "-v", `${folder}:/out`, "-w", "/tmp", "--entrypoint", "java", imageOf(version), "-Xmx700M", ...how, "--reports", "--output", "/out"]);
  }
  const read = (name: string) => files(() => Bun.file(join(folder, "reports", name)).json());
  const blocks = yield* read("blocks.json");
  // 1.13 has a file for each registry
  const registries = existsSync(join(folder, "reports/registries.json")) ? yield* read("registries.json") : { "minecraft:item": { entries: yield* read("items.json") } };
  return { blocks, registries } as Reports;
});

const startProgram = Effect.fn(function* (version: string, records: string | undefined, path: string) {
  yield* quiet(["rm", "-f", PROXY]);
  const config = join(LAB, "proxy.json");
  yield* files(() => writeFile(config, JSON.stringify({ backends: [{ name: "lab", address: `${SERVER}:25565`, bind: "0.0.0.0:25565", version }], ...(records === undefined ? {} : { record: "/records" }) })));
  yield* docker(["run", "-d", "--name", PROXY, ...LIMITS, "-v", `${path}:/vivianite:ro`, "-v", `${config}:/config.json:ro`, ...(records === undefined ? [] : ["-v", `${records}:/records`]), "--entrypoint", "/vivianite", path === PROGRAM ? "alpine:latest" : "itzg/minecraft-server:java25", "--config", "/config.json"]);
});

/** Gate thinks that it is vialite */
const startGate = Effect.gen(function* () {
  yield* quiet(["rm", "-f", PROXY]);
  const config = join(LAB, "gate.yml");
  const via = { enabled: true, mode: "subprocess", binaryPath: "/vivianite", offline: true };
  yield* files(() => writeFile(config, JSON.stringify({ config: { bind: "0.0.0.0:25565", onlineMode: false, forwarding: { mode: "none" }, servers: { lab: `${SERVER}:25565` }, try: ["lab"], via } })));
  yield* docker(["run", "-d", "--name", PROXY, ...LIMITS, "-v", `${PROGRAM}:/vivianite:ro`, "-v", `${config}:/config.yml:ro`, GATE]);
});

/** The same Java that the oracle asks */
const startJava = Effect.fn(function* (version: string) {
  yield* quiet(["rm", "-f", PROXY]);
  const folder = join(LAB, "viaproxy");
  yield* files(() => mkdir(folder, { recursive: true }));
  yield* docker(["run", "-d", "--name", PROXY, ...LIMITS, "-m", "1g", "-v", `${join(ROOT, "target/oracle/viaproxy.jar")}:/viaproxy.jar:ro`, "-v", `${folder}:/run-it`, "-w", "/run-it", "--entrypoint", "java", imageOf("26.4.1"),
    "-Xmx700M", "-jar", "/viaproxy.jar", "cli", "--bind-address", "0.0.0.0:25565", "--target-address", `${SERVER}:25565`, "--target-version", version, "--auth-method", "NONE", "--proxy-online-mode", "false"]);
  yield* waitFor("ViaProxy", docker(["logs", PROXY]), (log) => log.includes("Binding proxy server"), 60);
});

const OPTIONS = [
  "onboardAccessibility:false", "skipMultiplayerWarning:true", "joinedFirstServer:true", "tutorialStep:none", "narrator:0", "simulationDistance:5", "maxFps:10", "pauseOnLostFocus:false",
];

/** Without an account the services say that nobody may play with others, 1.16.5 listens to that. If they aren't there, all is allowed. */
const NOBODY = ["auth", "account", "session", "services", "profiles"].map((it) => `-Dminecraft.api.${it}.host=http://nobody.invalid`).join(" ");

/** What is on the mouse otherwise, on the keys K and J. In the numbers of old versions, which new ones translate. */
const KEYS = ["key_key.attack:37", "key_key.use:36"];
const MODS = "https://github.com/headlesshq/hmc-specifics/releases/download/3.0.1";
/** Of HMC-Specifics, which presses the keys of the client */
const MODS_SHA256: Readonly<Record<string, string>> = {
  "1.7.10": "c9557932502a45e4c08adc291dc5dce2a7f41f6a74bd5c656b285911820dc09e", "1.8.9": "942e0ddc4117841746bcbf4fbc1a5e7d8804d1b0b985b2d9614621f52eea3192",
  "1.12.2": "9ede9eb5afa1f6bee5d8df0a385dd0559342f9db447917904773a5fd0fcc9931", "1.16.5": "b685c1e2ca30960ae9e7f3f1f56d4995d43f5fc08255c93ee77851754160cbb0",
  "1.18.2": "9e3cf173b0b9ea075ec35a7aa46e30519793ffa0a14712f376979281b58f1968", "1.20.6": "e7528c7ebe640e612d5af7b29d18bbb0aa85057cb45c9fa809751dc5254b6716",
  "1.21.4": "2a5be82618a5bec264149e5cc9307d2c4203c44ce227c9d46412aa24b680b666", "1.21.11": "91f04a9dd247be13d3826592012842fcdfd86d44a30d05f07df8d7aa8f680d4a",
  "26.3": "fad3ab9e6e4e539082acb3204f7815d17b5639632e819b2ed76ec50891d35e25",
};

const download = (url: string, sha256: string, path: string) => files(async () => {
  if (existsSync(path)) return;
  const response = await fetch(url), bytes = await response.arrayBuffer(), hash = new Bun.CryptoHasher("sha256").update(bytes).digest("hex");
  if (!response.ok || hash !== sha256) throw new Error(`${url} answered ${response.status} and has the SHA-256 ${hash}`);
  await Bun.write(path, bytes);
});

/** One that plays has Fabric, or Forge before 1.13, and a mod for its keys, and takes commands. The others are the game as it is. */
export const startClient = Effect.fn(function* (version: string, address: string, plays: boolean, distance = 5) {
  yield* quiet(["rm", "-f", CLIENT]);
  const loader = isBefore(version, "1.13") ? "forge" : "fabric";
  const [home, game] = [join(LAB, "hmc"), join(LAB, "hmc/.minecraft", plays ? `${loader}-${version}` : version)];
  yield* files(() => mkdir(game, { recursive: true }));
  yield* files(() => writeFile(join(game, "options.txt"), [...OPTIONS, `renderDistance:${distance}`, ...(plays ? ["guiScale:1", ...KEYS] : [])].join("\n") + "\n"));
  const jar = yield* launcher;
  yield* files(() => copyFile(jar, join(home, "headlessmc.jar")));
  const agent = isBefore(version, "26.4") ? "" : yield* graphics;
  const mod = MODS_SHA256[version];
  if (plays) {
    if (mod === undefined) return yield* new LabError({ message: `No keys for ${version}, only for ${Object.keys(MODS_SHA256).join(", ")}` });
    yield* files(() => mkdir(join(game, "mods"), { recursive: true }));
    yield* download(`${MODS}/hmc-specifics-${version}-3.0.1-${loader === "forge" ? "lexforge" : loader}-release.jar`, mod, join(game, "mods/hmc-specifics.jar"));
  }
  const launch = `mkfifo /tmp/in; (sleep 100000 > /tmp/in) & java -Xmx200M -Duser.home=/home/lab -jar headlessmc.jar launch ${plays ? `${loader} ` : ""}${version} -res 800x600 -lwjgl --offline --no-backup --server ${address}:25565 --jvm '-Xms200M -Xmx900M ${agent} ${NOBODY}' < /tmp/in`;
  yield* docker(["run", "-d", "--name", CLIENT, ...LIMITS, "-m", "2500m", "-v", `${home}:/home/lab`, "-w", "/home/lab", "--entrypoint", "sh", "itzg/minecraft-server:java25", "-c", launch]);
});

/** Says for each command what the server answers */
const say = (commands: readonly string[]) => docker(["exec", "-i", SERVER, "rcon-cli"], commands.join("\n") + "\n").pipe(
  // 1.12.2 closes some connections before it has read anything
  Effect.retry({ while: (it) => it.message.includes("Failed to connect to RCON"), schedule: Schedule.spaced("1 second"), times: 20 }),
  Effect.map((it) => it.split("\n").map((it) => it.replace(/^> /, "").trim())));
/** The remote console of servers before 1.13 runs commands beside the game, which ends the server sooner or later. Their own console doesn't. */
export const order = Effect.fn(function* (version: string, commands: readonly string[]) {
  if (!isBefore(version, "1.13")) return yield* say(commands);
  const log = docker(["logs", SERVER]).pipe(Effect.map((it) => it.split("\n")));
  const seen = (yield* log).length;
  yield* docker(["exec", "-i", "-u", "1000", SERVER, "sh", "-c", "cat > /tmp/minecraft-console-in"], commands.join("\n") + "\n");
  yield* Effect.sleep("100 millis");
  return (yield* log).slice(seen - 1).map((it) => it.replace(/^\[[^\]]*\] \[[^\]]*\]: /, ""));
});
const REFUSED = /^(Unknown|Incorrect|Expected|Invalid|Usage|Can't find|No such|Malformed|The entity UUID|.*<--\[HERE\]|There is no such|'.*' is not|Command not found)/;

export const isOnline = say(["list"]).pipe(Effect.map((it) => it.some((line) => line.includes(PLAYER))));

/** What a client says that has no account, no sound and no screen */
const USUAL = /Status: 401|authlib|user properties|profile key pair|realms|Realms|telemetry|SoundSystem|OpenAL|Narrator|narrator|libflite|flite|Unifont|unifont|GL_|OpenGL|Shader|shader|framebuffer|Skipping|advancement|Missing sound|Unable to play|Couldn't (find|play)|Datafixer|datafixer|oshi|Using missing texture|twitch stream|setting icon|nobody\.invalid|SignatureValidator|yggdrasil|Yggdrasil|unsupported uniform|profile properties|Vulkan|FML|nolookups|module-info|\[Client thread\/WARN\]: (=====|MOD HAS|Offendor|Use FML)|refmap|read a class file|headlessmc-lwjgl|LoaderException|IllegalArgumentException(: null)?$|Offender|minVersion|splash.properties|java.lang.Char|QuitCommand|picocli|paulscode|Forge Version|Debug labels|Failed to show window|Signaling|status=401|wrapInCompletionException|end_of_frame|missing Services public key/;
const SAYS = /\/(WARN|ERROR|FATAL)\]|Exception|disconnect|Disconnect/;

const program = Effect.gen(function* () {
  const options = process.argv.slice(2).filter((it) => it.startsWith("--")), [client, server] = process.argv.slice(2).filter((it) => !it.startsWith("--"));
  if (client === "build") return yield* build;
  if (client === undefined || server === undefined) return yield* new LabError({ message: USAGE });
  const plays = options.includes("--play");
  const only = options.find((it) => it.startsWith("--only="))?.slice(7) ?? "";
  const isDirect = options.includes("--direct"), isJava = options.includes("--java"), isGate = options.includes("--gate"), way = isDirect ? "directly" : isJava ? "through ViaProxy" : isGate ? "through Gate and Vivianite" : "through Vivianite";
  if (!isDirect && !isJava && !existsSync(PROGRAM)) return yield* new LabError({ message: `${PROGRAM} is missing, build it first` });

  const other = options.find((it) => it.startsWith("--program="))?.slice(10) ?? PROGRAM;
  const memory = (when: string) => isDirect || isJava || isGate ? Effect.void : docker(["exec", PROXY, "cat", "/proc/1/status"]).pipe(
    Effect.flatMap((it) => Console.log(`  memory ${when}: ${["VmRSS", "VmHWM"].map((name) => `${name} ${(Number(new RegExp(`${name}:\\s+(\\d+)`).exec(it)?.[1]) / 1024).toFixed(1)} MiB`).join(", ")}`)), Effect.ignore);
  const logs = join(LAB, "logs", `${client}-on-${server}${isDirect ? "-direct" : isJava ? "-java" : isGate ? "-gate" : ""}.log`);
  yield* files(() => mkdir(join(LAB, "logs"), { recursive: true }));
  const keepLog = docker(["logs", CLIENT]).pipe(Effect.flatMap((it) => files(() => writeFile(logs, it))), Effect.ignore);

  // Before 1.11 a player is called Player, and all others are to be killed
  const named = (it: string) => (isBefore(server, "1.11") ? it.replace("!player", "!Player") : it), prepare = PREPARE.map(named);
  yield* startServer(server);
  const reports = yield* reportsOf(server);
  if (!isDirect) yield* (isJava ? startJava(server) : isGate ? startGate : startProgram("auto", options.includes("--record") ? join(LAB, "records", `${client}-on-${server}`) : undefined, other));
  yield* order(server, prepare);
  // A client connects before it has loaded its models, and without a screen it doesn't wait with drawing them. So nobody answers it until then.
  // Java needs its time until it listens
  yield* Effect.sleep(other === PROGRAM ? "2 seconds" : "25 seconds");
  yield* memory("before anybody came");
  const door = isDirect ? SERVER : PROXY;
  yield* docker(["pause", door]);
  yield* startClient(client, door, plays);
  // One that has ended doesn't come anymore
  const log = docker(["inspect", "-f", "{{.State.Running}}", CLIENT]).pipe(Effect.flatMap((it) => docker(["logs", CLIENT]).pipe(Effect.map((log) => (it.includes("true") ? log : `${log}\nENDED`)))));
  yield* waitFor("the client", log, (it) => it.includes("Connecting to") || it.endsWith("\nENDED"), 600).pipe(Effect.andThen(Effect.sleep("12 seconds")), Effect.ensuring(quiet(["unpause", door])));
  if ((yield* log).endsWith("\nENDED")) return yield* new LabError({ message: `The client has ended:\n${(yield* log).slice(-1500)}` });
  let seen = 0;
  /** What is new in the log of the client, and is worth to be read */
  const complaints = docker(["logs", CLIENT]).pipe(Effect.map((log) => {
    const lines = log.split("\n"), fresh = lines.slice(seen);
    seen = lines.length;
    return fresh.filter((it) => SAYS.test(it) && !USUAL.test(it));
  }));
  const joined = yield* waitFor("the client", isOnline.pipe(Effect.map(String)), (it) => it === "true", 200).pipe(Effect.as(true), Effect.orElseSucceed(() => false));
  yield* Effect.sleep("5 seconds");
  const program = isDirect ? Effect.succeed("") : docker(["logs", PROXY]);
  const report = (lines: readonly string[]) => Effect.forEach([...new Set(lines)].slice(0, 12), (it) => Console.log(`    ${it.slice(0, 500)}`), { discard: true });
  yield* keepLog;
  if (!joined || !(yield* isOnline)) {
    yield* Console.log(`${client} on ${server} ${way}: did not join`);
    yield* report([...(yield* complaints), ...(yield* program).split("\n")]);
    return yield* new LabError({ message: "no" });
  }
  yield* Console.log(`${client} on ${server} ${way}: joined`);
  yield* memory("with one player");
  yield* report(yield* complaints);
  yield* order(server, prepare);

  let isWell = true;
  const press = (command: string) => docker(["exec", "-i", CLIENT, "sh", "-c", "cat > /tmp/in"], `${command}\n`);
  // The world is the one of the last time, in which the player can have died
  if (plays) yield* press("respawn").pipe(Effect.andThen(Effect.sleep("2 seconds")));
  const minor = (version: string) => { const [one = 0, two = 0] = version.split(".").map(Number); return one > 1 ? one : two; };
  for (const { name, before, does, asks, expects, never } of plays ? steps(minor(client), minor(server)).filter((it) => it.name.includes(only)) : []) {
    yield* order(server, before);
    yield* Effect.sleep("700 millis");
    const log = docker(["logs", SERVER]).pipe(Effect.map((it) => it.split("\n")));
    for (const it of does) {
      yield* typeof it === "number" ? Effect.sleep(Duration.millis(it)) : press(it);
    }
    yield* Effect.sleep("300 millis");
    const answers = asks.length === 0 ? yield* log : yield* order(server, asks), lines = yield* complaints, isThere = yield* isOnline;
    const isDone = isThere && answers.some((it) => expects.test(it)) && !answers.some((it) => never?.test(it));
    isWell &&= isDone && lines.length === 0;
    yield* Console.log(`  ${isDone ? "yes" : "NO "} ${name}${isThere ? "" : ". The client IS GONE"}`);
    yield* report(isDone ? lines : [...(asks.length === 0 ? [] : answers.filter((it) => it !== "")), ...lines]);
    if (!isThere) break;
  }
  for (const { name, batches } of plays ? [] : groups(reports).filter((it) => it.name.includes(only))) {
    yield* order(server, prepare);
    let [said, refused] = [0, 0];
    for (const commands of batches) {
      const answers = yield* order(server, commands.map(named));
      said += commands.length;
      refused += answers.filter((it) => REFUSED.test(it)).length;
      yield* Effect.sleep(Duration.millis(150));
    }
    yield* Effect.sleep("2 seconds");
    const isThere = yield* isOnline, lines = yield* complaints;
    // Who fell down has seen nothing of it
    const height = reports === undefined ? undefined : Number(/\[[^,]+, (-?[\d.]+)d/.exec((yield* say([`data get entity ${PLAYER} Pos`])).join(" "))?.[1]);
    if (height !== undefined && !(height > 90)) lines.push(`The player isn't on the platform anymore, but at ${height}`);
    isWell &&= isThere && lines.length === 0;
    yield* Console.log(`  ${name}: ${said} commands, ${refused} of them unknown to this server. The client ${isThere ? "is there" : "IS GONE"}${lines.length > 0 ? ` and says ${lines.length} things` : ""}`);
    yield* report(lines);
    if (!isThere) {
      const state = yield* docker(["inspect", "-f", "{{.State.Status}}, code {{.State.ExitCode}}, killed for its memory: {{.State.OOMKilled}}", CLIENT]);
      yield* Console.log(`    Its container: ${state.trim()}`);
      const log = `${yield* docker(["logs", SERVER])}\n${yield* program}`;
      yield* report(log.split("\n").filter((it) => /Offline lost|WARN\b|Exception/.test(it)).slice(-6));
      break;
    }
  }
  yield* memory("after all of that");
  yield* keepLog;
  if (!options.includes("--keep")) yield* Effect.forEach([CLIENT, PROXY, SERVER], (it) => quiet(["rm", "-f", it]), { discard: true });
  if (!isWell) return yield* new LabError({ message: "The client was not content" });
});

if (import.meta.main) Effect.runPromise(program.pipe(Effect.catch((it) => Console.error(it.message).pipe(Effect.andThen(Effect.sync(() => process.exit(1)))))));
