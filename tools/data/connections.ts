/** What `ConnectionData.init` of ViaVersion and the `init` of each of its handlers make of the block states of 1.13 */

import { Compound } from "./nbt.ts";

/** `BlockFace` without top and bottom, which nothing attaches to */
const FACES = ["north", "south", "east", "west"];
/** `BlockFaceConnections.CONNECTION_TYPES`. The last one is only there or not. */
const CONNECTION_TYPES = 5;
const STAIR = String(CONNECTION_TYPES);

const WOODS = ["oak", "birch", "jungle", "dark_oak", "acacia", "spruce"];
const COLORS = ["white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue", "brown", "green", "red", "black"];
const STAIRS = [...WOODS, "cobblestone", "brick", "stone_brick", "nether_brick", "sandstone", "quartz", "red_sandstone", "purpur", "prismarine", "prismarine_brick", "dark_prismarine"];
const SHAPES = ["straight", "inner_left", "inner_right", "outer_left", "outer_right"];
const BURNING = new Set([
  "tnt", "vine", "bookshelf", "hay_block", "deadbush",
  ...["slab", "log", "planks", "leaves", "fence", "fence_gate", "stairs"].flatMap((it) => WOODS.map((wood) => `${wood}_${it}`)),
]);

interface Block {
  readonly id: number;
  readonly name: string;
  readonly properties: ReadonlyMap<string, string>;
}

/** `BlockStates1_13.forEach`: the keys of all states, in the order of their ids */
const keysOf = (data: Compound): string[] => {
  const table = data.get("properties") as Compound[];
  return (data.get("blockstates") as Compound[]).flatMap((block) => {
    const properties = block.get("properties") as Int32Array | undefined;
    if (!properties) return [block.get("name") as string];
    let states = [""];
    for (const index of properties) {
      const property = table[index]!;
      const values = property.get("values") as string[];
      states = states.flatMap((state) => values.map((value) => `${state && `${state},`}${property.get("name")}=${value}`));
    }
    return states.map((state) => `${block.get("name")}[${state}]`);
  });
};

/**
 * The order in which Java goes through the keys, an `Object2IntOpenHashMap` made for 8,582 of them. It decides which of the ages of a fire
 * stands for all of them, as the last one stays.
 */
const inOrderOfJava = (keys: readonly string[]): number[] => {
  const slots = new Array<number>(1 << 14).fill(-1);
  if (keys.length !== 8582) throw new Error(`${keys.length} states`);
  for (const [id, key] of keys.entries()) {
    let hash = 0;
    for (let at = 0; at < key.length; at++) hash = (Math.imul(hash, 31) + key.charCodeAt(at)) | 0;
    hash = Math.imul(hash, 0x9e3779b9);
    let slot = (hash ^ (hash >>> 16)) & (slots.length - 1);
    while (slots[slot] !== -1) slot = (slot + 1) & (slots.length - 1);
    slots[slot] = id;
  }
  return slots.reverse().filter((it) => it !== -1);
};

const parse = (key: string, id: number): Block => {
  const [name, rest] = key.split("[") as [string, string | undefined];
  return { id, name, properties: new Map(rest?.slice(0, -1).split(",").map((it) => it.split("=") as [string, string])) };
};

/** A block that connects, or that others look for: which one of its kind, what else of it counts, and where it stands for which way of connecting */
interface Role {
  readonly kind: string;
  readonly detail?: number;
  readonly way?: number;
}

const bits = (block: Block, names: readonly string[]) =>
  names.reduce((all, name, bit) => all | (block.properties.get(name) === "true" ? 1 << bit : 0), 0);
const facing = (block: Block) => {
  const face = FACES.indexOf(block.properties.get("facing")!);
  if (face === -1) throw new Error(`${block.name} faces nowhere`);
  return face;
};

