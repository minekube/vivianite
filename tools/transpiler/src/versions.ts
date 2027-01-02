/**
 * What a version writes in its own way: its components, the data of its entities and its particles.
 *
 * Java says that in `VersionedTypes`, in the classes that it names there, and in the protocol that leads to the version, which fills them.
 */

import { refuse, Refused } from "./body.ts";
import { type Class, erased, type Node, type Program, simple, walk } from "./tree.ts";

const API = "com.viaversion.viaversion.api.";

/** Those that have items in them, by their names in Java. There is one for each way in which a version writes items. */
export const versionKey = (program: Program, keys: string, name: string, hasTemplates: boolean): string | null => {
  let of = program.classes.get(erased(keys)) ?? null;
  while (of && !of.fields.has(name)) of = program.above(of);
  if (!of) return null;
  const since = simple(of.name).replace("StructuredDataKeys", "");
  const items = (first: string) => (hasTemplates ? "26_1" : first);
  switch (name) {
    case "container": return `CONTAINER${since === "1_20_5" ? since : items("1_21_2")}`;
    case "chargedProjectiles": return `CHARGED_PROJECTILES${items("1_20_5")}`;
    case "bundleContents": return `BUNDLE_CONTENTS${items("1_20_5")}`;
    case "useRemainder": return `USE_REMAINDER${items("1_21_2")}`;
    case "canPlaceOn": return `CAN_PLACE_ON${since}`;
    case "canBreak": return `CAN_BREAK${since}`;
    case "potDecorations": return `POT_DECORATIONS${since}`;
    case "sulfurCubeContent": return `SULFUR_CUBE_CONTENT${since}`;
    default: return null;
  }
};

const KINDS: Record<string, string> = {
  "Types.BYTE": "Fixed(1)", "Types.SHORT": "Fixed(2)", "Types.INT": "Fixed(4)", "Types.VECTOR": "Fixed(12)", "Types.VAR_INT": "VarInt", "Types.VAR_LONG": "VarLong", "Types.FLOAT": "Fixed(4)", "Types.STRING": "String",
  "Types.TRUSTED_TAG": "Text", "Types.COMPONENT": "Json", "Types.OPTIONAL_COMPONENT": "OptionalJson", "Types.TRUSTED_OPTIONAL_TAG": "OptionalText", "Types.BOOLEAN": "Boolean", "Types.ROTATIONS": "Fixed(12)",
  "Types.BLOCK_POSITION1_14": "Fixed(8)", "Types.BLOCK_POSITION1_8": "Position1_8", "Types.OPTIONAL_POSITION1_8": "OptionalPosition1_8", "Types.OPTIONAL_POSITION_1_14": "Optional(8)", "Types.OPTIONAL_UUID": "Optional(16)",
  "Types.COMPOUND_TAG": "Shape(&COMPOUND)", "Types.VILLAGER_DATA": "VarInts(3)", "Types.OPTIONAL_VAR_INT": "OptionalVarInt",
  "Types.OPTIONAL_GLOBAL_POSITION": "OptionalGlobalPosition", "Types.VECTOR3F": "Fixed(12)", "Types.QUATERNION": "Fixed(16)",
  "Types.RESOLVABLE_PROFILE": "Shape(&RESOLVABLE_PROFILE)", "PaintingVariant.TYPE1_21_2": "Painting",
  "PaintingVariant.TYPE1_21": "Painting1_21", "Types.ITEM1_20_2": "Item", "Types.ITEM1_13_2": "Item", "Types.ITEM1_13": "Item", "Types.ITEM1_8": "Item", "RewindTypes.COMPRESSED_NBT_ITEM": "Item", "Types.NAMED_COMPOUND_TAG": "NamedCompound", "WolfVariant.TYPE": "Shape(&WOLF1_21)",
  "item": "Item", "particle": "Particle", ".particleType": "Particle", "particles": "Particles",
};
/** Numbers that a step changes, which only their names say */
const BLOCKS: Record<string, string> = { blockStateType: "BlockState", optionalBlockStateType: "OptionalBlockState" };

/** Versions whose items have a tag. Their types stand in classes of their own, which the protocol to the version fills. */
const TAGGED = ["1_20_3", "1_20_2", "1_20", "1_19_4", "1_19_3", "1_19", "1_18", "1_17", "1_16", "1_14", "1_13_2", "1_13"];

/** Before them everything stood in `Types`, and the types of data in enums */
const OLDER: Record<string, { item: string; entities: string }> = { "1_7": { item: "Packed", entities: "EntityDataTypes1_7_6_10" }, "1_8": { item: "WithData", entities: "EntityDataTypes1_8" }, "1_12": { item: "WithData", entities: "EntityDataTypes1_12" }, "1_9": { item: "WithData", entities: "EntityDataTypes1_9" } };

export const versionNumber = (version: string) => version.split("_").reduce((all, it, index) => all + Number(it) * 1000 ** (3 - index), 0);
/** Which chunks there are since when */
const CHUNKS = [["26_4", "CHUNK_26_4"], ["26_1", "CHUNK_26_1"], ["1_21_5", "CHUNK_1_21_5"], ["1_20_2", "CHUNK_1_20_2"], ["1_18", "CHUNK_1_18"]] as const;

