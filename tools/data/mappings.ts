/** What ViaVersion's MappingDataLoader and MappingDataBase make of a file of mappings */

import { Compound, type Tag } from "./nbt.ts";

/** Ids by ids, -1 for those without a counterpart */
export interface Ids {
  readonly to: readonly number[];
  readonly mappedSize: number;
  /** Java knows it as such: only then nothing is looked up */
  readonly isIdentity: boolean;
}

const varInts = function* (bytes: Uint8Array) {
  let value = 0;
  let shift = 0;
  for (const byte of bytes) {
    value |= (byte & 0x7f) << shift;
    shift += 7;
    if (byte < 0x80) {
      yield value;
      value = shift = 0;
    }
  }
  if (shift !== 0) throw new Error("a number is cut off");
};
const zigZag = (value: number) => (value >>> 1) ^ -(value & 1);

const number = (tag: Compound, key: string): number => {
  const value = tag.get(key);
  if (typeof value !== "number") throw new Error(`there is no number ${key}`);
  return value;
};

const pairs = (bytes: Uint8Array): [at: number, value: number][] => {
  const all = [...varInts(bytes)];
  let at = -1;
  let value = 0;
  return Array.from({ length: all.length / 2 }, (_, i) => [(at += 1 + all[2 * i]!), (value += zigZag(all[2 * i + 1]!))]);
};

/** MappingDataLoader.loadMappings */
export const loadMappings = (data: Compound, key: string): Ids | undefined => {
  const tag = data.get(key);
  if (!(tag instanceof Compound)) return undefined;
  if (number(data, "version") !== 2) throw new Error("the version of the format is not 2");
  const size = number(tag, "size");
  const mappedSize = (tag.get("mappedSize") as number | undefined) ?? -1;
  const range = (length: number) => Array.from({ length }, (_, i) => i);
  switch (number(tag, "id")) {
    case 0: {
      let previous = 0;
      const to = [...varInts(tag.get("val") as Uint8Array)].map((it) => (previous += zigZag(it)));
      if (to.length !== size) throw new Error(`${key} has ${to.length} values instead of ${size}`);
      return { to, mappedSize, isIdentity: false };
    }
    case 1: {
      const shifts = pairs(tag.get("val") as Uint8Array);
      const to = range(size);
      shifts.forEach(([from, start], i) => {
        const end = shifts[i + 1]?.[0] ?? size;
        for (let id = from; id < end; id++) to[id] = start + id - from;
      });
      return { to, mappedSize, isIdentity: false };
    }
    case 2: {
      const changes = pairs(tag.get("val") as Uint8Array);
      const last = changes.at(-1)?.[0] ?? -1;
      // Items of 1.12 have their damage in the id. There Java has a map, and the size is only the number of its entries.
      if (last >= size && !tag.has("nofill")) throw new Error(`${key} has the id ${last} but a size of ${size}`);
      const to = tag.has("nofill") ? new Array<number>(Math.max(size, last + 1)).fill(-1) : range(size);
      for (const [id, value] of changes) to[id] = value;
      return { to, mappedSize, isIdentity: false };
    }
    case 3: return identity(size, mappedSize);
    default: throw new Error(`${key} is stored in an unknown way`);
  }
};

export const identity = (size: number, mappedSize: number): Ids => ({
  to: Array.from({ length: size }, (_, id) => (mappedSize !== -1 && id >= mappedSize ? -1 : id)),
  mappedSize,
  isIdentity: true,
});

/** Mappings.inverse: if several ids have the same counterpart, the first one gets it back */
export const inverse = (ids: Ids): Ids => {
  if (ids.isIdentity) return identity(ids.mappedSize, ids.to.length);
  const to = new Array<number>(Math.max(ids.mappedSize, ids.to.reduce((a, b) => Math.max(a, b), -1) + 1)).fill(-1);
  for (let id = 0; id < ids.to.length; id++) {
    const mapped = ids.to[id]!;
    if (mapped !== -1 && to[mapped] === -1) to[mapped] = id;
  }
  return { to, mappedSize: ids.to.length, isIdentity: false };
};

/** IdRanges.decodeAsList, or a list that is not sorted */
export const idList = (tag: Tag): number[] => {
  if (tag instanceof Int32Array) return [...tag];
  if (!(tag instanceof Uint8Array)) throw new Error("ids are neither ranges nor a list");
  const all = [...varInts(tag)];
  const ids: number[] = [];
  let previousEnd = 0;
  for (let i = 0; i < all.length; i += 2) {
    const start = previousEnd + all[i]!;
    const end = start + all[i + 1]!;
    for (let id = start; id <= end; id++) ids.push(id);
    previousEnd = end + 1;
  }
  return ids;
};