/** Who takes part. Two blocks have the same handler in Java if they have the same kind and `of`. */
const roleOf = (block: Block): (Role & { of: string }) | undefined => {
  const { name, properties } = block;
  const is = (key: string, value: string) => properties.get(key) === value;
  const role = (kind: string, detail = 0, way?: number, of = name) => ({ kind, detail, way, of });
  const sides = ["east", "north", "south", "west"];
  if (name === "pumpkin_stem" || name === "melon_stem") return is("age", "7") ? role("Stem") : undefined;
  if (name === "attached_pumpkin_stem" || name === "attached_melon_stem") return role("Attached", 0, facing(block), name.slice("attached_".length));
  if (name === "carved_pumpkin") return role("Fruit", 0, undefined, "pumpkin_stem");
  if (name === "melon") return role("Fruit", 0, undefined, "melon_stem");
  if (name === "tripwire_hook") return role("TripwireHook", facing(block));
  if (name === "end_stone") return role("EndStone");
  if (name === "chorus_flower") return role("ChorusFlower");
  if (name === "snow" || name === "snow_block") return role("Snow", 0, undefined, "snow");
  if (name === "redstone_wire") {
    const power = Number(properties.get("power"));
    return role("Redstone", power, ["west", "south", "north", "east"].reduce((all, it) => all * 3 + ["none", "side", "up"].indexOf(properties.get(it)!), power));
  }
  if (name === "tripwire") return role("Tripwire", bits(block, ["attached", "disarmed", "powered"]), bits(block, ["attached", "disarmed", "powered", ...sides]));
  if (name === "fire") return role("Fire", 0, bits(block, ["east", "north", "south", "up", "west"]));
  if (name === "chorus_plant") return role("ChorusPlant", 0, bits(block, [...sides, "up", "down"]));
  if (["grass_block", "podzol", "mycelium"].includes(name)) return role("Grass", 0, bits(block, ["snowy"]));
  if (["rose_bush", "sunflower", "peony", "tall_grass", "large_fern", "lilac"].includes(name)) {
    return role("Flower", is("half", "lower") ? 1 : 0, is("half", "upper") ? 0 : undefined);
  }
  if (name === "iron_door" || WOODS.some((it) => name === `${it}_door`)) {
    const detail = (is("half", "lower") ? 1 : 0) | (is("open", "true") ? 2 : 0) | (is("powered", "true") ? 4 : 0) | (is("hinge", "right") ? 8 : 0) | (facing(block) << 4);
    return role("Door", detail, detail);
  }
  // What stands in water is left alone from here on
  if (is("waterlogged", "true")) return undefined;
  if (WOODS.some((it) => name === `${it}_fence`)) return role("Fence", 0, bits(block, sides));
  if (name === "nether_brick_fence") return role("NetherFence", 0, bits(block, sides));
  if (name === "glass_pane" || name === "iron_bars" || COLORS.some((it) => name === `${it}_stained_glass_pane`)) return role("Pane", 0, bits(block, sides));
  if (name === "cobblestone_wall" || name === "mossy_cobblestone_wall") return role("Wall", 0, bits(block, [...sides, "up"]));
  if (name === "chest" || name === "trapped_chest") return role("Chest", facing(block), (facing(block) << 2) | ["single", "left", "right"].indexOf(properties.get("type")!));
  if (STAIRS.some((it) => name === `${it}_stairs`)) {
    const detail = (is("half", "bottom") ? 1 : 0) | (SHAPES.indexOf(properties.get("shape")!) << 1) | (facing(block) << 4);
    return role("Stair", detail, detail);
  }
  return undefined;
};

/** How many ways to connect there are for each block of a kind */
const WAYS: Record<string, number> = {
  Stem: 4, Fence: 16, NetherFence: 16, Pane: 16, Wall: 32, ChorusPlant: 64, Chest: 16, Door: 64, Redstone: 1296, Stair: 64, Flower: 1, Tripwire: 128, Grass: 2, Fire: 32,
};
/** Ways that no block has: a chest has three types, a stair five shapes */
const HAS_GAPS = new Set(["Chest", "Stair"]);

export interface Connections {
  /** For each state its block, the detail, and what attaches to it with two bits for `occludes` and `burns` */
  readonly states: Uint8Array;
  /** The kind of each block, and where its ways begin */
  readonly blocks: readonly (readonly [kind: string, ways: number])[];
  /** For each type of connection which faces it attaches to, and whether it is a stair, which old fences ignore, or a gate, which they attach to on all sides */
  readonly attached: readonly { readonly faces: readonly number[]; readonly isStair: boolean; readonly isGate: boolean }[];
  /** The state for each way of connecting, -1 if there is none */
  readonly ways: readonly number[];
}