const name = (node: Node) => (node.k === "call" ? node.n! : `${simple(node.o ?? "")}.${node.n}`);

/** Everything about one version, or why it can't be said */
export class Versions {
  readonly known = new Map<string, string>();
  readonly refused = new Map<string, Refused>();

  constructor(private readonly program: Program, private readonly components: Set<string>) {
    const all = program.classes.get(`${API}type.types.version.VersionedTypes`)!;
    for (const version of TAGGED) this.known.set(version, this.tagged(version));
    for (const [version, { item, entities }] of Object.entries(OLDER)) {
      const of = program.classes.get(`${API}minecraft.entitydata.types.${entities}`) ?? program.classes.get(`com.viaversion.viarewind.api.minecraft.entitydata.${entities}`)!;
      const kinds = [...of.fields].filter(([, it]) => it.init?.k === "new" && simple(it.t ?? "") === entities).map(([title, it]) => (title === "OPTIONAL_BLOCK_STATE" ? "OptionalBlockState" : KINDS[name(it.init.args.at(-1))]) ?? refuse(it, `the type ${name(it.init.args.at(-1))} of data of ${entities}`));
      this.known.set(version, `static READERS_${version}: LazyReaders = LazyLock::new(Vec::new);
pub(crate) static TYPES_${version}: VersionTypes = VersionTypes::tagged(&TYPES_${version}, ItemFormat::${item}, ItemFormat::${item}, &READERS_${version}, &[${kinds.map((it) => `Kind::${it}`).join(", ")}], NO_CHUNK)${version === "1_8" ? ".before_1_9()" : version === "1_7" ? ".before_1_8()" : ""};`);
    }
    for (const [title, field] of all.fields) {
      const version = title.slice(1);
      try {
        this.known.set(version, this.version(version, field));
      } catch (error) {
        if (!(error instanceof Refused)) throw error;
        this.refused.set(version, error);
      }
    }
  }

  private tagged(version: string): string {
    const of = this.program.classes.get(`${API}type.types.version.Types${version}`)!;
    const at = of.fields.get("PARTICLE")!;
    // Another version can have made it
    const made = /^Types1_\w+$/.test(simple(at.init?.o ?? "")) ? simple(at.init.o) : of.simple;
    const fills = [...this.program.classes.values()].filter((it) => /^Protocol\d\w*$/.test(it.simple)).flatMap((it) => it.methods).flatMap((it) => (it.node.body ? [...walk(it.node.body)] : []))
      .filter((it) => it.k === "call" && simple(it.o ?? "").endsWith("Fillers") && [...walk(it)].some((one) => simple(one.o ?? "") === made && one.n === "PARTICLE"));
    // The first one has a list of its own, which a protocol fills by numbers
    const since = version === "1_13" ? version : (/^fill(.*)$/.exec(fills[0]?.n ?? "")?.[1] ?? refuse(at, "the particles of a version"));
    const entities = [...of.fields.values()].map((it) => simple(it.t ?? "")).find((it) => it.startsWith("EntityDataTypes")) ?? refuse(at, "the data of entities of a version");
    const chunk = CHUNKS.find(([since]) => versionNumber(version) >= versionNumber(since))?.[1] ?? "NO_CHUNK";
    // An item in a particle is read as it was in the version that the list was made for
    const format = (it: string) => (versionNumber(it) >= versionNumber("1_20_2") ? "Tagged" : versionNumber(it) >= versionNumber("1_13_2") ? "NamedTagged" : "Numbered");
    return `static READERS_${version}: LazyReaders = LazyLock::new(|| readers(&tables::PARTICLES_${version}, PARTICLES_${since}));
pub(crate) static TYPES_${version}: VersionTypes = VersionTypes::tagged(&TYPES_${version}, ItemFormat::${format(version)}, ItemFormat::${format(simple(made).slice(5))}, &READERS_${version}, &[${this.data(`${API}minecraft.entitydata.types.${entities}`, at).map((it) => `Kind::${it}`).join(", ")}], ${chunk});`;
  }

  /** Whose content is said completely */
  files(): string[] {
    return [...this.program.classes.values()].filter((it) => !it.outer && /^(VersionedTypes|StructuredDataKeys\d\w*|EntityDataTypes(1_2[01]|26)\w*)$/.test(it.simple) && !/1_20$/.test(it.simple)).map((it) => it.file).sort();
  }

  code(): string {
    return [...this.known.values()].join("\n\n");
  }

