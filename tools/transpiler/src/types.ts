/** What the types of Java are in Rust */

import { erased, simple, type Program, typeArguments } from "./tree.ts";

/**
 * - `copy`: a number and what is like one
 * - `text`: `String`, `&str` or `Cow<str>`
 * - `value`: never changes after it was made, so a copy is as good as the same object
 * - `object`: can change, so it matters who has it
 * - `symbol`: exists only while this is translated, or is always at hand under another name
 */
export type Kind = "copy" | "text" | "value" | "object" | "symbol";

export interface RustType {
  kind: Kind;
  rust: string;
}

const NUMBERS: Record<string, string> = { int: "i32", long: "i64", short: "i16", byte: "i8", char: "u16", float: "f32", double: "f64", boolean: "bool" };

const BOXES: Record<string, string> = {
  "java.lang.Integer": "int", "java.lang.Long": "long", "java.lang.Short": "short", "java.lang.Byte": "byte", "java.lang.Character": "char",
  "java.lang.Float": "float", "java.lang.Double": "double", "java.lang.Boolean": "boolean",
};

const NBT = "com.viaversion.nbt.tag.";
const API = "com.viaversion.viaversion.api.";
const MINECRAFT = `${API}minecraft.`;

/** The moves of an entity are one or two, for each packet that moves one, so they need no list */
export const isFew = (type: string) => type === `${MINECRAFT}Vector[]`;