export const NO_ATTACHMENT = 63;
const OCCLUDES = 64;
const BURNS = 128;

export const connections = (states: Compound, data: Compound, idsOf: (ranges: Uint8Array) => number[]): Connections => {
  const keys = keysOf(states);
  const known = new Set(keys);
  if (known.size !== keys.length) throw new Error("two states have the same name");
  const all = new Uint8Array(keys.length * 3);
  const blocks: [string, number][] = [["None", 0]];
  const places = new Map<string, number>();
  const ways: number[] = [];

  /** The ways of a block are there as soon as one of its states is */
  const placeOf = (kind: string, of: string): number => {
    const key = `${kind} ${of}`;
    const place = places.get(key);
    if (place !== undefined) return place;
    // The fruit of a stem is another kind, but belongs to it
    blocks.push([kind, kind === "Fruit" ? blocks[placeOf("Stem", of)]![1] : ways.length]);
    for (let count = WAYS[kind] ?? 0; count > 0; count--) ways.push(-1);
    places.set(key, blocks.length - 1);
    return blocks.length - 1;
  };

  for (const id of inOrderOfJava(keys)) {
    const block = parse(keys[id]!, id);
    const role = roleOf(block);
    if (role) {
      const kind = role.kind === "Attached" ? "Stem" : role.kind;
      const place = placeOf(kind, role.of);
      // An attached stem is only what a stem becomes
      if (role.kind !== "Attached") all.set([place, role.detail ?? 0], id * 3);
      if (role.way !== undefined) ways[blocks[place]![1] + role.way] = id;
    }
    const { name } = block;
    if (name.includes("_wool") || name.includes("_carpet") || BURNING.has(name)) all[id * 3 + 2]! |= BURNS;
  }
  for (const [kind, start] of blocks) {
    if (kind !== "Fruit" && !HAS_GAPS.has(kind) && ways.slice(start, start + (WAYS[kind] ?? 0)).includes(-1)) throw new Error(`a way of ${kind} is missing`);
  }
  if (blocks.length > 256) throw new Error("too many blocks connect");

  for (let id = 0; id < keys.length; id++) all[id * 3 + 2]! |= NO_ATTACHMENT;
  const profiles = data.get("profiles") as Compound[];
  const profileOf = new Map<number, number>();
  for (const [index, profile] of profiles.entries()) {
    const unknown = [...profile.keys()].filter((it) => it !== "ids" && !(Number(it) <= CONNECTION_TYPES));
    if (unknown.length > 0) throw new Error(`the connections ${unknown} would be lost`);
    for (const id of idsOf(profile.get("ids") as Uint8Array)) {
      if (id >= keys.length || id === 0) throw new Error(`the state ${id} can't attach`);
      profileOf.set(id, index);
    }
  }
  // Which of them it is also says whether it is a gate. Without a face, a stair or a gate there is none.
  const attached: { faces: number[]; isStair: boolean; isGate: boolean }[] = [];
  const attachments = new Map<string, number>();
  for (let id = 0; id < keys.length; id++) {
    const profile = profiles[profileOf.get(id) ?? -1];
    const faces = Array.from({ length: CONNECTION_TYPES }, (_, it) => ((profile?.get(String(it)) as number | undefined) ?? 0) & 15);
    const one = { faces, isStair: profile?.has(STAIR) ?? false, isGate: keys[id]!.split("[")[0]!.endsWith("_fence_gate") };
    if (!one.isStair && !one.isGate && faces.every((it) => it === 0)) continue;
    const key = JSON.stringify(one);
    const place = attachments.get(key) ?? attached.push(one) - 1;
    attachments.set(key, place);
    if (place >= NO_ATTACHMENT) throw new Error("too many ways to attach");
    all[id * 3 + 2] = (all[id * 3 + 2]! & BURNS) | place;
  }
  for (const id of idsOf(data.get("occluding-states") as Uint8Array)) {
    if (id >= keys.length) throw new Error(`there is no state ${id}`);
    all[id * 3 + 2]! |= OCCLUDES;
  }
  return { states: all, blocks, attached, ways };
};