  private version(version: string, field: Node): string {
    const [keys, entities] = (field.init.args as Node[]).map((it) => [...walk(it)].map((one) => one.o ?? one.t ?? "").find((one) => /(StructuredDataKeys|EntityDataTypes)\d/.test(simple(one))) ?? refuse(field, `what ${version} is made of`));
    const hasTemplates = simple(field.init.t ?? "") === "Types26_1";
    const own = this.keys(keys!, hasTemplates, field);
    const protocol = this.filledIn(version, field);
    // Those with items in them come last, as they win over the others of the same name
    const components = [...this.filled(version, field), ...own];
    for (const it of components) if (!this.components.has(it)) refuse(field, `the component ${it}`);
    const particles = this.particles(protocol, field);
    const chunk = CHUNKS.find(([since]) => versionNumber(version) >= versionNumber(since))?.[1] ?? refuse(field, `the chunks of ${version}`);
    return `pub(crate) static COMPONENTS_${version}: LazyComponents = LazyLock::new(|| Components::new(&tables::DATA_COMPONENT_TYPE_${version}, &[${components.map((it) => `&${it}`).join(", ")}]));
static READERS_${version}: LazyReaders = LazyLock::new(|| readers(&tables::PARTICLES_${version}, ${particles}));
pub(crate) static TYPES_${version}: VersionTypes = VersionTypes::new(&TYPES_${version}, ItemFormat::${hasTemplates ? "Template" : "Full"}, &COMPONENTS_${version}, &[${own.map((it) => `&${it}`).join(", ")}], &READERS_${version}, &[${this.data(entities!, field).map((it) => `Kind::${it}`).join(", ")}], ${chunk});`;
  }

  private above(of: string): Class[] {
    const all: Class[] = [];
    for (let it = this.program.classes.get(erased(of)) ?? null; it; it = this.program.above(it)) all.unshift(it);
    return all;
  }

  private keys(keys: string, hasTemplates: boolean, at: Node): string[] {
    return this.above(keys).filter((it) => /\d$/.test(it.simple)).flatMap((it) => [...it.fields.keys()])
      .map((it) => versionKey(this.program, keys, it, hasTemplates) ?? refuse(at, `the component ${it} of ${simple(keys)}`));
  }

  /** The protocol that fills it */
  private filledIn(version: string, at: Node): Class {
    for (const protocol of this.program.classes.values()) {
      if (!/^Protocol\d\w*$/.test(protocol.simple)) continue;
      const types = protocol.methods.find((it) => it.name === "mappedTypes");
      const isMapped = types?.node.body && [...walk(types.node.body)].some((it) => it.n === `V${version}` && simple(it.o ?? "") === "VersionedTypes");
      for (const method of protocol.methods) {
        if (!method.node.body) continue;
        for (const it of walk(method.node.body)) {
          if (it.k !== "call" || it.n !== "fill" || !/^StructuredDataType$/.test(simple(it.o ?? ""))) continue;
          const names = [...walk(it.of)];
          if (names.some((one) => one.n === `V${version}`) || (isMapped && names.some((one) => one.n === "mappedTypes"))) return protocol;
        }
      }
    }
    return refuse(at, `where the components of ${version} are filled in`);
  }

  /**
   * The newest key of each component that is as old as the version: `StructuredDataKey.get`. What the version doesn't have is among them,
   * and is left out where the table with its names is known.
   */
  private filled(version: string, at: Node): string[] {
    const newest = new Map<string, { key: string; since: number }>();
    for (const [key, { init }] of this.program.classes.get(`${API}minecraft.data.StructuredDataKey`)!.fields) {
      if (init?.k !== "call" || init.n !== "register") continue;
      const [identifier, , since] = init.args as Node[];
      if (typeof identifier?.c !== "string") return refuse(at, `the component ${key}`);
      const first = versionNumber(since ? since.n!.slice(1) : "1_20_5");
      const known = newest.get(identifier.c);
      if (first <= versionNumber(version) && !(known && known.since > first)) newest.set(identifier.c, { key, since: first });
    }
    return newest.size > 0 ? [...newest.values()].map((it) => it.key) : refuse(at, "a version without components");
  }

  private particles(protocol: Class, at: Node): string {
    for (const method of protocol.methods) {
      for (const it of method.node.body ? walk(method.node.body) : []) {
        const since = it.k === "call" && simple(it.o ?? "").endsWith("Fillers") ? /^fill(.*)$/.exec(it.n!)?.[1] : undefined;
        if (since) return `PARTICLES_${since}`;
      }
    }
    return refuse(at, "the particles of a version");
  }

  private data(types: string, at: Node): string[] {
    const all: string[] = [];
    for (const of of this.above(types)) {
      const given = [...of.fields].map(([name, it]) => [name, it.init] as const);
      const set = of.methods.filter((it) => it.name === "<init>").flatMap((it) => (it.node.body.all as Node[]).filter((one) => one.k === "do" && one.a.k === "assign").map((one) => [one.a.a.n!, one.a.b] as const));
      for (const [title, it] of [...given, ...set]) {
        if (it?.k !== "call" || it.n !== "add") continue;
        const [id, type] = it.args as [Node, Node];
        const kind = BLOCKS[title] ?? KINDS[name(type)] ?? refuse(at, `the type ${name(type)} of data of ${simple(types)}`);
        all[id.c as number] = kind;
      }
    }
    for (let id = 0; id < all.length; id++) if (!all[id]) refuse(at, `the type ${id} of data of ${simple(types)}`);
    return all;
  }
}