const KNOWN: Record<string, RustType> = {
  "java.lang.String": { kind: "text", rust: "String" },
  "java.lang.Object": { kind: "value", rust: "()" },
  "com.viaversion.viaversion.api.minecraft.item.data.AttributeModifiers1_21.Display": { kind: "value", rust: "java::Display" },
  "com.viaversion.viaversion.api.minecraft.item.data.AttributeModifiers1_21.OverrideText": { kind: "value", rust: "java::Display" },
  "java.util.UUID": { kind: "copy", rust: "u128" },
  "java.time.Instant": { kind: "copy", rust: "i64" },
  "java.lang.StringBuilder": { kind: "object", rust: "String" },
  "java.util.BitSet": { kind: "object", rust: "Vec<u8>" },
  [`${NBT}CompoundTag`]: { kind: "object", rust: "Compound" },
  [`${NBT}ListTag`]: { kind: "object", rust: "List" },
  [`${NBT}Tag`]: { kind: "object", rust: "Tag" },
  [`${NBT}NumberTag`]: { kind: "value", rust: "Tag" },
  [`${NBT}StringTag`]: { kind: "object", rust: "NbtText" },
  [`${NBT}ByteTag`]: { kind: "copy", rust: "i8" },
  [`${NBT}ShortTag`]: { kind: "copy", rust: "i16" },
  [`${NBT}IntTag`]: { kind: "copy", rust: "i32" },
  [`${NBT}LongTag`]: { kind: "copy", rust: "i64" },
  [`${NBT}FloatTag`]: { kind: "copy", rust: "f32" },
  [`${NBT}DoubleTag`]: { kind: "copy", rust: "f64" },
  [`${NBT}ByteArrayTag`]: { kind: "object", rust: "Box<[u8]>" },
  [`${NBT}IntArrayTag`]: { kind: "object", rust: "Box<[i32]>" },
  [`${NBT}LongArrayTag`]: { kind: "object", rust: "Box<[i64]>" },
  [`${MINECRAFT}item.Item`]: { kind: "object", rust: "Item" },
  "java.net.URI": { kind: "value", rust: "java::Uri" },
  [`${MINECRAFT}item.StructuredItem`]: { kind: "object", rust: "Item" },
  [`${MINECRAFT}item.HashedStructuredItem`]: { kind: "object", rust: "HashedItem" },
  [`${MINECRAFT}item.HashedItem`]: { kind: "object", rust: "HashedItem" },
  [`${MINECRAFT}item.data.AdventureModePredicate`]: { kind: "value", rust: "AdventureModePredicate" },
  [`${MINECRAFT}item.data.StatePropertyMatcher`]: { kind: "value", rust: "item::adventure::StatePropertyMatcher" },
  [`${MINECRAFT}item.data.StatePropertyMatcher.RangedMatcher`]: { kind: "value", rust: "item::adventure::RangedMatcher" },
  [`${MINECRAFT}item.DataItem`]: { kind: "object", rust: "Item" },
  [`${MINECRAFT}item.data.BlockPredicate`]: { kind: "value", rust: "BlockPredicate" },
  [`${MINECRAFT}data.StructuredDataContainer`]: { kind: "object", rust: "Entries" },
  [`${MINECRAFT}data.StructuredDataKey`]: { kind: "symbol", rust: "&'static Component" },
  [`${MINECRAFT}entitydata.EntityData`]: { kind: "object", rust: "EntityData" },
  [`${MINECRAFT}entitydata.EntityDataType`]: { kind: "copy", rust: "i32" },
  [`${MINECRAFT}entitydata.types.EntityDataTypes1_12`]: { kind: "copy", rust: "i32" },
  [`${MINECRAFT}entitydata.types.EntityDataTypes1_9`]: { kind: "copy", rust: "i32" },
  "com.viaversion.viarewind.api.minecraft.entitydata.EntityDataTypes1_7_6_10": { kind: "copy", rust: "i32" },
  [`${MINECRAFT}entitydata.types.EntityDataTypes1_8`]: { kind: "copy", rust: "i32" },
  [`${MINECRAFT}entities.EntityType`]: { kind: "copy", rust: "EntityType" },
  [`${MINECRAFT}BlockFace`]: { kind: "copy", rust: "crate::types::BlockFace" },
  [`${MINECRAFT}BlockPosition`]: { kind: "copy", rust: "BlockPosition" },
  [`${MINECRAFT}GlobalBlockPosition`]: { kind: "value", rust: "GlobalBlockPosition" },
  [`${MINECRAFT}ChunkPosition`]: { kind: "copy", rust: "ChunkPosition" },
  [`${MINECRAFT}Vector3d`]: { kind: "copy", rust: "Vector" },
  [`${MINECRAFT}BlockChangeRecord`]: { kind: "object", rust: "BlockChange" },
  [`${MINECRAFT}SoundEvent`]: { kind: "value", rust: "SoundEvent" },
  [`${MINECRAFT}HolderSet`]: { kind: "value", rust: "HolderSet" },
  [`${MINECRAFT}RegistryEntry`]: { kind: "object", rust: "RegistryEntry" },
  [`${API}data.entity.DimensionData`]: { kind: "object", rust: "Dimension" },
  "com.viaversion.viaversion.data.entity.DimensionDataImpl": { kind: "object", rust: "Dimension" },
  [`${MINECRAFT}ProfileKey`]: { kind: "value", rust: "ProfileKey" },
  [`${MINECRAFT}PlayerMessageSignature`]: { kind: "value", rust: "PlayerMessageSignature" },
  [`${MINECRAFT}Particle`]: { kind: "object", rust: "Particle" },
  [`${MINECRAFT}Particle.ParticleData`]: { kind: "object", rust: "Argument" },
  [`${MINECRAFT}chunks.Chunk`]: { kind: "object", rust: "Chunk" },
  [`${MINECRAFT}chunks.ChunkSection`]: { kind: "object", rust: "Section" },
  [`${MINECRAFT}chunks.DataPalette`]: { kind: "object", rust: "Palette" },
  [`${MINECRAFT}blockentity.BlockEntity`]: { kind: "object", rust: "BlockEntity" },
  [`${MINECRAFT}GameProfile.Property`]: { kind: "value", rust: "ProfileProperty" },
  // Has itself inside
  [`${MINECRAFT}item.data.PotionEffectData`]: { kind: "value", rust: "effects::PotionEffectData" },
  [`${MINECRAFT}item.data.FilterableString`]: { kind: "value", rust: "filterable::FilterableString" },
  [`${MINECRAFT}item.data.FilterableComponent`]: { kind: "value", rust: "filterable::FilterableComponent" },
  [`${MINECRAFT}item.data.PotionEffect`]: { kind: "value", rust: "effects::PotionEffect" },
  [`${MINECRAFT}item.data.consumable.ApplyStatusEffects`]: { kind: "value", rust: "effects::ApplyStatusEffects" },
  [`${MINECRAFT}item.data.consumable.ConsumeEffect`]: { kind: "value", rust: "effects::ConsumeEffect" },
  [`${API}protocol.version.ProtocolVersion`]: { kind: "copy", rust: "ProtocolVersion" },
  [`${MINECRAFT}RegistryType`]: { kind: "copy", rust: "rewriter::tag::RegistryType" },
  "com.viaversion.viaversion.util.SerializerVersion": { kind: "copy", rust: "SerializerVersion" },
  "com.viaversion.viaversion.libs.mcstructs.text.TextComponent": { kind: "object", rust: "text::Component" },
  "com.google.gson.JsonElement": { kind: "object", rust: "Json" },
  "com.google.gson.JsonObject": { kind: "object", rust: "Json" },
  "com.google.gson.JsonPrimitive": { kind: "object", rust: "Json" },
  "com.viaversion.viaversion.libs.gson.JsonElement": { kind: "object", rust: "Json" },
  "com.viaversion.viaversion.libs.gson.JsonObject": { kind: "object", rust: "Json" },
  "com.viaversion.viaversion.libs.gson.JsonPrimitive": { kind: "object", rust: "Json" },
  "com.viaversion.viaversion.util.KeyMappings": { kind: "value", rust: "KeyMappings" },
  [`${API}protocol.packet.State`]: { kind: "copy", rust: "State" },
  [`${API}protocol.packet.PacketType`]: { kind: "copy", rust: "PacketType" },
  "com.viaversion.viabackwards.api.entities.storage.EntityReplacement": { kind: "copy", rust: "&'static rewriter::entity_data::Replacement" },
  "com.viaversion.viabackwards.api.entities.storage.WrappedEntityData": { kind: "object", rust: "Vec<EntityData>" },
  "com.viaversion.viabackwards.api.entities.storage.EntityObjectData": { kind: "copy", rust: "rewriter::legacy_items::Object" },
  "com.viaversion.viabackwards.api.data.MappedLegacyBlockItem": { kind: "copy", rust: "&'static crate::data::LegacyItem" },
  "com.viaversion.viaversion.util.IdAndData": { kind: "copy", rust: "rewriter::legacy_items::Block" },
  "com.viaversion.viabackwards.protocol.v1_14to1_13_2.storage.EntityPositionStorage1_14": { kind: "object", rust: "rewriter::position::Position" },
  "com.viaversion.viaversion.util.Unit": { kind: "copy", rust: "()" },
  "com.viaversion.viaversion.util.Key": { kind: "value", rust: "java::Key" },
};

