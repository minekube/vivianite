#!/usr/bin/env bun
/** Turns the mappings of the pinned ViaVersion, ViaBackwards and ViaRewind into tables that the library reads in place. */

import { join, relative } from "path";
import { Console, Data, Effect } from "effect";
import { connections } from "./connections.ts";
import { idList, identity, inverse, loadMappings, type Ids } from "./mappings.ts";
import { Compound, parseNbt, type Tag } from "./nbt.ts";

const USAGE = `Usage: bun run data.ts [command]

  generate   Write crates/vivianite/src/data/tables.{bin,rs}. This is the default
  check      Fail if they are not what the pinned upstreams give`;

const ROOT = join(import.meta.dir, "../..");
const TARGET = join(ROOT, "crates/vivianite/src/data");
const assets = (project: string) => join(ROOT, `upstream/${project}/common/src/main/resources/assets/${project.toLowerCase()}/data`);
const VERSION = assets("ViaVersion");
const BACKWARDS = assets("ViaBackwards");
const OLD_ITEMS = join(ROOT, "upstream/ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_13to1_12_2/data");
const BIOMES = join(ROOT, "upstream/ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_16_2to1_16_1/data");
const REWIND = assets("ViaRewind");
const LEGACY_COLORS = join(ROOT, "upstream/ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_12to1_11_1/data");
const DATA_INDEXES = join(ROOT, "upstream/ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_8to1_9/data");
const OLDER_DATA_INDEXES = join(ROOT, "upstream/ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_8to1_7_6_10/data");
const ENTITY_TYPES = join(ROOT, "upstream/ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/entities");

class DataError extends Data.TaggedError("DataError")<{ message: string }> {}

/** Registries of ids, with the name of the field in Rust */
const REGISTRIES = {
  blockstates: "block_states",
  blocks: "blocks",
  items: "items",
  sounds: "sounds",
  entities: "entities",
  particles: "particles",
  argumenttypes: "argument_types",
  slot_displays: "slot_displays",
  recipe_serializers: "recipe_serializers",
  data_component_type: "data_components",
  attributes: "attributes",
  blockentities: "block_entities",
  statistics: "statistics",
  menus: "menus",
  enchantments: "enchantments",
  paintings: "paintings",
  fluids: "fluids",
  mob_effects: "mob_effects",
  potions: "potions",
} as const;
/** Nothing in Java asks for the way back of these */
const ONE_WAY = new Set(["blockstates", "statistics", "menus", "enchantments", "paintings", "fluids"]);
const TAGS = { item: "items", block: "blocks", entity_type: "entities", fluid: "fluids", enchantment: "enchantments" } as const;

/** Registries that a step sends as a whole */
const REGISTRY_FILES = ["block-sound-set-registry-26.4", "block-transformer-registry-26.3", "chat-registry-1.19", "chat-registry-1.19.1", "chat-types-1.19", "damage-types-1.19.4", "damage-types-1.20.3", "dimension-registry-1.16.2", "dispense-behavior-registry-26.4", "enchantments-1.21", "jukebox-songs-1.21", "sound-variant-registries-26.1", "timeline-registry-1.21.11"];
const BACKWARDS_REGISTRY_FILES = ["chat-types-1.19.1", "trim_pattern-1.19.4"];

/** What `loadExtras` changes with the settings that Via brings along: from an id to another one, and the new id */
const CHANGED_IDS: Record<string, Record<string, [from: number, to: number, id: number][]>> = {
  // A shrieker is crying obsidian, sculk-shriekers-to-crying-obsidian
  "1.19to1.18": { blockstates: [[18900, 18907, 16082]], items: [[329, 329, 1065]] },
  // Infested blocks are the ones that they look like, fix-infested-block-breaking
  "1.12to1.13": { blocks: [[1552, 1552, 1], [1553, 1553, 14], [1554, 1554, 3983], [1555, 1555, 3984], [1556, 1556, 3985], [1557, 1557, 3986]] },
};
/** How often its sources do that, with one that isn't used: scaffolding-to-water is off */
const PLACES_OF_CHANGED_IDS = 3;

const NONE = 0xffff;
const u16 = (values: Iterable<number>) => {
  const all = [...values];
  if (all.some((it) => !Number.isInteger(it) || it < 0 || it > NONE)) throw new Error("a number doesn't fit into 16 bits");
  return new Uint8Array(Uint16Array.from(all).buffer);
};
const varInts = (bytes: Int8Array | Uint8Array) => {
  const all: number[] = [];
  let [value, shift] = [0, 0];
  for (const byte of bytes) {
    value |= (byte & 127) << shift;
    shift += 7;
    if (byte & 128) continue;
    all.push(value);
    [value, shift] = [0, 0];
  }
  return all;
};
/** `IdRanges.decode`: how far each range is from the end of the one before it, and its length without its last id */
const idsOf = (bytes: Int8Array | Uint8Array) => {
  const numbers = varInts(bytes);
  const ids: number[] = [];
  for (let index = 0, next = 0; index < numbers.length; index += 2) {
    const start = next + numbers[index]!;
    next = start + numbers[index + 1]! + 1;
    for (let id = start; id < next; id++) ids.push(id);
  }
  return ids;
};
const u32 = (values: Iterable<number>) => new Uint8Array(Uint32Array.from(values).buffer);
const constant = (name: string) => name.toUpperCase().replaceAll(/[^A-Z0-9]+/g, "_");
const byBytes = (a: string, b: string) => Buffer.compare(Buffer.from(a), Buffer.from(b));

const varInt = (value: number): number[] => (value < 128 ? [value] : [(value & 127) | 128, ...varInt(value >>> 7)]);