/** What a name of a type stands for: something that has no place in Rust, as it is always the same or passed on in another way */
const SYMBOLS = [
  `${API}connection.UserConnection`, `${API}protocol.packet.PacketWrapper`, `${API}protocol.Protocol`, `${API}rewriter.Rewriter`,
  `${API}type.Type`, `${API}type.types.version.VersionedTypesHolder`, `${API}data.MappingData`, `${API}data.Mappings`,
  `${API}data.entity.EntityTracker`, `${API}data.entity.TrackedEntity`, `${API}minecraft.entitydata.types.AbstractEntityDataTypes`,
  `${API}data.entity.StoredEntityData`, `${API}connection.ProtocolInfo`,
  `${API}platform.ViaManager`, `${API}platform.providers.ViaProviders`, `${API}platform.providers.Provider`,
  "com.viaversion.viabackwards.api.entities.storage.EntityPositionHandler",
  "com.viaversion.viaversion.rewriter.entitydata.EntityDataHandlerEvent", "io.netty.buffer.ByteBuf", "java.util.concurrent.ThreadLocalRandom", "java.util.Random", "java.lang.Class",
];

export const isNumber = (type: string) => type in NUMBERS;
export const unboxed = (type: string) => BOXES[type] ?? type;
export const isText = (type: string | undefined) => type === "java.lang.String";
export const isArray = (type: string) => type.endsWith("[]");

/** The type of what is in a list, an array or a set */
export const element = (type: string): string => {
  if (isArray(type)) return type.slice(0, -2);
  const name = simple(type);
  if (/^Int(Array|Linked\w*|Open\w*)?(List|Set|Collection|SortedSet|HashSet)$/.test(name)) return "int";
  if (/^Long(Open\w*)?(Set|HashSet)$/.test(name)) return "long";
  if (name === "ListTag") {
    const inside = typeArguments(type)[0];
    return inside === undefined || inside === "java.lang.Object" ? `${NBT}Tag` : inside;
  }
  if (name === "IntArrayTag") return "int";
  if (name === "LongArrayTag") return "long";
  if (name === "ByteArrayTag") return "byte";
  return typeArguments(type)[0] ?? "java.lang.Object";
};

const NUMBER_NAMES: Record<string, string> = { Int: "int", Long: "long", Object: "", Reference: "", Byte: "byte", Boolean: "boolean", Float: "float", Double: "double" };

/** The types of the keys and values of a map */
export const entry = (type: string): [string, string] | null => {
  const name = simple(type);
  const primitive = /^(Int|Long|Object|Reference)2(Int|Long|Object|Reference|Byte|Boolean|Float|Double)(\w*Map|Function)$/.exec(name);
  const given = typeArguments(type);
  const next = (name: string) => NUMBER_NAMES[name] || (given.shift() ?? "java.lang.Object");
  if (primitive) return [next(primitive[1]!), next(primitive[2]!)];
  return /^(Hash|LinkedHash|Tree|Concurrent\w*|Bi|HashBi)?Map$/.test(name) ? [given[0] ?? "java.lang.Object", given[1] ?? "java.lang.Object"] : null;
};

export const isList = (type: string) => /^(List|ArrayList|LinkedList|Collection|IntList|IntArrayList|Collection|Deque|ArrayDeque)$/.test(simple(type));
export const isSet = (type: string) => /^(LongSet|LongOpenHashSet|Set|HashSet|LinkedHashSet|EnumSet|IntSet|IntOpenHashSet|IntArraySet|IntSortedSet|IntLinkedOpenHashSet)$/.test(simple(type));