/** The names of a `HashMap` in the order in which it gives them. `isCopy`: it was made of all of them at once. */
const inJavaOrder = (names: readonly string[], isCopy = false): string[] => {
  let size = 16;
  while (isCopy ? size < Math.floor(names.length / 0.75 + 1) : names.length > size * 0.75) size *= 2;
  const place = (name: string) => {
    let hash = 0;
    for (let i = 0; i < name.length; i++) hash = (Math.imul(hash, 31) + name.charCodeAt(i)) | 0;
    return (hash ^ (hash >>> 16)) & (size - 1);
  };
  return names.toSorted((a, b) => place(a) - place(b));
};

/** The contents of a packet, for those that are always the same */
class Packet {
  readonly bytes: number[] = [];

  varInt(value: number) {
    this.bytes.push(...varInt(value));
  }

  text(value: string) {
    const bytes = Buffer.from(value);
    this.bytes.push(...varInt(bytes.length), ...bytes);
  }

  float(value: number) {
    const bytes = Buffer.alloc(4);
    bytes.writeFloatBE(value);
    this.bytes.push(...bytes);
  }

  /** An item of 1.13 without a tag */
  item(id: number, amount = 1) {
    this.bytes.push(id >> 8, id & 255, amount, 0);
  }

  items(ids: readonly number[]) {
    this.varInt(ids.length);
    for (const id of ids) this.item(id);
  }
}

/** The bytes of all tables. The same table is only there once. */
class Pool {
  private readonly parts: Uint8Array[] = [];
  private readonly known = new Map<string, string>();
  size = 0;

  add(bytes: Uint8Array): string {
    if (bytes.length === 0) return "&[]";
    const key = Buffer.from(bytes).toString("latin1");
    const known = this.known.get(key);
    if (known) return known;
    const place = `part(${this.size}, ${bytes.length})`;
    this.known.set(key, place);
    this.parts.push(bytes);
    this.size += bytes.length;
    return place;
  }

  texts(all: readonly string[]): string {
    const bytes = all.map((it) => Buffer.from(it));
    let end = 0;
    return `Texts { text: ${this.add(Buffer.concat(bytes))}, ends: ${this.add(u32(bytes.map((it) => (end += it.length))))} }`;
  }

  bytes = () => Buffer.concat(this.parts);
}

const none = (id: number) => (id === -1 ? NONE : id);

const idMap = (pool: Pool, ids: Ids): string => {
  const { to, mappedSize, isIdentity } = ids;
  const kind = () => {
    if (isIdentity) return "Kind::Identity";
    // Items of 1.12 have their damage in the id, so they are few in a large range
    if (to.length >= NONE || to.some((it) => it >= NONE)) {
      return `Kind::Sparse(${pool.add(u32(to.flatMap((it, id) => (it === -1 ? [] : [id, it]))))})`;
    }
    const runs: number[] = [];
    for (let id = 0; id < to.length; id++) {
      const previous = id === 0 ? undefined : to[id - 1]!;
      if (previous === undefined || (previous === -1 ? to[id] !== -1 : to[id] !== previous + 1)) runs.push(id, none(to[id]!));
    }
    // Two numbers for each run or one for each id
    return runs.length <= to.length ? `Kind::Runs(${pool.add(u16(runs))})` : `Kind::Direct(${pool.add(u16(to.map(none)))})`;
  };
  return `IdMap { size: ${to.length}, mapped_size: ${mappedSize}, kind: ${kind()} }`;
};

const readBytes = (path: string) =>
  Effect.tryPromise({ try: () => Bun.file(path).bytes(), catch: (error) => new DataError({ message: `${relative(ROOT, path)}: ${error}` }) });

const attempt = <A>(what: string, run: () => A) =>
  Effect.try({ try: run, catch: (error) => new DataError({ message: `${what}: ${error instanceof Error ? error.message : error}` }) });

const files = (folder: string, prefix: string) => [...new Bun.Glob(`${prefix}*.nbt`).scanSync(folder)].sort(byBytes);

const generate = Effect.gen(function* () {
  const hash = new Bun.CryptoHasher("sha256");
  const read = (folder: string, name: string) => readBytes(join(folder, name)).pipe(
    Effect.tap((bytes) => Effect.sync(() => hash.update(name).update(bytes))),
  );
  const readNbt = (folder: string, name: string) =>
    Effect.flatMap(read(folder, name), (bytes) => attempt(name, () => parseNbt(bytes)));

  const pool = new Pool();
  const lines: string[] = [];
  const define = (name: string, type: string, value: string) => lines.push(`pub static ${name}: ${type} = ${value};`);

  // All names that ever were in a registry
  const table = yield* readNbt(VERSION, "identifier-table.nbt");
  const global = new Map([...table].map(([registry, names]) => {
    const sorted = [...new Set(names as string[])].sort(byBytes);
    define(`${constant(registry)}_NAMES`, "Texts", pool.texts(sorted));
    return [registry, { names: names as string[], place: new Map(sorted.map((it, i) => [it, i])) }] as const;
  }));

  // The names of each version
  const identifiers = new Map<string, Map<string, { global: number[]; rust: string }>>();
  for (const file of files(VERSION, "identifiers-")) {
    const data = yield* readNbt(VERSION, file);
    const version = file.slice("identifiers-".length, -".nbt".length);
    identifiers.set(version, yield* attempt(file, () => {
      const registries = new Map<string, { global: number[]; rust: string }>();
      for (const [registry, { names, place }] of global) {
        const ids = loadMappings(data, registry);
        if (!ids) continue;
        const own = ids.to.map((it) => {
          const name = names[it];
          if (name === undefined) throw new Error(`${registry} has no name ${it}`);
          return place.get(name)!;
        });
        // Of two equal names Java finds the last one
        const sorted = own.map((_, id) => id).sort((a, b) => own[a]! - own[b]! || a - b);
        const name = `${constant(registry)}_${constant(version)}`;
        define(name, "Names", `Names { all: &${constant(registry)}_NAMES, ids: ${pool.add(u16(own))}, sorted: ${pool.add(u16(sorted))} }`);
        registries.set(registry, { global: own, rust: name });
      }
      return registries;
    }));
  }

  /** The replacements that ViaBackwards has for new entities, `mapEntityTypeWithData`, by the versions of the data of the step */
  const replacements = new Map<string, [of: string, by: string][]>();
  const java = yield* Effect.tryPromise({
    try: async () => {
      const folder = join(ROOT, "upstream/ViaBackwards/common/src/main/java");
      const paths = [...new Bun.Glob("**/*.java").scanSync(folder)].sort();
      const texts = await Promise.all(paths.map((it) => Bun.file(join(folder, it)).text()));
      const folderOf = (index: number) => /\/protocol\/(v[^/]+)\//.exec(paths[index]!)?.[1];
      const versions = new Map<string, string>();
      for (const [index, text] of texts.entries()) {
        const [folder, data] = [folderOf(index), /(?:MappingData\w*|super)\(\s*"([\d.]+)",\s*"([\d.]+)"/.exec(text)];
        if (folder && data) versions.set(folder, `${data[1]}to${data[2]}`);
      }
      for (const [index, text] of texts.entries()) {
        const step = versions.get(folderOf(index) ?? "");
        const all = [...text.matchAll(/^ +mapEntityTypeWithData\(EntityTypes\w+(?:\.EntityType)?\.(\w+), EntityTypes\w+(?:\.EntityType)?\.(\w+)\)/gm)];
        if (step && all.length > 0) replacements.set(step, all.map(([, of, by]) => [of!.toLowerCase(), by!.toLowerCase()]));
      }
      const places = texts.join("\n").match(/Mappings\.setNewId\((?!id, mappedId)/g)?.length;
      if (places !== PLACES_OF_CHANGED_IDS) throw new Error(`ids are changed in ${places} places`);
      return texts.join("\n");
    },
    catch: (error) => new DataError({ message: `The sources of ViaBackwards: ${error}` }),
  });

  // Which kinds of entities belong to which others. Since 1.14 they have the ids of the registry, before that their own.
  for (const file of [...new Bun.Glob("EntityTypes*.java").scanSync(ENTITY_TYPES)].sort(byBytes)) {
    const source = new TextDecoder().decode(yield* read(ENTITY_TYPES, file));
    const version = file.slice("EntityTypes".length, -".java".length).replaceAll("_", ".");
    const hasRegistry = source.includes("void initialize(");
    yield* attempt(file, () => {
      const types = hasRegistry
        ? [...source.slice(0, source.indexOf("private static final EntityType[] TYPES")).matchAll(/^ {4}([A-Z0-9_]+)\((\w+)(, null)?\)[,;]/gm)]
            .map(([, name, parent, isAbstract]) => ({ name: name!, parent: parent!, isAbstract: isAbstract !== undefined, id: -1 }))
        : [...source.slice(source.indexOf("enum EntityType "), source.indexOf("private static final")).matchAll(/^ {8}([A-Z0-9_]+)(?:\((?:(-?\d+), )?(\w+)\))?[,;]/gm)]
            .map(([, name, id, parent]) => ({ name: name!, parent: parent ?? "null", isAbstract: (id ?? "-1") === "-1", id: Number(id ?? -1) }));
      const place = (name: string) => {
        const index = types.findIndex((it) => it.name === name);
        if (index === -1) throw new Error(`there is no ${name}`);
        return index;
      };
      const sorted = [...global.get("entities")!.place.keys()];
      const ids = hasRegistry
        ? identifiers.get(version)!.get("entities")!.global.map((it) => place(sorted[it]!.toUpperCase()))
        : Array.from({ length: Math.max(...types.map((it) => it.id)) + 1 }, (_, id) => types.findIndex((it) => it.id === id)).map((it) => (it === -1 ? NONE : it));
      if (ids.filter((it) => it !== NONE).length !== types.filter((it) => !it.isAbstract).length) throw new Error("not every kind has an id");
      const parents = types.map((it) => (it.parent === "null" ? NONE : place(it.parent)));
      define(`ENTITY_TYPES_${constant(version)}`, "EntityTypes",
        `EntityTypes { names: ${pool.texts(types.map((it) => it.name))}, parents: ${pool.add(u16(parents))}, by_id: ${pool.add(u16(ids))}, has_registry: ${hasRegistry} }`);

      // What isn't a mob had ids of its own before 1.14, some of them once more for each of their data
      if (!source.includes("enum ObjectType ")) return;
      const listed = source.slice(source.indexOf("enum ObjectType "));
      const objects = [...listed.slice(0, listed.indexOf("private static final")).matchAll(/^ {8}([A-Z0-9_]+)\((\d+), (?:(\d+), )?EntityType\.([A-Z0-9_]+)\)[,;]/gm)]
        .map(([, name, id, data, type]) => ({ name: name!, id: Number(id), data: Number(data ?? 0), type: place(type!) }));
      if (objects.length !== [...listed.matchAll(/^ {8}[A-Z0-9_]+\(/gm)].length) throw new Error("not every object is read");
      define(`OBJECT_TYPES_${constant(version)}`, "ObjectTypes", `ObjectTypes { names: ${pool.texts(objects.map((it) => it.name))}, all: ${pool.add(u16(objects.flatMap((it) => [it.id, it.data, it.type])))} }`);
    });
  }

  const itemNames = new Map([...new TextDecoder().decode(yield* read(OLD_ITEMS, "BackwardsItemMappings.java")).matchAll(/^ +add\("(\w+)", (\d+)\);$/gm)].map((it) => [Number(it[2]), it[1]!]));
  const steps: string[] = [];
  /** The mappings of items of ViaVersion's steps, ViaBackwards takes them for the way back */
  const forward = new Map<string, Ids>();
  for (const [folder, suffix] of [[VERSION, ""], [BACKWARDS, ""], [REWIND, "_REWIND"]] as const) {
    for (const file of files(folder, "mappings-")) {
      const [from, to] = file.slice("mappings-".length, -".nbt".length).split("to") as [string, string];
      const data = yield* readNbt(folder, file);
      yield* attempt(file, () => {
        const fields: string[] = [];
        // Block states had the id of their block before 1.13, and there Java calls them blocks
        const isFlattening = from === "1.12" && to === "1.13";
        for (const [registry, field] of Object.entries(REGISTRIES)) {
          if (isFlattening && registry === "blockstates") continue;
          const before = identifiers.get(from)?.get(registry);
          const after = identifiers.get(to)?.get(registry);
          const names = before && after;
          let ids = loadMappings(data, isFlattening && registry === "blocks" ? "blockstates" : registry);
          let back = ids && !ONE_WAY.has(registry) ? inverse(ids) : undefined;
          if (registry === "items" && folder === BACKWARDS && new RegExp(`"${from}",\\s*"${to}",\\s*\\w+\\.class`).test(java)) {
            back = forward.get(`${to}to${from}`);
            // Java wraps it, and then it no longer calls itself an identity
            if (back) ids ??= { ...identity(back.mappedSize, back.to.length), isIdentity: false };
          }
          for (const [first, last, id] of CHANGED_IDS[`${from}to${to}`]?.[registry] ?? []) {
            if (!ids) throw new Error(`there are no ids of ${registry} to change`);
            const own = identity(ids.to.length, ids.mappedSize);
            ids = { ...ids, to: (ids.isIdentity ? own : ids).to.map((it, old) => (old >= first && old <= last ? id : it)), isIdentity: false };
          }
          if (registry === "entities" && folder === BACKWARDS && before) {
            const sorted = [...global.get("entities")!.place.keys()];
            for (const [of, by] of replacements.get(`${from}to${to}`) ?? []) {
              const [id, other] = [of, by].map((name) => before.global.findIndex((it) => sorted[it] === name)) as [number, number];
              if (id === -1 || other === -1) throw new Error(`${of} or ${by} is no entity`);
              if (!ids) {
                if (id !== other) throw new Error(`${of} is replaced, but there are no other ids`);
                continue;
              }
              const mapped = ids.to[other]!;
              ids = { ...ids, to: ids.to.with(id, mapped), isIdentity: false };
              if (back && mapped >= 0) back = { ...back, to: back.to.with(mapped, id), isIdentity: false };
            }
          }
          if (!ids && names) {
            ids = identity(before.global.length, after.global.length);
            back = inverse(ids);
          }
          if (!ids) continue;
          if (registry === "items" && folder === VERSION) forward.set(`${from}to${to}`, ids);
          const known = names
            ? `Some((&${before.rust}, &${after.rust}))`
            : "None";
          // Java always keeps those of particles as if they changed
          const isSame = names && registry !== "particles" && before.global.length === after.global.length && before.global.every((it, i) => it === after.global[i]);
          fields.push(`    ${field}: Some(Mapped {
        ids: ${idMap(pool, ids)},
        back: ${back ? `Some(${idMap(pool, back)})` : "None"},
        names: ${known},
        same_names: ${Boolean(isSame)},
    }),`);
        }
        const tags = data.get("tags");
        if (tags instanceof Compound) {
          const unknown = [...tags.keys()].filter((it) => !(it in TAGS));
          if (unknown.length > 0) throw new Error(`the tags ${unknown} would be lost`);
          fields.push(`    tags: Tags {${Object.entries(TAGS).map(([registry, field]) => {
            const all = tags.get(registry);
            if (!(all instanceof Compound)) return `\n        ${field}: None,`;
            let end = 0;
            const lists = [...all.values()].map(idList);
            return `\n        ${field}: Some(TagTable {
            names: ${pool.texts([...all.keys()])},
            ends: ${pool.add(u16(lists.map((it) => (end += it.length))))},
            ids: ${pool.add(u16(lists.flat()))},
        }),`;
          }).join("")}\n    },`);
        }
        const blocks = data.get("changed_blocks") as Int32Array | undefined;
        if (blocks) fields.push(`    changed_blocks: Some(IdSet(${pool.add(u16([...new Set(blocks)].sort((a, b) => a - b)))})),`);
        const attributes = data.get("changed_environment_attributes") as Tag[] | undefined;
        if (attributes) fields.push(`    changed_environment_attributes: Some(${pool.texts((attributes as string[]).toSorted(byBytes))}),`);
        const models = data.get("custom_model_data");
        if (models instanceof Compound) {
          const rows = [...models].map(([id, it]) => [Number(id), it as number] as const).sort((a, b) => a[0] - b[0]);
          // 1.13 has no list of the names of all its items
          const names = rows.map((it) => itemNames.get(it[0]));
          const isOwn = folder === BACKWARDS && from === "1.13" && to === "1.12";
          if (isOwn && names.includes(undefined)) throw new Error("an item of 1.13 without a name");
          fields.push(`    custom_models: Some(CustomModels {
        ids: IdSet(${pool.add(u16(rows.map((it) => it[0])))}),
        models: ${pool.add(u32(rows.map((it) => it[1])))},
        names: ${isOwn ? `Some(${pool.texts(names as string[])})` : "None"},
    }),`);
        }
        const names = data.get("enchantmentnames");
        if (names instanceof Compound) {
          const rows = [...names].map(([id, it]) => [Number(id), it as string] as const).sort((a, b) => a[0] - b[0]);
          fields.push(`    enchantment_names: Some(NamesById {
        ids: IdSet(${pool.add(u16(rows.map((it) => it[0])))}),
        names: ${pool.texts(rows.map((it) => it[1]))},
    }),`);
        }
        const name = `V${constant(from)}_TO_${constant(to)}${suffix}`;
        steps.push(`    ("${folder === VERSION ? "ViaVersion" : folder === BACKWARDS ? "ViaBackwards" : "ViaRewind"}", "${from}", "${to}", &${name}),`);
        define(name, "StepData", `StepData {\n${fields.join("\n")}\n    ..EMPTY\n}`);
      });
    }
  }

  const translations = yield* Effect.flatMap(read(BACKWARDS, "translation-mappings.json"), (bytes) =>
    attempt("translation-mappings.json", () => JSON.parse(new TextDecoder().decode(bytes)) as Record<string, Record<string, string>>));
  for (const [version, texts] of Object.entries(translations)) {
    const sorted = Object.entries(texts).sort(([a], [b]) => byBytes(a, b));
    define(`TRANSLATIONS_${constant(version)}`, "TextMap", `TextMap(${pool.texts(sorted.flat())})`);
  }

  // The biomes before 1.16.2 and the ones that became one of them, `BiomeMappings1_16_1`
  const source = new TextDecoder().decode(yield* read(BIOMES, "BiomeMappings1_16_1.java"));
  const legacy = new Map([...source.matchAll(/^ +add\((\d+), "(\w+)"\);$/gm)].map((it) => [it[2]!, Number(it[1])]));
  const becomes = yield* Effect.flatMap(read(BACKWARDS, "biome-mappings.json"), (bytes) =>
    attempt("biome-mappings.json", () => JSON.parse(new TextDecoder().decode(bytes)) as Record<string, string>));
  const biomes = new Map(legacy);
  for (const [name, to] of Object.entries(becomes)) {
    const id = legacy.get(to);
    if (id === undefined) return yield* new DataError({ message: `biome-mappings.json: ${to} is no biome before 1.16.2` });
    biomes.set(name, id);
  }
  const byName = [...biomes].sort(([a], [b]) => byBytes(a, b));
  define("LEGACY_BIOMES", "IdsByName", `IdsByName { names: ${pool.texts(byName.map((it) => it[0]))}, ids: ${pool.add(u16(byName.map((it) => it[1])))} }`);

  // The texts of 1.12, and what they are called since 1.13: another name, `=` for the same one, or nothing if they are gone
  const language = new Map<string, [text: string, to: string]>();
  for (const line of new TextDecoder().decode(yield* read(VERSION, "mapping-lang-1.12-1.13.txt")).split("\n")) {
    const it = /^(-?)([^#=][^=]*)=(.*?)\r?$/s.exec(line.startsWith("#") ? "" : line);
    if (!it) continue;
    const [, removed, names, text] = it as unknown as [string, string, string, string];
    const [name, to] = removed ? [names] : names.split(/>(.*)/s, 2);
    language.set(name!, [text, removed ? "" : (to ?? "=")]);
  }
  define("LANGUAGE_1_12", "Language", `Language(${pool.texts([...language].sort(([a], [b]) => byBytes(a, b)).flat(2))})`);

  // `BackwardsMappingData1_13.getTranslateMappings`: of two texts that became the same one Java finds the last one of its map. Texts of the same name aren't there.
  const renamed = [...language].filter(([, [, to]]) => to !== "").map(([name, [, to]]) => [name, to === "=" ? name : to] as const);
  const before = new Map(inJavaOrder(renamed.map((it) => it[0])).map((name) => [new Map(renamed).get(name)!, name]));
  define("LANGUAGE_1_13_TO_1_12", "TextMap", `TextMap(${pool.texts([...before].filter(([name, old]) => name !== old).sort(([a], [b]) => byBytes(a, b)).flat())})`);

  const json = <A>(name: string) => Effect.flatMap(read(VERSION, name), (bytes) => attempt(name, () => JSON.parse(new TextDecoder().decode(bytes)) as A));

  // `RecipeData`: what `Protocol1_12_2To1_13.writeDeclareRecipes` writes. Its numbers are in order already, as JavaScript wants to have them.
  type Slot = number | number[] | null;
  type Recipe = { group?: string; result: number; count?: number; ingredients: Slot[]; grid: Slot[][]; ingredient: Slot; experience: number };
  const recipes = yield* json<Record<"shapeless" | "shaped" | "smelting", Record<string, Recipe>> & { special: Record<string, string> }>("itemrecipes1_12_2to1_13.json");
  const slot = (it: Slot): number[] => (it === null ? [] : Array.isArray(it) ? it : [it]);
  const declared = new Packet();
  declared.varInt(Object.values(recipes).flatMap((it) => Object.keys(it)).length);
  const start = (name: string, type: string) => {
    declared.text(name);
    declared.text(type);
  };
  for (const [id, it] of Object.entries(recipes.shapeless)) {
    start(`viaversion:legacy/${id}`, "crafting_shapeless");
    declared.text(it.group ?? "");
    declared.varInt(it.ingredients.length);
    for (const one of it.ingredients) declared.items(slot(one));
    declared.item(it.result, it.count);
  }
  for (const [id, it] of Object.entries(recipes.shaped)) {
    start(`viaversion:legacy/${id}`, "crafting_shaped");
    declared.varInt(it.grid[0]!.length);
    declared.varInt(it.grid.length);
    declared.text(it.group ?? "");
    for (const one of it.grid.flat()) declared.items(slot(one));
    declared.item(it.result, it.count);
  }
  for (const [name, it] of Object.entries(recipes.smelting)) {
    start(name, "smelting");
    declared.text(it.group ?? "");
    declared.items(slot(it.ingredient));
    declared.item(it.result, it.count);
    declared.float(it.experience);
    declared.varInt(200);
  }
  for (const [name, type] of Object.entries(recipes.special)) start(name, `crafting_special_${type}`);
  define("RECIPES_1_13", "&[u8]", pool.add(Uint8Array.from(declared.bytes)));

  // The tags that `Protocol1_12_2To1_13.SEND_DECLARE_COMMANDS_AND_TAGS` writes
  const flattening = yield* readNbt(VERSION, "mappings-1.12to1.13.nbt");
  define("TAGS_1_13", "&[u8]", yield* attempt("the tags of 1.13", () => {
    const packet = new Packet();
    for (const of of ["block_tags", "item_tags", "fluid_tags"]) {
      const all = new Map([...(flattening.get(of) as Compound)].map(([name, ids]) => [name.includes(":") ? name : `minecraft:${name}`, ids as Int32Array]));
      packet.varInt(all.size);
      for (const name of inJavaOrder([...all.keys()])) {
        packet.text(name);
        packet.varInt(all.get(name)!.length);
        for (const id of all.get(name)!) packet.varInt(id);
      }
    }
    return pool.add(Uint8Array.from(packet.bytes));
  }));
  const enchantments = [...(flattening.get("legacy_enchantments") as Compound)].map(([id, name]) => [Number(id), name as string] as const).sort((a, b) => a[0] - b[0]);
  define("ENCHANTMENTS_1_12", "NamesById", `NamesById { ids: IdSet(${pool.add(u16(enchantments.map((it) => it[0])))}), names: ${pool.texts(enchantments.map((it) => it[1]))} }`);

  // `BlockIdData`: the names of the blocks of 1.12 by their ids, what became of them, and what they were
  const numbers = Object.entries(yield* json<Record<string, string>>("blockNumberToString1.12.json")).map(([id, name]) => [Number(id), name] as const);
  define("BLOCK_NAMES_1_12", "NamesById", `NamesById { ids: IdSet(${pool.add(u16(numbers.map((it) => it[0])))}), names: ${pool.texts(numbers.map((it) => it[1]))} }`);
  const blocks = yield* json<Record<string, string[]>>("blockIds1.12to1.13.json");
  const were = new Map<string, string[]>();
  for (const old of inJavaOrder(Object.keys(blocks), true)) for (const name of blocks[old]!) were.set(name, [...(were.get(name) ?? []), old]);
  for (const [name, all] of [["BLOCKS_1_12_TO_1_13", Object.entries(blocks)], ["BLOCKS_1_13_TO_1_12", [...were]]] as const) {
    if (all.some(([, them]) => them.length === 0 || them.some((it) => it.includes(" ")))) throw new Error("a block has no name");
    define(name, "TextMap", `TextMap(${pool.texts(all.toSorted(([a], [b]) => byBytes(a, b)).flatMap(([a, b]) => [a, b.join(" ")]))})`);
  }

  // `LegacyBlockItemRewriter`: what ViaBackwards and ViaRewind show for the blocks and items of the version after, by their numbers
  const colors = [...new TextDecoder().decode(yield* read(LEGACY_COLORS, "BlockColors1_11_1.java")).matchAll(/COLORS\[\d+\] = "([^"]+)"/g)].map((it) => it[1]!);
  type Shown = Record<string, { id: number; data?: number; name?: string }>;
  // Nobody asks for those that ViaBackwards has for 1.8 and 1.9
  for (const [folder, versions] of [[BACKWARDS, ["1.10", "1.11", "1.11.1", "1.12"]], [REWIND, ["1.8", "1.9"]]] as const) for (const version of versions) {
    const file = `item-mappings-${version}.json`;
    const bytes = yield* read(folder, file);
    const all = yield* attempt(file, () => JSON.parse(new TextDecoder().decode(bytes)) as Partial<Record<"items" | "block-items" | "blocks", Shown>>);
    const legacy = (kinds: ("items" | "block-items" | "blocks")[]) => {
      const made = new Map<number, string>();
      for (const kind of kinds) for (const [key, { id, data = 0, name }] of Object.entries(all[kind] ?? {})) {
        const [from, to] = key.split("-").map((it) => Number(it.split(":")[0])) as [number, number?];
        const of = key.includes(":") ? Number(key.split(":")[1]) & 0xffff : 0xffff;
        if (kind !== "blocks" && name === undefined) throw new Error(`${file}: ${key} has no name`);
        for (let it = from; it <= (to ?? from); it++) {
          const shown = kind === "blocks" ? undefined : to === undefined ? name! : name!.replaceAll("%color%", colors[it - from] ?? "Unknown color");
          made.set(it * 0x10000 + of, `LegacyItem { key: 0x${(it * 0x10000 + of).toString(16).toUpperCase()}, id: ${id}, data: ${data}, name: ${shown === undefined ? "None" : `Some("\\u{a7}f${shown}")`} }`);
        }
      }
      return [...made].sort(([a], [b]) => a - b).map(([, it]) => it).join(", ");
    };
    const tables = yield* attempt(file, () => `LegacyItems { items: &[${legacy(["items", "block-items"])}], blocks: &[${legacy(["blocks", "block-items"])}] }`);
    define(`LEGACY_ITEMS_${constant(version)}`, "LegacyItems", tables);
  }

  // `EntityDataIndex1_9`: what became of the data of entities
  const source1_9 = new TextDecoder().decode(yield* read(DATA_INDEXES, "EntityDataIndex1_9.java"));
  const indexes = yield* attempt("EntityDataIndex1_9.java", () => {
    const kinds = (name: string) => [...["BYTE", "SHORT", "INT", "FLOAT", "STRING", "ITEM", "BLOCK_POSITION", "ROTATIONS"].entries()].find(([, it]) => it === name)?.[0];
    const newKinds = ["BYTE", "VAR_INT", "FLOAT", "STRING", "COMPONENT", "ITEM", "BOOLEAN", "ROTATIONS", "BLOCK_POSITION", "OPTIONAL_BLOCK_POSITION", "DIRECTION", "OPTIONAL_UUID", "OPTIONAL_BLOCK_STATE"];
    const constants = [...source1_9.slice(source1_9.indexOf("{") + 1, source1_9.indexOf("private static")).replace(/\/\/.*$/gm, "").matchAll(/([A-Z][A-Z0-9_]*)\(([^)]*)\)/g)];
    return constants.map(([, name, inside]) => {
      const [of, ...given] = inside!.split(",").map((it) => it.trim());
      const kind = (it: string | undefined) => {
        const [, version, name] = /^EntityDataTypes(1_8|1_9)\.(\w+)$/.exec(it ?? "") ?? [];
        const found = version === "1_8" ? kinds(name!) : newKinds.indexOf(name ?? "");
        if (found === undefined || found < 0) throw new Error(`${name}: ${it} is no type`);
        return `Some(${found})`;
      };
      // Those that are new have no type of 1.8, and the others the index of 1.9 only where it is another one
      const isNew = given.length === 2;
      const [index, old, next] = isNew ? [-1, "None", given[0]] : [Number(given[0]), kind(given[1]), given.length === 4 ? given[2] : given[0]];
      const type = given.at(-1) === "null" ? "None" : kind(given.at(-1));
      if (!Number.isInteger(index) || !/^\d+$/.test(next!) || given.length > 4) throw new Error(`${name} isn't understood`);
      return `DataIndex { name: "${name}", of: "${of}", old: ${index}, old_kind: ${old}, new: ${next}, new_kind: ${type} }`;
    });
  });
  define("DATA_INDEXES_1_9", "DataIndexes", `DataIndexes(&[${indexes.join(", ")}])`);

  // `EntityDataIndex1_7_6_10`: the same between 1.7 and 1.8
  const source1_7 = new TextDecoder().decode(yield* read(OLDER_DATA_INDEXES, "EntityDataIndex1_7_6_10.java"));
  const older = yield* attempt("EntityDataIndex1_7_6_10.java", () => {
    const names = { "1_7_6_10": ["BYTE", "SHORT", "INT", "FLOAT", "STRING", "ITEM", "POSITION"], "1_8": ["BYTE", "SHORT", "INT", "FLOAT", "STRING", "ITEM", "BLOCK_POSITION", "ROTATIONS"] };
    const all = [...source1_7.slice(source1_7.indexOf("{") + 1, source1_7.indexOf("private static")).matchAll(/([A-Z][A-Z0-9_]*)\(([^)]*)\)/g)];
    return all.map(([, name, inside]) => {
      const [of, index, old, ...given] = inside!.split(",").map((it) => it.trim());
      const kind = (it: string | undefined, version: keyof typeof names) => {
        const found = names[version].indexOf(it?.startsWith(`EntityDataTypes${version}.`) ? it.split(".")[1]! : "");
        if (found < 0) throw new Error(`${name}: ${it} is no type`);
        return `Some(${found})`;
      };
      const next = given.length === 2 ? given[0] : index;
      if (!/^-?\d+$/.test(index!) || !/^\d+$/.test(next!) || given.length > 2) throw new Error(`${name} isn't understood`);
      return `DataIndex { name: "${name}", of: "${of}", old: ${index}, old_kind: ${old === "null" ? "None" : kind(old, "1_7_6_10")}, new: ${next}, new_kind: ${kind(given.at(-1), "1_8")} }`;
    });
  });
  define("DATA_INDEXES_1_7", "DataIndexes", `DataIndexes(&[${older.join(", ")}])`);

  // `SoundEffectMappings1_9`: what the sounds of 1.8 are called since 1.9. Of two with one name the last one counts.
  const sounds1_9 = new TextDecoder().decode(yield* read(DATA_INDEXES, "SoundEffectMappings1_9.java"));
  const oldSounds = yield* attempt("SoundEffectMappings1_9.java", () => {
    const categories = ["MASTER", "MUSIC", "RECORD", "WEATHER", "BLOCK", "HOSTILE", "NEUTRAL", "PLAYER", "AMBIENT", "VOICE"];
    const constants = sounds1_9.slice(sounds1_9.indexOf("{") + 1, sounds1_9.indexOf(";", sounds1_9.indexOf("enum "))).split("\n").map((it) => it.trim()).map((it) => it.replace(/\s*\/\/.*$/, "")).filter(Boolean);
    const made = new Map(constants.map((line) => {
      const [, name, next, category, isIgnored] = /^[A-Z0-9_]+\("([^"]+)", "([^"]+)", SoundCategories1_8\.([A-Z]+)(, true)?\)[,;]?$/.exec(line) ?? [];
      if (!name || !categories.includes(category!)) throw new Error(`${line} isn't understood`);
      return [name, `OldSound { name: "${name}", new: "${next}", category: ${categories.indexOf(category!)}, is_of_breaking: ${name.startsWith("dig.") || !!isIgnored} }`] as const;
    }));
    return [...made].sort(([a], [b]) => byBytes(a, b)).map(([, it]) => it);
  });
  define("OLD_SOUNDS_1_8", "OldSounds", `OldSounds(&[${oldSounds.join(", ")}])`);

  // Without the setting for more of them
  define("CHANNELS_1_12_TO_1_13", "TextMap", `TextMap(${pool.texts(Object.entries(yield* json<Record<string, string>>("channelmappings-1.13.json")).sort(([a], [b]) => byBytes(a, b)).flat())})`);

  // `BlockStates1_13.forEach`, of which `BackwardsMappingData1_13` keeps the pistons. They have no namespace, so nothing is added to them.
  const states = yield* readNbt(VERSION, "blockstates-1.13.nbt");
  define("PISTONS_1_13", "IdsByName", yield* attempt("the states of 1.13", () => {
    const properties = (states.get("properties") as Compound[]).map((it) => (it.get("values") as string[]).map((value) => `${it.get("name")}=${value}`));
    const pistons: [name: string, id: number][] = [];
    let id = 0;
    for (const block of states.get("blockstates") as Compound[]) {
      const own = [...((block.get("properties") as Int32Array | undefined) ?? [])].map((it) => properties[it]!);
      const all = own.reduce<string[]>((made, values) => (made.length === 0 ? values : made.flatMap((it) => values.map((value) => `${it},${value}`))), []);
      for (const it of all.length === 0 ? [""] : all.map((one) => `[${one}]`)) {
        const name = `${block.get("name")}${it}`;
        if (name.includes("piston")) pistons.push([name, id]);
        id++;
      }
    }
    if (id !== 8582) throw new Error(`${id} states`);
    pistons.sort(([a], [b]) => byBytes(a, b));
    return `IdsByName { names: ${pool.texts(pistons.map((it) => it[0]))}, ids: ${pool.add(u16(pistons.map((it) => it[1])))} }`;
  }));

  const ranges = [["FLUIDS_26_1", "fluids-26.1", "fluids"], ["MOTION_BLOCKING_1_14", "heightmap-1.14", "motionBlocking"], ["NON_FULL_BLOCKS_1_14", "heightmap-1.14", "nonFullBlocks"]] as const;
  for (const [name, file, key] of ranges) {
    const all = parseNbt(yield* read(VERSION, `${file}.nbt`)).get(key);
    if (!(all instanceof Int8Array) && !(all instanceof Uint8Array)) throw new Error(`${file} has no ranges of ${key}`);
    define(name, "IdSet", `IdSet(${pool.add(u16(idsOf(all)))})`);
  }

  // Which blocks of 1.13 connect to which others
  const [blockStates, blockConnections] = [yield* readNbt(VERSION, "blockstates-1.13.nbt"), yield* readNbt(VERSION, "blockConnections.nbt")];
  const connected = yield* attempt("blockConnections.nbt", () => connections(blockStates, blockConnections, idsOf));
  define("CONNECTIONS_1_13", "Connections", `Connections {
    states: ${pool.add(connected.states)},
    blocks: &[${connected.blocks.map(([kind, ways]) => `(BlockKind::${kind}, ${ways})`).join(", ")}],
    attached: &[${connected.attached.map((it) => `Attached { faces: [${it.faces.join(", ")}], is_stair: ${it.isStair}, is_gate: ${it.isGate} }`).join(", ")}],
    ways: ${pool.add(u16(connected.ways.map(none)))},
}`);

  for (const file of REGISTRY_FILES) define(constant(file), "&[u8]", pool.add(yield* read(VERSION, `${file}.nbt`)));
  for (const file of BACKWARDS_REGISTRY_FILES) define(constant(file), "&[u8]", pool.add(yield* read(BACKWARDS, `${file}.nbt`)));

  const bytes = pool.bytes();
  const rust = `//! Generated by \`bun run generate\` in tools/data from the mappings of the pinned upstreams. Do not edit.
//! SHA-256 of the sources: ${hash.digest("hex")}
#![cfg_attr(rustfmt, rustfmt_skip)]

use super::connections::{Attached, BlockKind, Connections};
use super::{CustomModels, DataIndex, DataIndexes, OldSound, OldSounds, EMPTY, EntityTypes, IdMap, IdSet, IdsByName, Kind, Language, LegacyItem, LegacyItems, Mapped, Names, NamesById, ObjectTypes, StepData, TagTable, Tags, TextMap, Texts};

static BYTES: &[u8; ${bytes.length}] = include_bytes!("tables.bin");

const fn part(start: usize, length: usize) -> &'static [u8] {
    BYTES.split_at(start).1.split_at(length).0
}

${lines.join("\n")}

/// Whose mappings they are, from which version and to which one
pub static ALL: &[(&str, &str, &str, &StepData)] = &[
${steps.join("\n")}
];
`;
  return { bytes, rust };
});

const write = Effect.gen(function* () {
  const { bytes, rust } = yield* generate;
  yield* Effect.promise(() => Bun.write(join(TARGET, "tables.bin"), bytes));
  yield* Effect.promise(() => Bun.write(join(TARGET, "tables.rs"), rust));
  yield* Console.log(`${bytes.length} bytes of tables, ${rust.split("\n").length} lines that name them`);
});

const check = Effect.gen(function* () {
  const { bytes, rust } = yield* generate;
  const isSame = bytes.equals(yield* readBytes(join(TARGET, "tables.bin"))) && Buffer.from(rust).equals(yield* readBytes(join(TARGET, "tables.rs")));
  if (!isSame) yield* new DataError({ message: "The tables are not what the pinned upstreams give, run `bun run generate`" });
  yield* Console.log("The tables are what the pinned upstreams give");
});

const [command = "generate"] = process.argv.slice(2);
const main: Effect.Effect<void, DataError> =
  command === "generate" ? write : command === "check" ? check : Effect.fail(new DataError({ message: USAGE }));

process.exitCode = await Effect.runPromise(main.pipe(
  Effect.as(0),
  Effect.catch((error) => Console.error(error.message).pipe(Effect.as(1))),
));