export class Types {
  /** Classes of Via that become structs, by the path in Rust. The classes are asked for when they are used. */
  constructor(readonly program: Program, private readonly custom: (name: string) => RustType | null) {}

  /** What the type variables of the method that is translated stand for, if there is one of it for each */
  private bindings: Record<string, string> = {};

  bound<T>(bindings: Record<string, string>, action: () => T): T {
    const before = this.bindings;
    this.bindings = bindings;
    try {
      return action();
    } finally {
      this.bindings = before;
    }
  }

  /** What the type variables of a method are where it is called */
  unify(declared: string, given: string, bindings: Record<string, string>) {
    given = this.bindings[given] ?? given;
    if (/^[TVXY]$/.test(declared)) {
      if (!/\b[A-Z]\b/.test(given)) bindings[declared] ??= given;
      return;
    }
    const [all, others] = [typeArguments(declared), typeArguments(given)];
    if (all.length === others.length) all.forEach((it, index) => this.unify(it, others[index]!, bindings));
  }

  /** `null` if there is nothing for it yet */
  of(type: string): RustType | null {
    type = unboxed(this.bindings[type] ?? type);
    const number = NUMBERS[type];
    if (number) return { kind: "copy", rust: number };
    if (isArray(type)) {
      const inside = type === "byte[]" ? "u8" : this.of(element(type))?.rust;
      return inside === undefined ? null : { kind: "object", rust: isFew(type) ? `java::Few<${inside}>` : `Vec<${inside}>` };
    }
    if (/^[TVXY]$/.test(type)) return { kind: "value", rust: type };
    const name = erased(type);
    const known = KNOWN[name] ?? KNOWN[name.replace(/Impl$/, "")];
    if (known) return known;
    // Rewriters call the packets of their versions like this
    if (/^[CS][UM]?$/.test(name) || this.program.is(name, `${API}protocol.packet.PacketType`)) return KNOWN[`${API}protocol.packet.PacketType`]!;
    // The class of all entities of a version has them as its fields
    if (this.program.is(name, `${MINECRAFT}entities.EntityType`)) return KNOWN[`${MINECRAFT}entities.EntityType`]!;
    if (this.program.is(name, `${MINECRAFT}entities.ObjectType`)) return { kind: "copy", rust: "crate::data::ObjectType" };
    if (SYMBOLS.some((it) => this.program.is(name, it))) return { kind: "symbol", rust: "" };
    const given = () => typeArguments(type).map((it) => this.of(it)?.rust);
    if (simple(type) === "Holder") {
      const [value] = given();
      return value === undefined ? null : { kind: "value", rust: `Holder<${value}>` };
    }
    if (simple(type) === "Pair") {
      const [first, second] = given();
      return first === undefined || second === undefined ? null : { kind: "value", rust: `(${first}, ${second})` };
    }
    if (simple(type) === "Either") {
      const [left, right] = given();
      return left === undefined || right === undefined ? null : { kind: "value", rust: `java::Either<${left}, ${right}>` };
    }
    if (simple(type) === "ResolvableInt") return { kind: "value", rust: "java::Either<i32, String>" };
    if (simple(type) === "ResolvableFloat") return { kind: "value", rust: "java::Either<f32, String>" };
    if (simple(type) === "EitherHolder") {
      const [value] = given();
      return value === undefined ? null : { kind: "value", rust: `java::Either<Holder<${value}>, String>` };
    }
    if (simple(type) === "StructuredData" && !type.includes("?")) {
      const [value] = given();
      return value === undefined ? null : { kind: "value", rust: `item::Valued<${value}>` };
    }
    if (simple(type) === "Optional") {
      const [value] = given();
      return value === undefined ? null : { kind: "value", rust: `Option<${value}>` };
    }
    if (/^(Concurrent\w*)?Queue$/.test(simple(type))) {
      const inside = simple(element(type)) === "PacketWrapper" ? "crate::Wrapper<'static>" : this.of(element(type))?.rust;
      return inside === undefined ? null : { kind: "object", rust: `java::Queue<${inside}>` };
    }
    const pair = entry(type);
    if (pair) {
      const [key, value] = pair.map((it) => this.of(it)?.rust);
      return key === undefined || value === undefined ? null : { kind: "object", rust: `java::Map<${key}, ${value}>` };
    }
    if (isList(type) || isSet(type)) {
      const inside = this.of(element(type))?.rust;
      return inside === undefined ? null : { kind: "object", rust: `${isSet(type) ? "java::Set" : "Vec"}<${inside}>` };
    }
    return this.custom(name);
  }
}
