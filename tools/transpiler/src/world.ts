/** Classes, methods and fields of Via as Rust: which ones there are, what they are called and in which file they stand */

import { type Around, asStatement, Body, isStatement, refuse, Refused, type Value, type World } from "./body.ts";
import { isUsed, API } from "./api.ts";
import { snake, stepModule, string, variable } from "./names.ts";
import { type Class, erased, type Method, type Node, parts, type Program, simple, typeArguments, walk } from "./tree.ts";
import { element, entry, isArray, isSet, type RustType, Types } from "./types.ts";
import { prune, splitChecks } from "./prune.ts";
import { Shared } from "./shared.ts";
import { versionKey, versionNumber } from "./versions.ts";

const VIA = "com.viaversion.viaversion.";
export const WRAPPER = `${VIA}api.protocol.packet.PacketWrapper`;
const USER = `${VIA}api.connection.UserConnection`;
const EVENT = `${VIA}rewriter.entitydata.EntityDataHandlerEvent`;
const PROTOCOL = `${VIA}api.protocol.Protocol`;
const REWRITER = `${VIA}api.rewriter.Rewriter`;
const HANDLER = `${VIA}api.protocol.remapper.PacketHandler`;
const ITEM = `${VIA}api.minecraft.item.Item`;
const COMPONENTS = `${VIA}api.minecraft.data.StructuredDataContainer`;
const TYPE = `${VIA}api.type.Type`;
const KEY = `${VIA}api.minecraft.data.StructuredDataKey`;
const BUFFER = "io.netty.buffer.ByteBuf";
const STORABLES = `${VIA}connection.ProtocolStorablesBase`;

/** What the handwritten parts have, read from their source */
export interface Known {
  /** `ClientboundPackets1_21_9` and its module */
  packets: Map<string, string>;
  /** What is in each of these modules */
  sets: Map<string, { direction: string; state: string; names: Set<string> }>;
  /** `VAR_INT`, whether its value is an `Option`, and how the type is made */
  types: Map<string, { optional: boolean; type: string; value: string }>;
  components: Set<string>;
  componentNames: Map<string, string>;
  /** By `step Class.method/number of parameters`, for a handler with `#` and the name of its packet behind it */
  byHand: Map<string, ByHand>;
  /** Java that isn't complete in what is written by hand, by its path */
  partlyByHand: Set<string>;
  /** Methods that only code by hand asks for */
  needs: { step: string; method: string }[];
  codeByHand: string[];
  /** The settings of all Vias with the values that they have if nobody changes them, by the name in the file */
  settings: Map<string, string>;
  /** The names of the tables in `data::tables` and of the types of versions */
  tables: Set<string>;
  versions: Set<string>;
}

/** A class of Via that is a step between two versions */
export interface Step {
  name: string;
  protocol: Class;
  isBackwards: boolean;
  /** What its package is called */
  java: string;
  /** The versions of its data, before and after */
  versions: [string, string] | null;
  /** The name of its data in `data::tables` */
  table: string | null;
}

/** A function in Rust */
export interface Written {
  method: Method;
  step: Step | null;
  /** The class whose object it is called on, which can be below the one that has it */
  self: Class;
  name: string;
  module: string;
  code: string | null;
  refused: { at: Node; of: Class; shape: string } | null;
  statements: number;
  /** Whether it wants to have the connection */
  context: boolean;
  /** Written by hand, somewhere else */
  byHand?: boolean;
  /** The class of the types whose components it is given */
  keys: string | null;
  /** The functions that it is given. There is one of it for each of them. */
  functions: Map<number, Node>;
  /** The types that it is given, in the same way */
  types: Map<number, Value>;
}

/** A function in Rust that stands for something in Java */
export interface ByHand {
  path: string;
  name: string;
  /** What it was written for, see [Vivianite.content] */
  content: string;
  /** Whether it gives a part of what it is given, see [World.partOf] */
  isPart: boolean;
  /** Which of its parameters can be nothing, the last one first */
  takesNothing: boolean[];
  /** Whether it wants to have the context first, also where Java doesn't know the connection */
  takesContext: boolean;
  /** Whether it only reads the object that it belongs to */
  keepsReceiver: boolean;
  /** Whether it is something small that is copied, and everything else is in the connection */
  isHandle: boolean;
}

/**
 * - `one`: there is only one object of it, so it isn't there in Rust
 * - `stored`: there is one for each connection
 * - `object`: a struct
 */
export type Life = "one" | "stored" | "object" | "enum" | "many";

/** How a parameter of Java is given on */
type Parameter =
  | { how: "wrapper" | "event" }
  /** What the event has too */
  | { how: "data" }
  /** Is the connection, or a part of it that the connection gives */
  | { how: "context"; symbol: string }
  /** The same as another parameter has inside */
  | { how: "inside" }
  /** A method has it only because another one looks the same */
  | { how: "unused" }
  | { how: "symbol"; symbol: string; rust: string }
  /** An entity has it, by whose id it is found */
  | { how: "noted"; rust: string }
  | { how: "function" }
  /** Which component each of its names is stands fast when it is translated */
  | { how: "keys" }
  /** The same for how something is read and written */
  | { how: "type" }
  | { how: "buffer"; isOutput: boolean }
  /** `taken` if it is changed and given back, so whoever calls it doesn't have it any more */
  | { how: "value"; rust: RustType; optional: boolean; change: boolean; taken: boolean };

/** Classes of ViaRewind whose names another one has too */
const REWIND_TOO = new Set(["Vector3d"]);

const STATEMENTS = new Set(["do", "if", "for", "each", "while", "repeat", "return", "yield", "throw", "break", "continue", "switch", "try", "var"]);

export const countStatements = (node: Node | undefined) => {
  if (!node) return 0;
  let count = 0;
  for (const it of walk(node)) if (STATEMENTS.has(it.k) && (it.k !== "var" || it.s === "local_variable")) count++;
  // A lambda without a block is a statement too
  return Math.max(count, 1);
};

/** Whoever uses the library decides about them for each route */
const OUR_SETTINGS = [
  "emulate26_3BiomeZoom", "ignore1_20_5To1_21_4ClickItems",
  "handleInvalidItemCount", "backupNestedItems", "isNoDelayShieldBlocking", "isFix1_13FacePlayer",
  "handlePingsAsInvAcknowledgements", "isReplaceAdventureMode", "isReplaceParticles",
];

/** A rewriter, of which a step has one of each kind. Not all of them have an interface that says so. */
const isRewriterName = (type: string) => /Rewriter(\d[\d_]*)?$/.test(simple(type));

/** Types in crates/vivianite/src/types/effects.rs, or where it says */
const TYPES_BY_HAND: Record<string, [string, string]> = {
  "PotionEffectData.TYPE": ["POTION_EFFECT_DATA", "effects::PotionEffectDataType"],
  "PotionEffect.TYPE": ["POTION_EFFECT", "effects::PotionEffectType"],
  "PotionEffect.ARRAY_TYPE": ["POTION_EFFECTS", "Array<Of<effects::PotionEffectType>>"],
  "ConsumeEffect.TYPE1_21_2": ["CONSUME_EFFECT", "effects::ConsumeEffectType"],
  "FilterableString.TYPE": ["filterable::TITLE", "filterable::FilterableStringType"],
  "FilterableString.ARRAY_TYPE": ["filterable::PAGES", "Array<Of<filterable::FilterableStringType>>"],
  "FilterableComponent.ARRAY_TYPE": ["filterable::TEXT_PAGES", "Array<Of<filterable::FilterableComponentType>>"],
  "ConsumeEffect.ARRAY_TYPE1_21_2": ["CONSUME_EFFECTS", "Array<Of<effects::ConsumeEffectType>>"],
};

export const stepOf = (file: string) => /\/(?:protocols?)\/(v\w+)\//.exec(file)?.[1] ?? null;

/** An item before 1.20.5 that is null is one with nothing in it here. Whoever gives it back leaves it as it is. */
const nothingForNull = (root: Node, name: string) => {
  const isIt = (it: Node) => it.k === "id" && it.n === name;
  for (const it of walk(root)) {
    if (it.k === "return" && isNull(it.a)) it.a = { k: "id", l: it.l, n: name, t: ITEM };
    if (it.k !== "bin" || !/^[!=]=$/.test(it.op) || !isIt(it.a) || !isNull(it.b)) continue;
    const call: Node = { k: "call", l: it.l, t: "boolean", o: ITEM, n: "isNothing", sig: [], args: [], of: it.a };
    const isNot = it.op === "!=";
    for (const key of ["op", "b", ...(isNot ? [] : ["k"])]) delete (it as unknown as Record<string, unknown>)[key];
    Object.assign(it, isNot ? { k: "un", op: "!", a: call } : { ...call, a: undefined });
  }
};

const isNull = (it: Node | undefined) => it?.k === "lit" && it.c === undefined;

export class Vivianite implements World {
  readonly types: Types;
  readonly written = new Map<string, Written>();
  readonly structs = new Map<string, string>();
  readonly statics = new Map<string, { module: string; code: string }>();
  readonly steps = new Map<string, Step>();
  /** Classes whose objects belong to an entity */
  private readonly ofEntities = new Set<string>();
  /** The class that has the only object of this one in a field */
  private readonly holders = new Map<string, { of: Class; field: Node }[]>();
  readonly declared = new WeakMap<Node, Node>();
  private readonly changing = new Map<string, boolean>();
  private readonly registers = new Map<string, boolean>();

  /** What all steps register */
  readonly shared: Shared;

  constructor(readonly program: Program, readonly known: Known) {
    this.types = new Types(program, (name) => this.custom(name));
    this.shared = new Shared(this);
    for (const it of program.classes.values()) {
      for (const method of it.methods) if (method.node.body) {
        prune(method.node, (node) => this.setting(node));
        splitChecks(method.node);
      }
      for (const field of it.fields.values()) if (field.init?.k === "lambda") prune(field.init, (node) => this.setting(node));
    }
    for (const it of program.classes.values()) {
      const step = stepOf(it.file);
      if (step && /^v\d+_\d+(_\d+)?to\d+_\d+(_\d+)?$/.test(step) && this.hasNullItems({ java: step }, "client") && this.hasNullItems({ java: step }, "server") && program.is(it.name, `${VIA}rewriter.ItemRewriter`)) {
        for (const method of it.methods) if (method.node.body && /^handleItemTo(Client|Server)$/.test(method.name)) nothingForNull(method.node.body, method.node.params.at(-1)!.n!);
      }
      if (step && !it.outer && it.node.kind === "class" && /^Protocol\w+$/.test(it.simple) && program.is(it.name, PROTOCOL)) {
        const isBackwards = !it.file.startsWith("ViaVersion/");
        const versions = this.versionsOf(it);
        const name = versions && `V${versions.map((one) => one.replaceAll(".", "_")).join("_TO_")}${it.file.startsWith("ViaRewind/") ? "_REWIND" : ""}`;
        this.steps.set(step, { name: stepModule(step), java: step, protocol: it, isBackwards, versions, table: name && known.tables.has(name) ? name : null });
      }
      for (const node of it.methods.flatMap((one) => (one.node.body ? [...walk(one.node.body)] : []))) {
        if (node.k === "call" && node.n === "get" && simple(node.o ?? "").match(/^(TrackedEntity|StoredEntityData)$/) && node.args[0].of?.o) this.ofEntities.add(erased(node.args[0].of.o));
      }
      if (!program.is(it.name, STORABLES)) continue;
      for (const field of it.fields.values()) {
        const type = program.classes.get(erased(field.t!));
        if (type && stepOf(type.file) && type.node.kind !== "record" && type.node.kind !== "enum") this.holders.set(type.name, [...(this.holders.get(type.name) ?? []), { of: it, field }]);
      }
    }
  }

  /** The versions that the data of a step are for */
  private versionsOf(protocol: Class): [string, string] | null {
    const data = [...protocol.fields.values()].find((it) => it.static && it.init?.k === "new" && this.program.is(it.t!, `${VIA}api.data.MappingData`));
    if (!data) return null;
    const all = [data.init as Node, ...[...this.program.family(data.init.o)].flatMap((it) => it.methods.filter((one) => one.name === "<init>" && one.node.body).flatMap((one) => [...walk(one.node.body)].filter((node) => node.k === "call" && node.n === "super")))];
    for (const it of all) {
      const [from, to] = it.args as Node[];
      if (typeof from?.c === "string" && typeof to?.c === "string") return [from.c, to.c];
    }
    return null;
  }

  // Classes

  /** Whether the packets have texts as tags for a rewriter of texts. One that knows both says it itself: `super(protocol, ReadType.NBT)`. */
  readsTags(rewriter: string, step: Step | null): boolean {
    const all = [...this.program.family(rewriter)];
    const both = all.findIndex((it) => it.simple === "JsonNBTComponentRewriter");
    const isNbt = (node: Node) => [...walk(node)].some((it) => it.n === "NBT" && simple(it.o ?? it.t ?? "").includes("ReadType"));
    if (both === 0 && step) return [...step.protocol.fields.values()].some((it) => it.init?.k === "new" && this.made(it.init) === all[0]!.name && isNbt(it.init));
    if (both === -1) return all.some((it) => it.simple === "NBTComponentRewriter");
    return all.slice(0, both).some((it) => it.methods.some((one) => one.name === "<init>" && one.node.body && [...walk(one.node.body)].some((node) => node.n === "NBT" && simple(node.o ?? node.t ?? "").includes("ReadType"))));
  }

  life(of: Class): Life {
    if (of.node.kind === "enum") return "enum";
    const is = (it: string) => this.program.is(of.name, it);
    if (is(PROTOCOL) || is(REWRITER) || (of.node.kind !== "record" && [...this.program.family(of.name)].some((it) => isRewriterName(it.name))) || is(`${VIA}api.data.MappingData`) || is(HANDLER)) return "one";
    if (this.ofEntities.has(of.name)) return "object";
    // What more than one step keeps doesn't know where it is
    if ((this.holders.get(of.name) ?? []).length > 1 && !is(`${VIA}api.connection.StorableObject`)) return "object";
    if (is(`${VIA}api.connection.StorableObject`) || is(STORABLES) || is(`${VIA}api.data.entity.EntityTracker`) || this.holders.has(of.name)) return "stored";
    if (of.node.kind === "record") return "object";
    if (of.node.kind === "interface" || of.node.abstract) return "many";
    return [...of.fields.values()].some((it) => !it.static) ? "object" : "one";
  }

  moduleOf(of: Class, step: Step | null = null): string {
    while (of.outer) of = of.outer;
    const own = step?.name ?? (stepOf(of.file) ? stepModule(stepOf(of.file)!) : "api");
    return `crate::generated::${own}::${own === "api" && REWIND_TOO.has(of.simple) && of.name.includes(".viarewind.") ? "rewind_" : ""}${snake(of.simple)}`;
  }

  /** `Outer.Inner` becomes `OuterInner` */
  name(of: Class): string {
    return of.simple.replaceAll(".", "");
  }

  private custom(name: string): RustType | null {
    const of = this.program.classes.get(name);
    if (!of) return null;
    const byHand = this.structByHand(of);
    if (byHand) return { kind: byHand.isHandle ? "copy" : "object", rust: `${byHand.path}::${byHand.name}` };
    const life = this.life(of);
    if (life === "one") return { kind: "symbol", rust: "" };
    if (life === "many") return null;
    const rust = `${this.moduleOf(of)}::${this.name(of)}`;
    if (life === "enum") return { kind: "copy", rust };
    if (of.node.kind === "record") {
      const isCopy = [...of.fields.values()].filter((it) => !it.static).every((it) => !it.nullable && (erased(it.t!) !== name) && this.types.of(it.t!)?.kind === "copy");
      return { kind: isCopy ? "copy" : "value", rust };
    }
    return { kind: "object", rust };
  }

  /** How the only object for a connection is found */
  private stored(of: Class, context: string, at: Node, step: Step | null): string {
    if (this.isPutLater(of)) return `${context}.storage::<Option<${this.types.of(of.name)!.rust}>>()?.as_mut().ok_or(NULL)?`;
    const isOfStep = this.program.is(of.name, STORABLES) || this.program.is(of.name, `${VIA}api.data.entity.EntityTracker`);
    const putBy = isOfStep ? null : this.putBy(of);
    const part = isOfStep ? null : this.putPart(of);
    if (part && (!step || step === part.step)) {
      const place = `${this.stored(part.holder, context, at, step)}.${variable(part.field)}`;
      // What one step is made of another one uses, too, which has an object of its own
      return !putBy || putBy === part.step ? place : `(if ${context}.takes_part(${string(simple(putBy.protocol.name))}) { ${this.keptBy(putBy, of, context)} } else { &mut ${place} })`;
    }
    // The step that it was written for has one of its own, whoever else uses the same class
    const home = isOfStep ? this.steps.get(stepOf(of.file) ?? "") : step && putBy && stepOf(of.file) === step.java ? step : putBy;
    if (home) {
      const isTracker = this.program.is(of.name, `${VIA}api.data.entity.EntityTracker`);
      const rust = isTracker ? `${this.moduleOf(of)}::${this.name(of)}` : this.types.of(of.name)!.rust;
      return !step || home === step ? `${context}.storage::<${rust}>()?` : `${context}.storage_of::<${rust}>(${string(simple(home.protocol.name))})?`;
    }
    // A class of another step can be used here, too: then it is another object
    const all = this.holders.get(of.name) ?? [];
    const near = all.filter((it) => step && stepOf(it.of.file) === step.java);
    const holders = near.length > 0 ? near : all;
    if (holders.length > 1) return refuse(at, `${of.simple}, which more than one class keeps`);
    if (holders[0]) {
      const isLater = !holders[0].field.init;
      return `${this.stored(holders[0].of, context, at, step)}.${variable(holders[0].field.n!)}${isLater ? ".as_mut().ok_or(NULL)?" : ""}`;
    }
    return refuse(at, `${of.simple}, which the connection keeps`);
  }

  private keptBy(step: Step, of: Class, context: string): string {
    return `${context}.storage_of::<${this.types.of(of.name)!.rust}>(${string(simple(step.protocol.name))})?`;
  }

  /** When a connection has an object that a step gives it as it begins to take part. What two steps use asks which of them it is. */
  whenKept(value: Value, step: Step | null): string | null {
    const of = this.program.classes.get(erased(value.type));
    if (of && this.isPutLater(of)) return `${value.code}.storage::<Option<${this.types.of(of.name)!.rust}>>()?.is_some()`;
    const by = of ? this.putBy(of) : null;
    if (!of || !by) return null;
    const home = stepOf(of.file);
    return step || !home || home === by.java || this.putPart(of) ? "true" : `${value.code}.takes_part(${string(simple(by.protocol.name))})`;
  }

  /** `connection.put(storables.some())` as a step begins to take part: the same object is in two places */
  private putPart(of: Class): { step: Step; holder: Class; method: string; field: string } | null {
    for (const step of this.steps.values()) {
      const all = step.protocol.methods.filter((it) => it.name === "init" && it.node.body).flatMap((it) => [...walk(it.node.body)]);
      for (const it of all) {
        const given = it.k === "call" && it.n === "put" && it.args.length === 1 ? (it.args[0] as Node) : null;
        if (given?.k !== "call" || erased(given.t!) !== of.name) continue;
        const holder = this.program.classes.get(erased(given.o!));
        const [only, ...others] = (holder?.methods.find((one) => one.name === given.n && one.node.params.length === 0)?.node.body?.all ?? []) as Node[];
        if (holder && only?.k === "return" && others.length === 0 && (only.a.k === "id" || only.a.k === "sel")) return { step, holder, method: given.n!, field: only.a.n! };
      }
    }
    return null;
  }

  isPutBy(type: string, holder: string, method: string): boolean {
    const of = this.program.classes.get(erased(type));
    const part = of ? this.putPart(of) : null;
    return !!part && part.holder.name === erased(holder) && part.method === method;
  }

  /** Whether a step gives it to a connection while that is used, and with values */
  isPutLater(of: Class): boolean {
    const known = this.putLater.get(of);
    if (known !== undefined) return known;
    const all = this.putBy(of) ? [] : [...this.program.classes.values()].filter((it) => stepOf(it.file) !== null && stepOf(it.file) === stepOf(of.file)).flatMap((it) => it.methods);
    const isLater = all.some((it) => it.name !== "init" && it.node.body && [...walk(it.node.body)].some((one) => one.k === "call" && one.n === "put" && one.args.length === 1 && one.args[0].k === "new" && [...of.fields.values()].some((field) => !field.static) && erased(one.args[0].o) === of.name));
    this.putLater.set(of, isLater);
    return isLater;
  }

  private readonly putLater = new Map<Class, boolean>();

  private putBy(of: Class): Step | null {
    for (const step of this.steps.values()) {
      const all = step.protocol.methods.filter((it) => it.name === "init" && it.node.body).flatMap((it) => [...walk(it.node.body)]);
      if (all.some((it) => it.k === "call" && it.n === "put" && it.args.length === 1 && it.args[0].k === "new" && (it.args[0].args as Node[]).every((one) => simple(one.t ?? "") === "UserConnection") && erased(it.args[0].o) === of.name)) return step;
    }
    return null;
  }

  // What methods do with what they are given

  private readonly open: string[] = [];
  private readonly asked = new Set<string>();

  /** Methods can call each other in a circle: then it is asked again until the answer of one is what the others have used */
  private settled(key: string, compute: () => boolean): boolean {
    const known = this.changing.get(key);
    if (known !== undefined) {
      if (this.open.includes(key)) this.asked.add(key);
      return known;
    }
    this.open.push(key);
    this.changing.set(key, false);
    for (;;) {
      const before = new Set(this.changing.keys());
      this.asked.delete(key);
      const result = compute();
      const isSettled = !this.asked.has(key) || result === this.changing.get(key);
      this.changing.set(key, result);
      if (isSettled) break;
      for (const it of [...this.changing.keys()]) if (!before.has(it)) this.changing.delete(it);
    }
    this.open.pop();
    // What an open one is asked for can still change, so this isn't kept
    const result = this.changing.get(key)!;
    if (this.open.some((it) => this.asked.has(it))) this.changing.delete(key);
    return result;
  }

  /** Whether a method changes something in the tags that are in a tag, and not only what the tag itself has */
  mutatesDeeply(method: Method, parameter: number): boolean {
    if (!method.node.body || simple(method.sig[parameter] ?? "") !== "CompoundTag") return true;
    return this.settled(`${method.id}#${parameter} deeply`, () => {
      const body = new Body(this, { of: method.of, step: null, dynamic: method.of.name, self: null, context: null, target: { label: null, used: false, type: method.node.t!, optional: false, inPlace: null } });
      return !!body.prepare(method.node.body, method.node.params)[parameter]!.isDeep;
    });
  }

  mutates(method: Method, parameter: number): boolean {
    // The last one can stand for any number of values
    if (parameter >= method.sig.length) return method.sig.length > 0 && this.mutates(method, method.sig.length - 1);
    return this.settled(`${method.id}#${parameter}`, () => {
      const rust = this.types.of(method.sig[parameter]!);
      if (rust?.kind !== "object" || !method.node.body) return rust?.kind === "object";
      const body = new Body(this, { of: method.of, step: null, dynamic: method.of.name, self: null, context: null, target: { label: null, used: false, type: method.node.t!, optional: false, inPlace: null } });
      const variables = body.prepare(method.node.body, method.node.params);
      // Who changes the components of an item changes the item
      const inside = erased(method.sig[parameter]!) === ITEM ? method.sig.findIndex((it) => erased(it) === COMPONENTS) : -1;
      return variables[parameter]!.mutated || (inside >= 0 && variables[inside]!.mutated);
    });
  }

  changesReceiver(method: Method): boolean {
    if (this.known.byHand.get(`${stepOf(method.of.file) ? stepModule(stepOf(method.of.file)!) : "api"} ${method.of.simple}.${method.name}/${method.sig.length}`)?.keepsReceiver) return false;
    return this.settled(`${method.id}#this`, () => {
    let result = false;
    const isOwn = (node: Node | undefined): boolean => {
      while (node) {
        if (node.k === "id") return node.n === "this" || (node.s === "field" && !node.static);
        node = node.k === "call" || node.k === "sel" ? node.of : node.k === "at" || node.k === "cast" ? node.a : undefined;
      }
      return false;
    };
    for (const node of method.node.body ? walk(method.node.body) : []) {
      if (node.k === "assign" && isOwn(node.a)) result = true;
      if (node.k === "un" && /[+-]{2}/.test(node.op) && isOwn(node.a)) result = true;
      if (node.k !== "call") continue;
      const inner = this.program.method(node.o ?? "", node.n!, node.sig ?? []);
      const api = API[`${simple(node.o ?? "")}.${node.n}/${node.sig?.length}`];
      if ((!node.of || isOwn(node.of)) && !node.static) {
        if (typeof api === "string" ? api.startsWith("*") : inner && !api ? this.changesReceiver(inner) : /^(put|add|set|remove|clear|push|poll|pop)/.test(node.n!)) result = true;
      }
    }
    return result;
    });
  }

  /** The parameter that a method gives back after it has changed it */
  private inPlace(method: Method): string | null {
    if (this.partOf(method) !== null) return null;
    const type = method.node.t!;
    // An array goes in and out as a value
    if (this.types.of(type)?.kind !== "object" || !method.node.body || type.endsWith("[]")) return null;
    // What a function inside gives back is something else
    const own = (node: Node): Node[] => [node, ...parts(node).filter((it) => it.k !== "lambda").flatMap(own)];
    const returned = own(method.node.body).filter((it) => it.k === "return");
    const names = new Set(returned.map((it) => (it.a?.k === "id" ? it.a.n : it.a?.k === "call" ? [...it.a.args].reverse().find((given: Node) => given.k === "id" && given.t === type)?.n : null)));
    const [name] = names;
    if (names.size !== 1 || !name) return null;
    const index = (method.node.params as Node[]).findIndex((it) => it.n === name && it.t === type);
    return index >= 0 && this.mutates(method, index) ? name : null;
  }

  private readonly parts = new Map<Method, number | null>();

  /**
   * Which parameter a tag belongs to that a method gives back, like `getOrCreate(tag, "display")`: whoever changes it changes the other one.
   * The first of them is written by hand, others ask it.
   */
  partOf(method: Method): number | null {
    const known = this.parts.get(method);
    if (known !== undefined) return known;
    this.parts.set(method, null);
    const home = stepOf(method.of.file);
    const compute = (): number | null => {
      if (!home || !method.node.body || simple(method.node.t!) !== "CompoundTag") return null;
      if (this.known.byHand.get(`${stepModule(home)} ${method.of.simple}.${method.name}/${method.sig.length}`)?.isPart) return 0;
      const [only, ...others] = [...walk(method.node.body)].filter((it) => it.k === "return");
      const made = (method.node.body.all as Node[]).find((it) => it.k === "var" && only?.a?.k === "id" && it.n === only.a.n);
      const isAssigned = !!made && [...walk(method.node.body)].some((it) => it.k === "assign" && it.a.k === "id" && it.a.n === made.n);
      const call = (made ? made.init : only?.a) as Node | undefined;
      if (others.length > 0 || isAssigned || call?.k !== "call") return null;
      const inner = this.program.method(call.o ?? "", call.n!, call.sig ?? []);
      const given = inner ? this.partOf(inner) : null;
      const from = given === null ? null : (call.args[given] as Node);
      const index = from?.k === "id" ? (method.node.params as Node[]).findIndex((it) => it.n === from.n) : -1;
      return index < 0 ? null : index;
    };
    const result = compute();
    this.parts.set(method, result);
    return result;
  }

  private inItems: Set<Node> | null = null;

  /** What a rewriter does with its own item: whoever has called it has the same one */
  private own(): Set<Node> {
    return this.inItems ??= new Set([...this.program.classes.values()].flatMap((it) => it.methods).filter((it) => /^handleItemTo(Client|Server)$/.test(it.name) && it.node.body).flatMap((it) => [...walk(it.node.body)]));
  }

  private readonly copying = new Map<Method, boolean>();

  losesChanges(node: Node): boolean {
    const method = node.k === "call" ? this.program.method(node.o ?? "", node.n!, node.sig ?? []) : undefined;
    const isTag = (type: string | undefined): boolean => /\.nbt\.tag\.(Compound|List)?Tag$/.test(erased(type ?? ""));
    if (!method?.node.body || !isTag(method.node.t) || this.inPlace(method) !== null || this.partOf(method) !== null) return false;
    const known = this.copying.get(method);
    if (known !== undefined) return known;
    this.copying.set(method, false);
    const all = [...walk(method.node.body)];
    // What it takes out belongs to nobody else
    if (all.some((it) => it.k === "call" && it.n === "remove" && /\.CompoundTag$/.test(it.o ?? ""))) return false;
    const isPart = (it: Node | undefined, depth: number): boolean => {
      if (!it || depth > 20) return false;
      if (it.k === "id") return (method.node.params as Node[]).some((one) => one.n === it.n && isTag(one.t)) || all.some((one) => one.n === it.n && one.k === "var" && isPart(one.init, depth + 1));
      if (it.k === "cond") return isPart(it.a, depth + 1) || isPart(it.b, depth + 1);
      if (it.k === "cast") return isPart(it.a, depth + 1);
      if (it.k !== "call" || /^(copy|clone|remove\w*)$/.test(it.n!)) return false;
      if (it.of && !it.static) return isPart(it.of, depth + 1);
      return (it.args as Node[]).some((one) => isTag(one.t) && isPart(one, depth + 1));
    };
    const result = all.some((it) => it.k === "return" && isPart(it.a, 0));
    this.copying.set(method, result);
    return result;
  }

  /** `item = handle(user, item)`, where the method changes what it is given and gives the same back */
  givesBack(node: Node): boolean {
    if (node.k !== "assign" || node.op || node.b?.k !== "call") return false;
    // `items[i] = handle(user, items[i])`
    const isElement = node.a.k === "at" && node.a.a.k === "id" && node.a.i.k === "id";
    if (node.a.k !== "id" && !isElement) return false;
    const method = this.program.method(node.b.o ?? "", node.b.n!, node.b.sig ?? []);
    // Those of the shared rewriters are Rust, and nothing gives nothing
    if (this.own().has(node) && node.a.k === "id" && node.a.s === "parameter" && /^handleItemTo(Client|Server)$/.test(node.b.n!) && node.b.args[1]?.k === "id" && node.b.args[1].n === node.a.n) return true;
    const index = (node.b.args as Node[]).findIndex((it) =>
      isElement ? it.k === "at" && it.a.k === "id" && it.a.n === node.a.a.n && it.i.k === "id" && it.i.n === node.a.i.n : it.k === "id" && it.n === node.a.n);
    return !!method && index >= 0 && this.inPlace(method) === method.node.params[index]?.n;
  }

  /** Methods whose result somebody compares with `null`. Not all that give what a map may not have say so with `@Nullable`. */
  private get askedFor(): Set<Method> {
    if (this.compared) return this.compared;
    const compared = (this.compared = new Set<Method>());
    const add = (it: Node | undefined) => {
      const method = it?.k === "call" && !it.nullable ? this.program.method(it.o ?? "", it.n!, it.sig ?? []) : null;
      if (method) compared.add(method);
    };
    for (const of of this.program.classes.values()) for (const { node } of of.methods) {
      if (!node.body) continue;
      const all = [...walk(node.body)];
      for (const it of all) {
        if (it.k !== "bin" || (it.op !== "==" && it.op !== "!=") || isNull(it.a) === isNull(it.b)) continue;
        const one = (isNull(it.a) ? it.b : it.a) as Node;
        if (one.k === "assign") add(one.b);
        add(one);
        if (one.k !== "id" || one.s !== "local_variable") continue;
        for (const from of all) {
          if (from.k === "var" && from.n === one.n) add(from.init);
          if (from.k === "assign" && from.a.k === "id" && from.a.n === one.n) add(from.b);
        }
      }
    }
    return compared;
  }

  private compared: Set<Method> | null = null;

  optionalResult(method: Method): boolean {
    if (method.node.nullable) return true;
    if (!method.node.body) return false;
    const mayBeNothing = (it: Node): boolean => {
      if (it.k !== "call" || /^(int|boolean)$/.test(it.t!)) return false;
      if ((it.n === "get" && /Map$/.test(simple(it.of?.t ?? ""))) || (/^(peek|poll)$/.test(it.n!) && /Queue$/.test(simple(it.of?.t ?? "")))) return true;
      const next = this.program.method(it.o ?? "", it.n!, it.sig ?? []);
      return !!next && next !== method && this.optionalResult(next);
    };
    // Whoever calls it may know only the class above
    const isAsked = () => [...this.program.family(method.of.name)].some((of) => of.methods.some((it) => it.name === method.name && it.sig.length === method.sig.length && this.askedFor.has(it)));
    if (isAsked() && [...walk(method.node.body)].some((it) => it.k === "return" && it.a && mayBeNothing(it.a))) return true;
    // Before 1.14 nothing stands for a type that nobody knows
    const isType = (it: Node) => it.k === "call" && it.n === "findById" && /\.EntityTypes1_1\d\.EntityType$/.test(it.o ?? "");
    // `case "a" -> null`
    const inCase = (it: Node): boolean => (it.k === "block" ? [...walk(it)].some((one) => one.k === "yield" && gives(one.a)) : gives(it.k === "yield" || it.k === "do" ? it.a : it));
    const gives = (it: Node): boolean => isNull(it) || isType(it) || (it.k === "choose" && (it.cases as Node[]).some((one) => one.body && inCase(one.body))) || (it.k === "cond" && (gives(it.a) || gives(it.b))) || (it.k === "call" && (!!it.nullable || isOwn(it)));
    // A tag that another method of the same object gives, or all that it does is to ask another one
    const isOwn = (it: Node): boolean => {
      const isOnly = method.node.body?.all?.length === 1 && !/^(int|boolean|float|double|long|byte|short|void)$/.test(method.node.t ?? "");
      if (it.of || !(isOnly || /^com\.viaversion\.nbt\.tag\.Tag$/.test(method.node.t ?? ""))) return false;
      const next = this.program.method(it.o ?? "", it.n!, it.sig ?? []);
      return !!next && next !== method && this.optionalResult(next);
    };
    return [...walk(method.node.body)].some((it) => it.k === "return" && it.a && gives(it.a));
  }

  private optionalParameter(method: Method, index: number): boolean {
    const it = method.node.params[index] as Node;
    // An item with components is empty instead
    if (/^handleItemTo(Client|Server)$/.test(method.name) && this.program.family(method.of.name).some((one) => /^(Structured)?ItemRewriter$/.test(one.simple))) return false;
    if (it.nullable) return true;
    // Who has written it by hand has seen that somebody gives it nothing
    const step = stepOf(method.of.file);
    if (step && this.known.byHand.get(`${stepModule(step)} ${method.of.simple}.${method.name}/${method.sig.length}`)?.takesNothing[method.sig.length - 1 - index]) return true;
    // A method that catches everything catches also that something isn't there
    const [only, ...others] = (method.node.body?.all ?? []) as Node[];
    if (only?.k === "try" && others.length === 0 && /^java\.lang\.String$|\.nbt\.tag\.\w+$/.test(erased(it.t!))) return true;
    // It becomes a field, see `isOptional`
    if (method.name === "<init>" && method.of.node.kind === "record" && /^com\.viaversion\.nbt\.tag\.(Compound)?Tag$/.test(it.t!)) return true;
    // What a method takes in the place of another one is what the other one says it is
    for (const above of this.program.family(method.of.name)) {
      const other = above === method.of ? null : above.methods.find((one) => one.name === method.name && one.sig.length === method.sig.length && erased(one.sig[index]!) === erased(method.sig[index]!));
      if (other?.node.params[index]?.nullable) return true;
    }
    const isIt = (node: Node) => node.k === "id" && node.n === it.n;
    const uses = method.node.body ? [...walk(method.node.body)] : [];
    // What only goes where nothing is something too
    const accepting = uses.filter((node) => node.k === "call" && (node.n === "processTag" || (node.n === "toComponent" && /\.Tag$/.test(node.sig![0]!))) && isIt(node.args.at(-1)));
    if (accepting.some((node) => node.n === "toComponent") && accepting.length === uses.filter(isIt).length) return true;
    // What is only asked for its type can be nothing, which has none
    if (/^com\.viaversion\.nbt\.tag\.Tag$/.test(it.t!) && method.node.params.length > 1 && uses.some(isIt) && uses.filter(isIt).length === uses.filter((node) => node.k === "is" && isIt(node.a)).length) return true;
    // What only goes on to another method that takes nothing too
    const onwards = /^com\.viaversion\.nbt\.tag\.Tag$/.test(it.t!) && !!method.node.body && !method.node.body.all.some((one: Node) => one.k !== "return");
    if (onwards && uses.filter(isIt).length === 1) {
      const call = uses.find((node) => node.k === "call" && (node.args as Node[]).some(isIt));
      const next = call && (!call.of || call.of.n === "this") ? this.program.method(call.o ?? "", call.n!, call.sig ?? []) : null;
      if (next && next !== method && this.optionalParameter(next, (call!.args as Node[]).findIndex(isIt))) return true;
    }
    // What only becomes the value of a field that can be null can be null itself
    const field = uses.find((node) => node.k === "assign" && !node.op && node.a.k === "sel" && isIt(node.b))?.a.n;
    const isKept = field && uses.filter(isIt).length === 1 ? method.of.fields.get(field) : null;
    if (isKept && !method.sig[index]!.includes("[]") && this.isOptional(method.of, isKept)) return true;
    return !!method.node.body && [...walk(method.node.body)].some((node) => node.k === "bin" && (node.op === "==" || node.op === "!=") && ((isIt(node.a) && isNull(node.b)) || (isIt(node.b) && isNull(node.a))));
  }

  /** Whether a method tells a step what it does with packets */
  private isRegistering(method: Method): boolean {
    const known = this.registers.get(method.id);
    if (known !== undefined) return known;
    this.registers.set(method.id, false);
    const isIt = method.name === "registerPackets" || [...(method.node.body ? walk(method.node.body) : [])].some((it) => {
      if (it.k !== "call") return false;
      if (/^(register|append|replace|cancel)(Client|Server)bound$/.test(it.n!)) return true;
      const inner = this.program.method(it.o ?? "", it.n!, it.sig ?? []);
      return !!inner && this.life(inner.of) === "one" && this.isRegistering(inner);
    });
    this.registers.set(method.id, isIt);
    return isIt;
  }

  private readonly configuring = new Map<string, boolean>();

  configures(method: Method): boolean {
    const known = this.configuring.get(method.id);
    if (known !== undefined) return known;
    this.configuring.set(method.id, false);
    const isIt = !!method.node.body && [...walk(method.node.body)].some((it) => {
      if (it.k !== "call") return false;
      if (/^add(Handler|Entries|EnchantmentEffectRewriter)$/.test(it.n!)) return true;
      const inner = this.program.method(it.o ?? "", it.n!, it.sig ?? []);
      return !!inner && inner.of === method.of && this.configures(inner);
    });
    this.configuring.set(method.id, isIt && method.name !== "registerPackets" && method.name !== "onMappingDataLoaded" && method.name !== "<init>");
    return this.configuring.get(method.id)!;
  }

  private isWayToUser(method: Method, parameter: Node): boolean {
    if (!method.node.body) return false;
    let count = 0;
    let users = 0;
    for (const it of walk(method.node.body)) {
      if (it.k === "id" && it.n === parameter.n && it.s !== "field") count++;
      if (it.k === "call" && it.n === "user" && it.of?.k === "id" && it.of.n === parameter.n) users++;
    }
    return users > 0 && users === count;
  }

  private parameter(method: Method, index: number): Parameter | null {
    const node = method.node.params[index] as Node;
    // What stands for a type of a class can be anything below its bound
    const type = /^[A-Z][A-Z\d]*$/.test(node.t!) ? method.sig[index]! : node.t!;
    const is = (it: string) => this.program.is(type, it);
    // Often a packet is only the way to its connection
    if (is(WRAPPER)) return this.isWayToUser(method, node) ? { how: "context", symbol: "packet" } : { how: "wrapper" };
    if (is(USER)) return { how: "context", symbol: "user" };
    if (is(EVENT)) return { how: "event" };
    if (is(`${VIA}api.minecraft.entitydata.EntityData`) && (method.node.params as Node[]).some((it) => this.program.is(it.t!, EVENT))) return { how: "data" };
    if (is(`${VIA}api.data.entity.EntityTracker`)) return { how: "context", symbol: "tracker" };
    if (is(`${VIA}api.data.entity.TrackedEntity`)) return { how: "symbol", symbol: "tracked", rust: "i32" };
    if (is(PROTOCOL)) return { how: "symbol", symbol: "protocol", rust: "Rules" };
    if (is(`${VIA}api.data.MappingData`)) return { how: "symbol", symbol: "data", rust: "&'static StepData" };
    if (is(`${VIA}api.data.Mappings`) || is(`${VIA}api.data.FullMappings`)) return { how: "symbol", symbol: "mappings", rust: "Option<&'static Mapped>" };
    if (is(`${VIA}api.minecraft.data.StructuredDataKey`)) {
      const value = this.types.of(typeArguments(type)[0] ?? "");
      const has = value && !/<\?>$/.test(type) && value.kind !== "symbol" && !["Compound", "Vec<Item>"].includes(value.rust) && !/^[TVXY]$/.test(value.rust);
      return { how: "symbol", symbol: "component", rust: has ? `(&'static Component, &'static Named<impl Type<Value = ${value.rust}>>)` : "&'static Component" };
    }
    if (is(`${VIA}api.minecraft.data.version.VersionedStructuredDataKeys`)) return { how: "keys" };
    if (is(COMPONENTS) && (method.node.params as Node[]).some((it) => erased(it.t!) === ITEM)) return { how: "inside" };
    const known = this.program.classes.get(erased(type));
    if (known && this.life(known) === "stored") return { how: "context", symbol: "stored" };
    // The connection has it, so whoever is given the connection finds it there
    if (known && this.ofEntities.has(known.name) && (method.sig.some((it) => this.program.is(it, USER) || this.program.is(it, WRAPPER)) || this.known.byHand.get(`${stepOf(method.of.file) ? stepModule(stepOf(method.of.file)!) : "api"} ${method.of.simple}.${method.name}/${method.sig.length}`)?.takesContext)) return { how: "noted", rust: this.types.of(type)!.rust };
    if (/^java\.util\.function\./.test(type)) return { how: "function" };
    if (is(TYPE)) return { how: "type" };
    if (type === BUFFER) return { how: "buffer", isOutput: [...walk(method.node.body ?? method.node)].some((it) => it.k === "call" && /^write/.test(it.n!)) };
    const rust = this.types.of(type);
    // The parts of an item are found in the item
    const isWhole = is(ITEM) && (method.node.params as Node[]).some((it) => this.program.is(erased(it.t!), COMPONENTS));
    if (method.node.body && !isWhole && rust?.kind !== "copy" && ![...walk(method.node.body)].some((it) => it.k === "id" && it.n === node.n)) return { how: "unused" };
    if (!rust || rust.kind === "symbol") return null;
    const change = rust.kind === "object" && this.mutates(method, index);
    return { how: "value", rust, optional: this.optionalParameter(method, index), change, taken: change && this.inPlace(method) === null && this.isReturned(method, index) };
  }

  private readonly returning = new Map<string, boolean>();

  private isReturned(method: Method, index: number): boolean {
    const key = `${method.id}#${index}`;
    const known = this.returning.get(key);
    if (known !== undefined) return known;
    const body = new Body(this, { of: method.of, step: null, dynamic: method.of.name, self: null, context: null, target: { label: null, used: false, type: method.node.t!, optional: false, inPlace: null } });
    const variables = method.node.body ? body.prepare(method.node.body, method.node.params) : [];
    const result = variables.length > 0 && body.isReturned(variables[index]!, method.node.body);
    this.returning.set(key, result);
    return result;
  }

  private needsContext(method: Method): boolean {
    // The event has it
    if (method.sig.some((_, index) => this.parameter(method, index)?.how === "event")) return false;
    if (method.sig.some((_, index) => ["wrapper", "context"].includes(this.parameter(method, index)?.how ?? ""))) return true;
    // Random numbers come from the connection
    const inside = method.node.body ? [...walk(method.node.body)] : [];
    const later = new Set(inside.filter((it) => it.k === "lambda").flatMap((it) => [...walk(it)]));
    if (inside.some((it) => it.k === "call" && !later.has(it) && (simple(it.o ?? "") === "ThreadLocalRandom" || (it.n === "randomUUID" && /^UUID(Util)?$/.test(simple(it.o ?? "")))))) return true;
    return !method.node.static && this.life(method.of) === "stored";
  }

  // Calls

  /** The method that Java runs, by the class that an object really has */
  dispatch(node: Node, dynamic: string): Method | null {
    const method = this.program.method(dynamic, node.n!, node.sig ?? []);
    return method;
  }

  /** The class of the only object that there is, `null` if it is not known */
  dynamic(value: Value, body: Body): string | null {
    if (value.symbol === "this" || value.symbol === "super") return body.around.dynamic;
    return value.symbol === "rewriter" || value.symbol === "protocol" ? value.type : null;
  }

  readonly configured: { step: Step; kind: string; key: string; name: string; code: string; refused: { of: Class; at: Node; shape: string } | null }[] = [];

  beforeAdd(step: Step | null): string | null {
    const own = step && [...this.known.byHand].find(([name]) => name.startsWith(`${step.name} `) && name.endsWith(".addEntity/2"))?.[1];
    return own ? `${own.path}::${own.name}` : null;
  }

  configure(body: Body, node: Node, kind: string, key: string, code: (name: string) => string): Value {
    const step = body.around.step ?? refuse(node, "a rule for an unknown step");
    const name = `${snake(kind.replaceAll(" ", "_"))}_${this.configured.filter((it) => it.step === step && it.kind === kind).length + 1}`;
    const it = { step, kind, key, name, code: "", refused: null as { of: Class; at: Node; shape: string } | null };
    try {
      it.code = code(name);
    } catch (error) {
      if (!(error instanceof Refused)) throw error;
      const of = error.of ?? body.around.of;
      it.refused = { of, at: error.at, shape: error.shape };
      this.handlers.push({ of, at: error.at, shape: error.shape, statements: countStatements(node) });
    }
    this.configured.push(it);
    return { code: "", type: "void", mode: "own" };
  }

  /** A method that only makes a filter of what it is given does that where it is called */
  private filters(body: Body, node: Node, method: Method): Value | null {
    const all = method.node.body?.all as Node[] | undefined;
    if (all?.length !== 1 || all[0]!.k !== "do" || method.sig.length === 0 || this.life(method.of) !== "one") return null;
    let start = all[0]!.a as Node;
    while (start.k === "call" && start.of?.k === "call") start = start.of;
    if (start.k !== "call" || start.n !== "filter" || start.args.length > 0) return null;
    const inner = new Body(this, { ...body.around, of: method.of });
    const given = (node.args as Node[]).map((it) => body.expression(it));
    inner.prepare(method.node.body, method.node.params).forEach((it, index) => inner.parameter(it, given[index]!));
    return { code: inner.statements(all).replace(/;$/, ""), type: "void", mode: "own" };
  }

  /** `setTracker(new Tracker())` of something that the connection keeps: puts the new object into its place */
  private setsKept(body: Body, node: Node, method: Method, receiver: Value | null): Value | null {
    const [param] = method.node.params as Node[];
    const [only] = (method.node.body?.all ?? []) as Node[];
    if (receiver?.symbol !== "stored" || method.node.params.length !== 1 || method.node.body?.all?.length !== 1 || only?.k !== "do" || only.a.k !== "assign" || only.a.op) return null;
    const of = this.program.classes.get(erased(param!.t!));
    if (only.a.b.k !== "id" || only.a.b.n !== param!.n || !of || this.life(of) !== "stored") return null;
    const { place, optional, type } = this.field(body, node, method.of.name, only.a.a.n!, receiver);
    const given = node.args[0] as Node;
    const value = body.expression(given);
    if (!place) return refuse(node, "a place for something that is kept");
    return { code: `${place} = ${optional ? body.optionalOwned(value, given, type) : body.owned(value, given, type)}`, type: "void", mode: "own" };
  }

  /** Whether a tracker never changes such a thing itself, it only keeps it */
  leavesNotes(tracker: string, note: string): boolean {
    const of = this.program.classes.get(erased(tracker));
    return !!of && this.program.is(of.name, `${VIA}api.data.entity.EntityTracker`) && of.methods.every((it) => !it.node.body || [...walk(it.node.body)].every((one) => {
      const method = one.k === "call" && erased(one.o ?? "") === erased(note) ? this.program.method(one.o!, one.n!, one.sig ?? []) : null;
      return !method || !this.changesReceiver(method);
    }));
  }

  /** A method of a tracker that gives back what an entity has: that is the thing itself, and whoever changes it changes it there */
  private givesNote(body: Body, node: Node, method: Method, receiver: Value | null, change: boolean): Value | null {
    const all = method.node.body?.all as Node[] | undefined;
    const last = all?.at(-1);
    if (isStatement(node) || !this.ofEntities.has(erased(node.t!)) || !this.program.is(method.of.name, `${VIA}api.data.entity.EntityTracker`) || last?.k !== "return") return null;
    if ([...walk(method.node.body)].filter((it) => it.k === "return").length > 1) return refuse(node, "a method with more than one way to what an entity has");
    const inner = new Body(this, { ...body.around, of: method.of, dynamic: method.of.name, self: receiver });
    const variables = inner.prepare(method.node.body, method.node.params);
    (method.node.params as Node[]).forEach((it, index) => {
      const value = body.expression(node.args[index]);
      inner.parameter(variables[index]!, { ...value, type: it.t! });
    });
    return inner.within(() => {
      const code = inner.statements(all!, true);
      const value = inner.expression(last.a, true);
      if (value.mode !== "mut") return refuse(node, "a method that gives back something else than what an entity has");
      return { ...value, code: code.trim() === "" ? value.code : `{\n${code}\n${value.code}\n}` };
    });
  }

  call(body: Body, node: Node, method: Method, receiver: Value | null, change = false): Value {
    const filters = this.filters(body, node, method);
    if (filters) return filters;
    const kept = this.setsKept(body, node, method, receiver);
    if (kept) return kept;
    const noted = this.givesNote(body, node, method, receiver, change);
    if (noted) return noted;
    // Who wants the value gets the one that the method has changed
    const changed = isStatement(node) ? null : this.inPlace(method);
    if (changed) {
      const index = (method.node.params as Node[]).findIndex((it) => it.n === changed);
      const given = node.args[index] as Node;
      let value = body.expression(given, true);
      if (value.mode !== "own" && given.k === "id") value = { code: body.taken(given, value.type, false), type: value.type, mode: "own" };
      if (value.mode !== "own") return refuse(node, "a value that is changed where it is and asked for");
      const args = (node.args as Node[]).map((it, at): Node => at === index ? { k: "given", l: it.l, t: it.t!, value: { code: "item", type: value.type, mode: "place" } } : it);
      const inside: Node = { ...node, args };
      asStatement(inside);
      return { code: `{\nlet mut item = ${value.code};\n${this.call(body, inside, method, receiver).code};\nitem\n}`, type: node.t!, mode: "own", optional: value.optional };
    }
    const life = this.life(method.of);
    const all = method.node.body?.all as Node[] | undefined;
    if (all?.length === 1 && all[0]!.k === "return" && method.sig.length === 0 && this.types.of(node.t!)?.kind === "symbol") {
      const inner = new Body(this, { ...body.around, of: method.of, dynamic: receiver ? (this.dynamic(receiver, body) ?? method.of.name) : method.of.name, self: receiver?.symbol === "this" || receiver?.symbol === "super" ? null : receiver });
      inner.prepare(all[0]!.a, []);
      return inner.expression(all[0]!.a);
    }
    const getter = this.known.byHand.has(`${stepOf(method.of.file) ? stepModule(stepOf(method.of.file)!) : "api"} ${method.of.simple}.${method.name}/${method.sig.length}`) ? null : this.getter(method);
    if (getter) {
      const field = method.of.fields.get(getter)!;
      return this.field(body, { ...node, k: "sel", n: getter, t: node.t! }, method.of.name, getter, field.static || !receiver || receiver.mode === "symbol" ? (field.static ? null : receiver) : body.present(receiver, node, false));
    }
    if (!method.node.body && receiver?.function) return body.apply(node);
    if (!method.node.body) return refuse(node, `${method.of.simple}.${method.name}/${method.sig.length}, which others implement`);
    const isInstance = !method.node.static;
    const dynamic = isInstance && life === "one" && receiver ? this.dynamic(receiver, body) : null;
    if (isInstance && !dynamic && this.program.isOverridden(method) && !this.known.byHand.has(`${body.around.step?.name} ${method.of.simple}.${method.name}/${method.sig.length}`)) return refuse(node, `${method.of.simple}.${method.name}/${method.sig.length}, which others have too`);
    // `Protocol1_20_3To1_20_5.MAPPINGS.blockName(id)`: the data say which step it is
    const step = body.around.step ?? (receiver?.symbol === "data" ? (this.steps.get(stepOf(method.of.file) ?? "") ?? null) : null);
    if (isInstance && life === "one" && !step) return refuse(node, `${method.of.simple}.${method.name}/${method.sig.length} of an unknown step`);
    const functions = new Map<number, Node>();
    (method.node.params as Node[]).forEach((_, index) => {
      if (this.parameter(method, index)?.how === "function" && node.args[index]) functions.set(index, body.functionOf(node.args[index]));
    });
    const keys = (method.node.params as Node[]).map((_, index) => {
      if (this.parameter(method, index)?.how !== "keys" || !node.args[index]) return null;
      const value = body.expression(node.args[index]);
      return value.symbol === "keys" ? value.rust! : refuse(node, "the components of an unknown version");
    }).find((it) => it) ?? null;
    const types = new Map<number, Value>();
    (method.node.params as Node[]).forEach((_, index) => {
      if (this.parameter(method, index)?.how !== "type" || !node.args[index]) return;
      const value = body.expression(node.args[index]);
      // Nothing is read or written then
      if (value.type === "null") return void types.set(index, value);
      // It has to mean the same in another function
      if (value.symbol !== "type" || !/^[\w:&().?]+$/.test(value.code)) return void refuse(node.args[index], "a type that isn't known");
      types.set(index, value);
    });
    const bindings: Record<string, string> = {};
    if (functions.size + types.size > 0) {
      (method.node.params as Node[]).forEach((it, index) => { if (node.args[index] && !functions.has(index)) this.types.unify(it.t!, node.args[index].t ?? "", bindings); });
      this.types.unify(method.node.t!, node.t!, bindings);
    }
    const written = this.write(method, isInstance ? (life === "one" ? step : null) : this.stepOfStatic(method), dynamic ?? method.of.name, functions, keys, types, bindings);
    if (written.refused) {
      const error = new Refused(written.refused.at, written.refused.shape);
      error.of = written.refused.of;
      throw error;
    }
    const others: string[] = [];
    const inPlace = this.inPlace(method);
    let wrapper: string | null = node.handled && this.parameter(method, 0)?.how === "wrapper" ? (node.handled as Value).code : null;
    let connection: string | null = null;
    if (receiver?.symbol === "stored" && body.around.step && method.node.body && stepOf(method.of.file) && this.steps.get(stepOf(method.of.file)!) !== body.around.step && this.putBy(method.of) !== body.around.step) {
      const only = method.node.body.all as Node[];
      if (only.length !== 1 || only[0]!.k !== "return" || !["id", "sel"].includes(only[0]!.a.k)) return refuse(node, `${method.of.simple}.${method.name} of another step`);
      return this.field(body, node, method.of.name, only[0]!.a.n!, receiver);
    }
    if (method.node.varargs) return refuse(node, "a call with any number of values");
    const early: string[] = [];
    (method.node.params as Node[]).forEach((it, index) => {
      const argument = node.args?.[index] as Node | undefined;
      if (!argument) {
        if (node.handled && index === 0) return;
        return void refuse(node, "a call with fewer values than parameters");
      }
      // What is written by hand knows the only one there is
      if (written.byHand && this.program.is(it.t!, REWRITER)) return;
      const parameter = this.types.bound(bindings, () => this.parameter(method, index)) ?? refuse(argument, `${simple(it.t!)} as a parameter`);
      switch (parameter.how) {
        case "wrapper": {
          if (wrapper) return void refuse(argument, "more than one packet");
          const value = body.expression(argument);
          if (value.mode === "symbol") return void refuse(argument, "a packet");
          wrapper = value.mode === "mut" ? value.code : `&mut ${value.code}`;
          return;
        }
        case "context": {
          const value = body.expression(argument);
          if (parameter.symbol === "packet" && value.symbol === undefined) return void (connection = body.around.context ?? refuse(argument, "a connection while a step is registered"));
          if (value.mode !== "symbol") return void refuse(argument, "a connection");
          connection = value.code;
          return;
        }
        case "event": return void others.push(body.expression(argument).code);
        case "data": {
          const event = (method.node.params as Node[]).findIndex((one) => this.program.is(one.t!, EVENT));
          if (body.expression(argument).code !== `${body.expression(node.args[event]).code}.data`) return void refuse(argument, "the data of another event");
          return;
        }
        case "inside": {
          const item = (method.node.params as Node[]).findIndex((one) => erased(one.t!) === ITEM);
          const [whole, part] = [body.expression(node.args[item]), body.expression(argument)];
          if (part.code !== `${whole.code}.components`) return void refuse(argument, "the components of another item");
          return;
        }
        case "symbol": {
          const value = body.expression(argument);
          if (parameter.symbol === "protocol" && value.symbol === "this" && this.program.is(argument.t!, PROTOCOL)) return void others.push("RULES");
          if (value.symbol !== parameter.symbol) return void refuse(argument, `${simple(it.t!)} as a parameter`);
          if (parameter.symbol === "tracked") return void others.push(value.code.split("|")[1]!);
          if (parameter.symbol !== "component") return void others.push(value.code);
          const key = value.code.startsWith("*") ? value.code.slice(1) : `&${value.code}`;
          return void others.push(parameter.rust.startsWith("(") ? `(${key}, ${this.field(body, argument, "component", value.code, value).code})` : key);
          return;
        }
        case "noted": {
          const value = body.expression(argument);
          return void others.push(value.entity ?? refuse(argument, "an object of an entity that the entity doesn't have yet"));
        }
        case "unused":
          // What it is given is looked at anyway
          if ([...walk(argument)].some((one) => one.k === "call" || one.k === "new")) refuse(argument, "something that is done for a method that doesn't want it");
          return;
        case "keys":
        case "type":
        case "function": return;
        case "buffer": return void others.push(body.expression(argument).code);
        case "value":
          // An object keeps what it is given
          if (method.name === "<init>" && !["text", "copy"].includes(parameter.rust.kind)) {
            const value = body.expression(argument);
            return void others.push(parameter.optional ? body.optionalOwned(value, argument, it.t!) : body.owned(value, argument, it.t!));
          }
          // Something of an entity is a part of the connection, too
          if (written.context && parameter.rust.kind !== "copy" && !parameter.change && !parameter.taken) {
            const value = body.expression(argument);
            if (/\.(note(_of)?|storage(_of)?)::</.test(value.code)) {
              const name = `given_${others.length}_of_entity`;
              early.push(`let ${name} = ${parameter.optional ? body.optionalOwned(value, argument, it.t!) : body.owned(value, argument, it.t!)};`);
              return void others.push(parameter.optional ? `${name}.as_ref()` : `&${name}`);
            }
          }
          others.push(parameter.taken ? body.taken(argument, it.t!, parameter.optional) : body.argument(argument, it.t!, parameter.optional, parameter.change));
      }
    });
    const given: string[] = [];
    if (this.isRegistering(method)) given.push("registry");
    if (wrapper !== null) given.push(wrapper);
    if (written.context) given.push(connection ?? (receiver?.symbol === "stored" || receiver?.symbol === "tracker" ? receiver.code : null) ?? body.around.context ?? refuse(node, "a connection while a step is registered"));
    if (isInstance && method.name !== "<init>" && (life === "object" || life === "enum")) {
      if (!receiver) return refuse(node, "an object that isn't there");
      given.push(life === "enum" ? body.owned(receiver, node) : this.changesReceiver(method) ? body.changeable(receiver, node) : body.shared(receiver, node));
    }
    given.push(...others);
    // Only one of them can have the packet or the connection at a time
    const first = early;
    for (const name of [wrapper, written.context ? given.find((it) => /context$/.test(it)) : null]) {
      if (!name) continue;
      const at = given.indexOf(name);
      for (let index = 0; index < given.length; index++) if (index !== at && isUsed(given[index]!, name) && given[index] !== name && !given[index]!.startsWith(`${name}.context`)) {
        // What is only a handle is copied out of the connection
        const isHandle = index === given.length - others.length - 1 && isInstance && life === "object" && written.byHand && !this.changesReceiver(method);
        first.push(`let given_${index} = ${isHandle ? `*(${given[index]!})` : given[index]};`);
        given[index] = `${isHandle ? "&" : ""}given_${index}`;
      }
    }
    // A tag is changed there, and something else is read out of it
    for (let at = given.length - others.length; at < given.length; at++) {
      const root = /^&mut \*?(\w+)$/.exec(given[at]!)?.[1];
      if (root) for (let index = given.length - others.length; index < given.length; index++) if (index !== at && !given[index]!.startsWith("&") && isUsed(given[index]!, root)) {
        // What is only a part of a text needs the whole one for as long
        const [, part, whole] = /^(strip_minecraft_namespace)\(&\*(.+)\)$/.exec(given[index]!) ?? [];
        if (part) first.push(`let whole_${index} = ${whole};`);
        first.push(`let given_${index} = ${part ? `${part}(&whole_${index})` : given[index]};`);
        given[index] = `given_${index}`;
      }
    }
    // The object is changed as long as it runs, but what it is given can still ask it
    const root = isInstance && life === "object" && method.name !== "<init>" && this.changesReceiver(method) ? (receiver?.path ? receiver.code.match(/^\(*(\w+(?:\.context)?)(?=\.)/)?.[1] : receiver?.code.match(/^\w+$/)?.[0]) : null;
    if (root) for (let index = given.length - others.length; index < given.length; index++) if (new RegExp(`(^|[^\\w.])${root}\\.`).test(given[index]!)) {
      first.push(`let given_${index} = ${given[index]};`);
      given[index] = `given_${index}`;
    }
    const call = `${written.module}::${written.name}(${given.join(", ")})?`;
    const code = first.length > 0 ? `{\n${first.join("\n")}\n${call}\n}` : call;
    if (simple(node.t!) === "TrackedEntity") {
      const context = connection ?? body.around.context ?? refuse(node, "a connection while a step is registered");
      return { code: "", type: node.t!, mode: "symbol", symbol: "tracked", optional: this.optionalResult(method), made: { code, keep: (name) => `${context}|${name}` } };
    }
    if (this.partOf(method) !== null) return { code, type: node.t!, mode: "mut" };
    return { code, type: inPlace ? "void" : node.t!, mode: "own", optional: !inPlace && this.optionalResult(method) };
  }

  /** The field that a method does nothing with but to give it back */
  private getter(method: Method): string | null {
    const all = method.node.body?.all as Node[] | undefined;
    const it = all?.length === 1 && method.sig.length === 0 && all[0]!.k === "return" ? (all[0]!.a as Node | undefined) : undefined;
    const name = it?.k === "id" && it.s === "field" ? it.n! : it?.k === "sel" && it.s === "field" && it.of.n === "this" ? it.n! : null;
    return name !== null && method.of.fields.has(name) ? name : null;
  }

  // Functions

  write(method: Method, step: Step | null, dynamic: string, functions = new Map<number, Node>(), keys: string | null = null, types = new Map<number, Value>(), bindings: Record<string, string> = {}): Written {
    const isSpecial = !method.node.static && this.life(method.of) === "one";
    const self = isSpecial ? this.program.classes.get(erased(dynamic)) ?? method.of : method.of;
    const given = [...functions.values()].map((it) => this.functionName(it)).concat(keys && keys !== "Types26_1" ? ["whole_items"] : [])
      .concat([...types.values()].map((it) => it.code.toLowerCase().replace(/\W+/g, "_").replace(/^_+|_+$/g, ""))).concat(Object.values(bindings).map((it) => snake(simple(it).split(".").at(-1)!))).join("_and_");
    const key = `${isSpecial ? `${method.id}@${step?.name}@${self.name}` : method.id}${given ? ` with ${given}` : ""}`;
    const known = this.written.get(key);
    if (known) return known;
    // It has the connection for the functions that it is given, whose own needs are known when they were written first
    const needs = [...functions.values()].map((it) => {
      const of = it.k === "ref" && it.static ? this.program.method(it.o ?? "", it.n!, it.sig ?? []) : null;
      return !of?.node.body || !stepOf(of.of.file) || of.sig.some((_, index) => this.parameter(of, index)?.how !== "value") || this.write(of, step, of.of.name).context;
    });
    const meanwhile = this.written.get(key);
    if (meanwhile) return meanwhile;
    const same = method.of.methods.filter((it) => it.name === method.name);
    const number = same.indexOf(method);
    const base = method.name === "<init>" ? "new" : snake(method.name);
    const inner = self.outer ? `${snake(self.simple.split(".").slice(1).join("_"))}_` : "";
    const above = self === method.of ? "" : `_of_${snake(this.name(method.of))}`;
    const it: Written = {
      method, step, self, name: `${inner}${base}${above}${number > 0 ? `_${number + 1}` : ""}${given ? `_with_${given}` : ""}`, module: this.moduleOf(self, isSpecial ? step : null),
      code: null, refused: null, statements: countStatements(method.node.body), context: this.needsContext(method) || needs.includes(true), functions, keys, types,
    };
    this.written.set(key, it);
    const own = this.known.byHand.get(`${step?.name ?? (stepOf(method.of.file) ? stepModule(stepOf(method.of.file)!) : "api")} ${method.of.simple}.${method.name}/${method.sig.length}`);
    if (own) {
      this.usedByHand.set(own, method.node.body);
      return Object.assign(it, { byHand: true, code: "", name: own.name, module: own.path, context: it.context || own.takesContext });
    }
    this.current.push(`${method.name}/${method.sig.length}`);
    try {
      it.code = this.types.bound(bindings, () => (method.name === "<init>" ? this.constructor_(it) : this.translate(it)));
    } catch (error) {
      if (!(error instanceof Refused)) throw error;
      if (process.env.WHERE) console.error(method.of.simple, this.current.join(" > "), error.at.l, error.shape, error.stack?.split("\n").slice(1, 2 + Number(process.env.WHERE)).map((it) => it.trim().split(" ").slice(1, 2)).join(" "));
      it.refused = { at: error.at, of: error.of ?? method.of, shape: error.shape };
    } finally {
      this.current.pop();
    }
    return it;
  }

  private readonly functionNames = new Map<Node, string>();

  /** A name for a function that a method is given */
  private functionName(it: Node): string {
    if (it.k === "ref") return `${snake(simple(it.o ?? "").split(".").at(-1)!)}_${snake(it.n!)}`;
    const known = this.functionNames.get(it) ?? `function_${this.functionNames.size + 1}`;
    this.functionNames.set(it, known);
    return known;
  }

  private translate(written: Written): string {
    const { method, step, self: selfClass, name } = written;
    const { node } = method;
    const life = this.life(method.of);
    if (life === "many" && !node.static) return refuse(node, `a method of ${method.of.simple}, which many classes are`);
    const inPlace = this.inPlace(method);
    const part = this.partOf(method);
    const isRegistering = this.isRegistering(method);
    const parameters: string[] = [];
    const others: string[] = [];
    const known: Value[] = [];
    /** What happens before everything else */
    const first: string[] = [];
    let context: string | null = null;
    let hasWrapper = false;
    const item = (node.params as Node[]).find((it) => erased(it.t!) === ITEM);
    const ofEvent = method.sig.some((_, index) => this.parameter(method, index)?.how === "event");
    (node.params as Node[]).forEach((it, index) => {
      const code = variable(it.n!);
      const type = it.t!;
      const parameter = this.parameter(method, index) ?? refuse(it, `${simple(type)} as a parameter`);
      switch (parameter.how) {
        case "wrapper":
          if (hasWrapper) return void refuse(it, "more than one packet");
          hasWrapper = true;
          context = "context";
          return void known.push({ code: "wrapper", type, mode: "mut" });
        case "context":
          context = ofEvent ? "event.context" : "context";
          return void known.push({ code: context, type, mode: "symbol", symbol: parameter.symbol });
        case "event":
          context = "event.context";
          others.push("event: &mut Event<'_, '_>");
          return void known.push({ code: "event", type, mode: "symbol", symbol: "event" });
        case "data": return void known.push({ code: "event.data", type, mode: "place" });
        case "inside": return void known.push({ code: `${variable(item!.n!)}.components`, type, mode: "place" });
        case "buffer": {
          const name = parameter.isOutput ? "output" : "input";
          others.push(parameter.isOutput ? "output: &mut Vec<u8>" : "input: &mut Input<'_>");
          return void known.push({ code: name, type, mode: "symbol", symbol: "buffer" });
        }
        case "noted":
          others.push(`${code}: i32`);
          return void known.push({ code: `context.note::<${parameter.rust}>(${code})`, type, mode: "mut", optional: true, path: true, entity: code });
        case "unused": return void known.push({ code: "", type, mode: "symbol", symbol: "something that nobody asks for" });
        case "keys": return void known.push({ code: "", type, mode: "symbol", symbol: "keys", rust: written.keys! });
        case "type": return void known.push(written.types.get(index)!);
        case "function": return void known.push({ code: "", type, mode: "symbol", symbol: "function", function: written.functions.get(index)! });
        case "symbol":
          others.push(`${code}: ${parameter.rust}`);
          return void known.push({ code: parameter.symbol === "tracked" ? `context|${code}` : parameter.symbol === "component" ? `*${code}${parameter.rust.startsWith("(") ? ".0" : ""}` : code, type, mode: "symbol", symbol: parameter.symbol });
        case "value": {
          const { rust, optional, change } = parameter;
          if (parameter.taken) {
            others.push(`mut ${code}: ${optional ? `Option<${rust.rust}>` : rust.rust}`);
            return void known.push({ code, type, mode: "place", optional });
          }
          const isAssigned = [...walk(node.body)].some((one) => (one.k === "assign" || one.k === "un") && one.a?.k === "id" && one.a.n === it.n && !this.givesBack(one));
          if (isAssigned && rust.kind === "text") {
            others.push(`${code}: ${optional ? "Option<&str>" : "&str"}`);
            first.push(`let mut ${code} = ${code}${optional ? ".map(String::from)" : ".to_owned()"};`);
            return void known.push({ code, type, mode: "place", optional });
          }
          if (isAssigned && rust.kind !== "copy") return void refuse(it, "a parameter that gets another value");
          const list = /^Vec<(.*)>$/.exec(rust.rust);
          const reference = rust.kind === "copy" ? rust.rust : rust.kind === "text" ? (isRegistering ? "&'static str" : "&str") : `&${part === index ? "'a " : ""}${change ? "mut " : ""}${list && !change ? `[${list[1]}]` : rust.rust}`;
          others.push(`${isAssigned || (optional && change) ? "mut " : ""}${code}: ${optional ? `Option<${reference}>` : reference}`);
          known.push({ code, type, mode: rust.kind === "copy" ? "place" : change ? "mut" : "ref", optional });
        }
      }
    });
    if (isRegistering) parameters.push("registry: &mut Registry");
    if (hasWrapper) parameters.push("wrapper: &mut Wrapper<'_>");
    const place = parameters.length;
    if (written.context) context ??= "context";
    let self: Value | null = null;
    if (!node.static && life === "stored") self = { code: context!, type: method.of.name, mode: "symbol", symbol: "stored" };
    if (!node.static && (life === "object" || life === "enum")) {
      const change = life === "object" && this.changesReceiver(method);
      const type = this.types.of(method.of.name)!.rust;
      parameters.push(life === "enum" ? `this: ${type}` : `this: &${change ? "mut " : ""}${type}`);
      self = { code: "this", type: method.of.name, mode: life === "enum" ? "place" : change ? "mut" : "ref" };
    }
    parameters.push(...others);
    const isNothing = node.t === "void" || inPlace !== null;
    const optional = !isNothing && this.optionalResult(method);
    // An entity is found by its id
    const type = isNothing ? null : simple(node.t!) === "TrackedEntity" ? { kind: "copy" as const, rust: "i32" } : simple(node.t!) === "PacketWrapper" ? { kind: "object" as const, rust: "Wrapper<'static>" } : (this.types.of(node.t!) ?? refuse(node, `the type ${simple(node.t!)}`));
    if (type?.kind === "symbol") return refuse(node, `${simple(node.t!)} as a result`);
    const around: Around = { of: method.of, step, dynamic: selfClass.name, self, context, isRegistering, target: { label: null, used: false, type: node.t!, optional, inPlace, isPart: part !== null } };
    const body = new Body(this, around);
    const variables = body.prepare(node.body, node.params);
    variables.forEach((it, index) => body.parameter(it, known[index]!));
    let code = [...first, body.statements(node.body.all)].join("\n");
    if (isNothing && !/return Ok\(\(\)\);\s*$/.test(code)) code += "\nOk(())";
    // Who asks for it while this is translated has been told that it needs one
    if (written.context) {
      if (!/\bcontext\b/.test(code)) written.context = false;
      else parameters.splice(place, 0, "context: &mut Context<'_>");
    }
    const result = type === null ? "()" : optional ? `Option<${type.rust}>` : type.rust;
    // The names of types that a method has itself stay that
    const generics = ["T", "V", "X", "Y"].filter((it) => new RegExp(`\\b${it}\\b`).test(parameters.join() + result));
    if (part !== null) return `pub(crate) fn ${name}<'a>(${parameters.join(", ")}) -> Result<&'a mut ${result}, Error> {\n${code}\n}`;
    const generic = generics.length > 0 ? `<${generics.map((it) => `${it}: Clone`).join(", ")}>` : "";
    return `pub(crate) fn ${name}${generic}(${parameters.join(", ")}) -> Result<${result}, Error> {\n${code}\n}`;
  }

  readonly usedByHand = new Map<ByHand, Node>();
  /** What else the same function by hand stands for: it has to be the same Java */
  readonly sharedByHand: [ByHand, Node][] = [];
  /** The types of data of entities that a step leaves as they are, and the version that they are of */
  readonly keptTypes = new Map<Step, { ids: string[]; of: string }>();
  /** The methods that are translated right now, the innermost last */
  private readonly current: string[] = [];

  refused(body: Body, node: Node, error: Refused): string {
    const of = error.of ?? body.around.of;
    this.handlers.push({ of, at: error.at, shape: error.shape, statements: countStatements(node) });
    return `${of.file.split("/").at(-1)}:${error.at.l} ${error.shape}`;
  }

  /** The same by its name */
  settingOf(config: string, name: string) {
    const of = [...this.program.classes.values()].find((it) => it.simple === config)!;
    return this.setting({ k: "call", l: 0, n: name, o: of.name, args: [], sig: [] } as unknown as Node);
  }

  /** The value of a setting if it is the same for everybody */
  private setting(node: Node): string | number | boolean | undefined | null {
    if (OUR_SETTINGS.includes(node.n!) || !/^(ViaVersion|ViaBackwards|ViaRewind)Config$/.test(simple(node.o ?? "")) || node.args.length > 0) return null;
    // We keep no log
    if (node.n === "logTextComponentConversionErrors" || node.n === "logOtherConversionWarnings") return false;
    const above = this.program.classes.get(erased(node.o!));
    for (const it of above ? this.program.below(above.name) : []) {
      const gives = it.methods.find((one) => one.name === node.n)?.node.body?.all?.[0]?.a as Node | undefined;
      // Only another platform has it
      if (gives?.k === "lit" && gives.c !== undefined) return gives.c;
      // Nobody starts us with properties of Java
      const isAlsoProperty = gives?.k === "bin" && gives.op === "||" && `${simple(gives.b.o ?? "")}.${gives.b.n}` === "Boolean.getBoolean";
      // `preventCollision && autoTeam`
      if (gives?.k === "bin" && gives.op === "&&") {
        const both = [gives.a, gives.b].map((one: Node) => this.settingIn(it, one.n)?.value);
        return both.every((one) => typeof one === "boolean") ? both.every(Boolean) : null;
      }
      const found = this.settingIn(it, isAlsoProperty ? gives.a.n : gives?.n);
      if (found) return found.value;
    }
    return null;
  }

  /** What a field of the settings has if nobody writes anything else */
  private settingIn(it: Class, field: string | undefined): { value: string | number | boolean | undefined | null } | null {
    const all = it.methods.flatMap((one) => (one.node.body ? [...walk(one.node.body)] : []));
    const given = field && all.find((one) => one.k === "assign" && one.a.n === field && one.b.k === "call" && /^get(Boolean|Int|String|Double|SerializedComponent)$/.test(one.b.n!));
    if (!given) return null;
    const [key, otherwise] = given.b.args as Node[];
    const written = this.known.settings.get(String(key!.c));
    const value = written ?? otherwise?.c;
    if (given.b.n === "getSerializedComponent") return { value: value === undefined || value === "" ? undefined : null };
    if (value === undefined) return { value: null };
    return { value: given.b.n === "getBoolean" ? String(value) === "true" : given.b.n === "getString" ? String(value) : Number(value) };
  }

  hasVersion(name: string): boolean {
    return this.known.versions.has(name);
  }

  /** Whether the new states of blocks are found by hand, by these data if they are named */
  hasOwnStates(step: Step, of?: string): boolean {
    if (of) return this.known.byHand.has(`${step.name} ${of}.getNewBlockStateId/1`);
    return [...this.known.byHand.keys()].some((title) => title.startsWith(`${step.name} `) && title.endsWith(".getNewBlockStateId/1"));
  }

  /** Whether a step has data that change ids */
  hasData(step: Step): boolean {
    for (const it of this.program.family(step.protocol.name)) if (it.methods.some((one) => one.name === "getMappingData" && one.node.body)) return !/\.(AbstractProtocol|Protocol)$/.test(it.name);
    return false;
  }

  // Commands

  /** What stands in a module besides functions of Java */
  readonly extras = new Map<string, { module: string; name: string; code: string; line?: number; file?: string | null }>();

  commands(body: Body, node: Node, of: string): string {
    const step = body.around.step ?? refuse(node, "commands of an unknown step");
    const known = this.program.classes.get(erased(of)) ?? refuse(node, simple(of));
    // The versions themselves have been written by hand
    const own = /^CommandRewriter(1_19_4|26_4)$/.exec(known.simple);
    if (own) return `rewriter::command::COMMANDS_${own[1]}`;
    const key = `${known.name}@${step.name} commands`;
    const module = this.moduleOf(known, step);
    const name = `COMMANDS${known.outer ? `_${snake(known.simple.split(".").slice(1).join("_")).toUpperCase()}` : ""}`;
    if (this.extras.has(key)) return `${module}::${name}`;
    const type = "java.lang.String";
    const text = (code: string): Node => ({ k: "given", l: node.l, t: type, value: { code, type, mode: "ref" } });
    const wrapper: Node = { k: "given", l: node.l, t: WRAPPER, value: { code: "wrapper", type: WRAPPER, mode: "mut" } };
    const receiver: Node = { k: "given", l: node.l, t: known.name, value: { code: "RULES", type: known.name, mode: "symbol", symbol: "rewriter" } };
    const inner = new Body(this, { ...body.around, of: known, dynamic: known.name, context: "context", isRegistering: false });
    const call = (n: string, sig: string[], args: Node[], t = "void") => inner.expression({ k: "call", l: node.l, n, sig, args, o: known.name, t, of: receiver }).code;
    this.extras.set(key, { module, name, code: "" });
    const [argument, renamed, suggestion, quotable] = [
      call("handleArgument", [WRAPPER, type], [wrapper, text("name")]), call("handleArgumentType", [WRAPPER, type], [wrapper, text("name")], type),
      call("handleSuggestionType", [WRAPPER], [wrapper]), call("writeQuotableStringArgument", [WRAPPER], [wrapper]),
    ];
    this.extras.set(key, { module, name, code: `pub(crate) static ${name}: rewriter::command::Commands = rewriter::command::Commands {
argument: |wrapper, context, name| {\n${argument};\nOk(())\n},
renamed: Some(|wrapper, context, name| Ok(Into::<Option<String>>::into(${renamed}))),
suggestion: |wrapper, context| {\n${suggestion};\nOk(())\n},
quotable_string: |_, wrapper, context| {\n${quotable};\nOk(())\n},
};` });
    return `${module}::${name}`;
  }

  /**
   * What a class keeps for each component, given to it by `register(KEY, how)` when it is made. In Rust it is a function for each kind of `how` that
   * finds them by the name of the component: `convert` adds the value of one to a tag, `to_tag` and `from_tag` give one for the other.
   */
  converters(of: Class, step: Step) {
    const constructor = of.methods.find((it) => it.name === "<init>" && it.node.body)!;
    const calls = (constructor.node.body.all as Node[]).flatMap((it) => (it.k === "do" && it.a.k === "call" && /^register(Empty)?$/.test(it.a.n!) ? [it.a as Node] : []));
    const life = this.life(of);
    const module = this.moduleOf(of, life === "one" ? step : null);
    const [NBT, TAG] = ["com.viaversion.nbt.tag.CompoundTag", "com.viaversion.nbt.tag.Tag"];
    const self: Value | null = life === "object" ? { code: "this", type: of.name, mode: "ref" } : null;
    const body = new Body(this, { of, step, dynamic: of.name, self, context: "context", target: { label: null, used: false, type: "void", optional: false, inPlace: null } });
    body.prepare(constructor.node.body, constructor.node.params).forEach((it) => {
      const field = of.fields.get(it.name);
      // The object has what it was given under the same name
      if (field && self && this.types.of(field.t!)?.kind === "copy") body.parameter(it, { code: `this.${variable(it.name)}`, type: field.t!, mode: "place" });
    });
    if (life === "object") this.struct(of, of.node);
    const entries: Node = { k: "given", l: 0, t: COMPONENTS, value: { code: "entries", type: COMPONENTS, mode: "mut" } };
    const start = life === "object" ? `this: &${this.types.of(of.name)!.rust}, ` : "";
    const arms = new Map<string, string[]>();
    const register = (kind: string, name: string, code: string) => arms.set(kind, [...(arms.get(kind) ?? []), `${string(name)} => ${code}`]);
    for (const call of calls) {
      const key = body.expression(call.args[0]!);
      const name = this.known.componentNames.get(key.code) ?? refuse(call, `the component ${key.code}`);
      const type = typeArguments(key.type)[0]!;
      const got = (): string => {
        if (simple(type) === "CompoundTag") return `entries.take_compound(&${key.code})?`;
        return (API["StructuredDataContainer.get/1"] as (body: Body, node: Node, change: boolean) => Value)(body, { k: "call", l: call.l, n: "get", t: type, sig: [], of: entries, args: [call.args[0]!] }, false).code;
      };
      const hows = (call.args as Node[]).slice(1);
      if (hows.length === 0) for (const it of ["to_tag", "from_tag"]) register(it, name, "Err(NULL.into()),");
      hows.forEach((how, index) => {
        const how_ = this.program.classes.get(erased(call.sig![index + 1]!))!.methods.find((it) => !it.node.body)!;
        const kind = how_.node.t === "void" ? "convert" : simple(how_.node.t!) === "Tag" ? "to_tag" : "from_tag";
        const given = (how_.node.params as Node[]).map((it): Value => {
          if (it.t === USER) return { code: "context", type: USER, mode: "symbol", symbol: "user" };
          if (it.t === NBT) return { code: "tag", type: NBT, mode: "mut" };
          return it.t === TAG ? { code: "tag", type: TAG, mode: "ref" } : { code: "value", type, mode: "own" };
        });
        try {
          if (kind === "convert") {
            const own = `${kind}_${snake(key.code)}`;
            const rust = this.types.of(type) ?? refuse(how, `the type ${simple(type)}`);
            const code = body.separate(own, `${start}context: &mut Context<'_>, value: ${type === TAG ? "Option<Tag>" : rust.rust}, tag: &mut Compound`, how, given.map((it) => (it.code === "value" ? { ...it, mode: "place", optional: type === TAG } : it)), "context");
            this.extras.set(`${module}::${own}`, { module, name: own, code: `#[allow(unused_variables)]\n${code}`, line: how.l });
            return register(kind, name, `${module}::${own}(${life === "object" ? "this, " : ""}context, ${got()}${type === TAG ? "" : ".ok_or(NULL)?"}, tag),`);
          }
          // What was taken out for this belongs to nobody else, so the converter may change it
          // A component can be there and have no tag, and what gives back what it gets gives nothing for nothing
          const isSame = how.k === "ref" && this.givesTheSame(this.program.method(how.o ?? "", how.n!, how.sig ?? []));
          const from = (tag: string, mode: Value["mode"]) => body.expression(body.named(how, given.map((it) => (it.code === "value" ? { ...it, mode: "place", optional: type === TAG && !isSame } : it.type === TAG ? { ...it, code: tag, mode } : it))));
          let result: Value;
          try {
            result = from("tag", "ref");
          } catch (error) {
            // The text is replaced by what is read out of it, so nobody sees what a converter does to it
            if (!(error instanceof Refused) || kind !== "from_tag") throw error;
            result = from("tag.clone()", "place");
          }
          if (kind === "to_tag") {
            const tag = body.optionalOwned(result, how, TAG);
            if (!/\bvalue\b/.test(tag)) return register(kind, name, `Ok(${tag}),`);
            if (isSame) return register(kind, name, `{\nlet Some(value) = ${got()} else {\nreturn Ok(None);\n};\nOk(${tag})\n}`);
            if (type === TAG) return register(kind, name, `{\nlet value = ${got()};\nOk(${tag})\n}`);
            return register(kind, name, `{\nlet ${tag.includes("&mut value") ? "mut " : ""}value = ${got()}.ok_or(NULL)?;\nOk(${tag})\n}`);
          }
          const isNullable = type === TAG && !!result.optional;
          const value: Node = { k: "given", l: how.l, t: type, value: { code: "value", type, mode: "own", optional: isNullable } };
          const set = (API["StructuredDataContainer.set/2"] as (body: Body, node: Node, change: boolean) => Value)(body, { k: "call", l: call.l, n: "set", t: "void", sig: [], of: entries, args: [call.args[0]!, value] }, false).code;
          if (result.optional && !isNullable) return register(kind, name, `{\nlet Some(value) = ${body.optionalOwned(result, how, type)} else {\nentries.put_null(&${key.code});\nreturn Ok(());\n};\n${set};\nOk(())\n}`);
          return register(kind, name, `{\nlet value = ${isNullable ? body.optionalOwned(result, how, type) : body.owned(result, how, type)};\n${set};\nOk(())\n}`);
        } catch (error) {
          if (!(error instanceof Refused)) throw error;
          return register(kind, name, `Err(ErrorKind::NotPorted(${string(this.refused(body, how, error))}).into()),`);
        }
      });
    }
    for (const [kind, all] of arms) {
      const more = { convert: "entries: &mut Entries, tag: &mut Compound) -> Result<(), Error>", to_tag: "entries: &mut Entries) -> Result<Option<Tag>, Error>", from_tag: "entries: &mut Entries, tag: &Tag) -> Result<(), Error>" }[kind]!;
      this.extras.set(`${module}::${kind}`, { module, name: kind, file: of.file, code: `/// With what the constructor registers\npub(crate) fn ${kind}(${start}context: &mut Context<'_>, kind: &'static Component, ${more} {\nmatch kind.name {\n${all.join("\n")}\n_ => Err(NULL.into()),\n}\n}` });
    }
  }

  /** Whether a method only gives back what it gets */
  private givesTheSame(method: Method | null | undefined): boolean {
    const [only, ...others] = (method?.node.body?.all ?? []) as Node[];
    if (only?.k !== "return" || others.length > 0 || !only.a) return false;
    const it = only.a.k === "cast" ? only.a.a : only.a;
    if (it.k === "id") return it.n === method!.node.params[0]?.n;
    return it.k === "call" && !it.of && it.args.length === 1 && it.args[0].k === "id" && this.givesTheSame(this.program.method(it.o ?? "", it.n!, it.sig ?? []));
  }

  parsers(body: Body, node: Node, of: string): string {
    const step = body.around.step ?? refuse(node, "commands of an unknown step");
    const known = this.program.classes.get(erased(of))!;
    const key = `${known.name}@${step.name} parsers`;
    const module = this.moduleOf(known, step);
    const name = `parsers${known.outer ? `_${snake(known.simple.split(".").slice(1).join("_"))}` : ""}`;
    if (this.extras.has(key)) return `${module}::${name}`;
    this.extras.set(key, { module, name, code: "" });
    const cases = new Map<string, string>();
    for (const it of this.program.family(known.name)) {
      if (it.node.kind === "interface") continue;
      const method = it.methods.find((one) => one.name === "<init>");
      if (!method) continue;
      const inner = new Body(this, { of: it, step, dynamic: known.name, self: null, context: "context", target: { label: null, used: false, type: "void", optional: false, inPlace: null } });
      inner.prepare(method.node.body, method.node.params);
      const own = new Map<string, string>();
      const constant = (one: Node, given: Map<string, string>): string => {
        if (one.c !== undefined) return String(one.c);
        if (one.k === "id" && given.has(one.n!)) return given.get(one.n!)!;
        if (one.k === "bin" && one.op === "+") return constant(one.a, given) + constant(one.b, given);
        return refuse(one, "the name of an argument");
      };
      const take = (one: Node, given: Map<string, string>): void => {
        if (one.k === "do" && one.a.k === "call" && (one.a.n === "super" || one.a.n === "<init>")) return;
        if (one.k === "do" && one.a.k === "assign" && one.a.a.n === "protocol") return;
        if (one.k === "do" && one.a.k === "call" && one.a.n === "put" && one.a.of?.n === "parserHandlers") {
          const [title, action] = one.a.args as [Node, Node];
          const wrapper: Value = { code: "wrapper", type: WRAPPER, mode: "mut" };
          const receiver = action.k === "ref" && !action.static ? { code: "RULES", type: known.name, mode: "symbol" as const, symbol: "this" } : null;
          const code = action.k === "lambda"
            ? inner.inline(action, [wrapper], false)
            : `${this.call(inner, { ...action, k: "call", t: "void", args: [], handled: wrapper }, this.program.method(action.o ?? "", action.n!, action.sig ?? []) ?? refuse(action, "a handler of an argument"), receiver).code};`;
          return void own.set(constant(title, given), code);
        }
        if (one.k === "each" && one.in.k === "call" && one.in.n === "of") {
          for (const value of one.in.args as Node[]) for (const next of one.body.k === "block" ? one.body.all : [one.body]) take(next, new Map([...given, [one.var.n!, constant(value, given)]]));
          return;
        }
        return refuse(one, "what a class of commands does when it is made");
      };
      for (const one of method.node.body.all as Node[]) take(one, new Map());
      // What a class above says about the same argument doesn't hold any more
      for (const [title, code] of own) if (!cases.has(title)) cases.set(title, code);
    }
    const same = new Map<string, string[]>();
    for (const [title, code] of cases) same.set(code, [...(same.get(code) ?? []), title]);
    const lines = [...same].map(([code, titles]) => `${titles.map(string).join(" | ")} => {\n${code}\n}`);
    this.extras.set(key, { module, name, code: `pub(crate) fn ${name}(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, name: &str) -> Result<(), Error> {\nmatch name {\n${lines.join("\n")}\n_ => {}\n}\nOk(())\n}` });
    return `${module}::${name}`;
  }

  /** Handlers that can't be translated, although what registers them can be */
  readonly handlers: { of: Class; at: Node; shape: string; statements: number }[] = [];

  hasPart(body: Body, part: string): boolean {
    const { of } = body.around;
    return this.known.byHand.has(`${stepOf(of.file) ? stepModule(stepOf(of.file)!) : "api"} ${of.simple}.${this.current.at(-1)}#${part}`);
  }

  partByHand(body: Body, node: Node, part: string): string | null {
    const { of } = body.around;
    const step = stepOf(of.file) ? stepModule(stepOf(of.file)!) : "api";
    const own = this.known.byHand.get(`${step} ${of.simple}.${this.current.at(-1)}#${part}`);
    if (!own) return null;
    this.usedByHand.set(own, node);
    return `${own.path}::${own.name}`;
  }

  /** A field that is filled while a step is registered, if a function by hand has what is in it: `Class.field/0` */
  fieldByHand(of: Class, name: string): string | null {
    const own = this.known.byHand.get(`${stepOf(of.file) ? stepModule(stepOf(of.file)!) : "api"} ${of.simple}.${name}/0`);
    if (!own || !of.fields.has(name) || of.methods.some((it) => it.name === name && it.sig.length === 0)) return null;
    // It stands for all that says what is in it
    this.usedByHand.set(own, { k: "block", l: 0, all: this.filling(of, name) });
    return `${own.path}::${own.name}`;
  }

  /** A value of any class that never changes, for code that is written by hand */
  needStatic(title: string) {
    const [name, field] = title.split(".") as [string, string];
    const [of] = [...this.program.classes.values()].filter((it) => it.simple === name && it.fields.get(field)?.static);
    if (!of) throw new Error(`There is no ${title}`);
    this.static(of, of.fields.get(field)!, of.fields.get(field)!);
  }

  /** The body of `step Class.method/n`, if there is one such method */
  methodOf(title: string): Node | undefined {
    const classes = (step: string | undefined, name: string | undefined) => [...this.program.classes.values()].filter((it) => it.simple === name && stepOf(it.file) && stepModule(stepOf(it.file)!) === step);
    if (!title.includes("/")) {
      const [of, ...others] = classes(...(title.split(" ") as [string, string]));
      return of && others.length === 0 ? { k: "block", l: 0, all: [...of.fields.values()] } : undefined;
    }
    const [, step, name, method, count] = /^(\w+) ([\w.]+)\.(\w+)\/(\d+)$/.exec(title) ?? [];
    const all = classes(step, name)
      .flatMap((it) => it.methods).filter((it) => it.name === method && it.sig.length === Number(count) && it.node.body);
    return all.length === 1 ? (all[0]!.node.body as Node) : undefined;
  }

  /** Whether methods of a class are written by hand */
  isByHand(step: Step | null, of: string): boolean {
    return [...this.known.byHand.keys()].some((it) => it === `${step?.name} ${of}` || it.startsWith(`${step?.name} ${of}.`));
  }

  /** Whether a statement does nothing but fill fields that are written by hand */
  fillsByHand(of: Class, node: Node): boolean {
    const all = [...of.fields.keys()].filter((it) => this.known.byHand.has(`${stepOf(of.file) ? stepModule(stepOf(of.file)!) : "api"} ${of.simple}.${it}/0`));
    const put = node.k === "do" && node.a.k === "call" && node.a.n === "put" && node.a.of?.k === "id" && node.a.of.s === "field" ? of.fields.get(node.a.of.n) : null;
    // They are constants then, see [World.puts]
    if (put && !put.static && !all.includes(put.n!) && this.current.at(-1) === "registerRewrites/0") return this.filled(of, put, node) !== null;
    const name = all.find((it) => this.filling(of, it).includes(node));
    if (name) this.fieldByHand(of, name);
    return name !== undefined;
  }

  private filling(of: Class, name: string): Node[] {
    const has = (node: Node) => [...walk(node)].some((it) => (it.k === "id" || it.k === "sel") && it.n === name && of.fields.has(it.n!) && it.s !== "local_variable" && it.s !== "parameter");
    const fills = of.methods.filter((it) => it.node.body && it.name !== "<init>" && it.name !== "registerPackets" && [...walk(it.node.body)].some((one) =>
      (one.k === "call" && /^put/.test(one.n!) && one.of && has(one.of)) || (one.k === "assign" && has(one.a))));
    const outer = of.methods.filter((it) => it.node.body && (it.name === "<init>" || it.name === "registerPackets"));
    const calls = (node: Node) => [...walk(node)].some((it) => it.k === "call" && fills.some((one) => one.name === it.n));
    return [...outer.flatMap((it) => (it.node.body.all as Node[]).filter((one) => (one.k === "for" || (one.k === "do" && (one.a.k === "call" || one.a.k === "assign"))) && ![...walk(one)].some((part) => part.k === "lambda") && (has(one) || calls(one)))),
      ...fills.map((it) => it.node.body as Node)];
  }

  /** What `register` of the registry wants: a function or a closure */
  handler(body: Body, node: Node, of: Node | string): string {
    // A static method belongs to the step that it stands in
    const home = body.around.step?.name ?? (stepOf(body.around.of.file) ? stepModule(stepOf(body.around.of.file)!) : "");
    const known = (packet: string) => this.known.byHand.get(`${home} ${body.around.of.simple}.${this.current.at(-1)}#${packet}`);
    // The same name can be in two states and in both directions
    const list = typeof of === "string" ? "" : simple(String(of.o ?? of.t ?? ""));
    const packet = typeof of === "string" ? of : of.n ?? "";
    const own = (/Configuration/.test(list) ? known(`CONFIGURATION/${packet}`) : undefined) ?? (/^(Client|Server)bound/.test(list) ? known(`${/^Client/.test(list) ? "CLIENTBOUND" : "SERVERBOUND"}/${packet}`) : undefined) ?? known(packet);
    if (own) {
      const other = this.usedByHand.get(own);
      if (other && other !== node) this.sharedByHand.push([own, other]);
      this.usedByHand.set(own, node);
      return `${own.path}::${own.name}`;
    }
    try {
      if (node.k === "call" && node.n === "defaultSpawnDataHandler" && simple(node.o ?? "") === "EntityRewriter" && this.program.method(body.around.dynamic, node.n, node.sig ?? [])?.of.name === node.o) {
        return `rewriter::entity::default_data_handler(RULES, ${body.copy((node.args as Node[])[0]!)})`;
      }
      return this.handlerOf(body, node);
    } catch (error) {
      if (!(error instanceof Refused)) throw error;
      return `|_, _| Err(ErrorKind::NotPorted(${string(this.refused(body, node, error))}).into())`;
    }
  }

  /** What a rewriter of recipes does with each kind of them: `recipeHandlers.put("smelting", this::handleSmelting)` in what makes it */
  recipes(body: Body, node: Node): string {
    const receiver = node.of ? body.expression(node.of) : body.self(node);
    const dynamic = this.dynamic(receiver, body) ?? erased(node.of?.t ?? "");
    const step = body.around.step ?? refuse(node, "the recipes of an unknown step");
    const family = [...this.program.family(dynamic)].reverse();
    const own = family.findLast((it) => stepOf(it.file) === step.java);
    const module = this.moduleOf(own ?? family.at(-1)!, step);
    const key = `${module}::recipe`;
    if (this.extras.has(key)) return key;
    this.extras.set(key, { module, name: "recipe", code: "" });
    const kinds = new Map<string, string>();
    for (const of of family) for (const it of of.methods.find((one) => one.name === "<init>")?.node.body?.all as Node[] ?? []) {
      const put = it.k === "do" && it.a.k === "call" && it.a.n === "put" && it.a.of?.n === "recipeHandlers" ? (it.a as Node) : null;
      if (!put) continue;
      const inner = new Body(this, { ...body.around, of, dynamic, self: null, context: "context" });
      inner.prepare(put, []);
      const handler = this.handlerOf(inner, put.args[1]);
      const code = handler.startsWith("|") ? handler.replace(/^\|wrapper, context\| /, "") : `${handler}(wrapper, context)`;
      kinds.delete(put.args[0].c);
      kinds.set(put.args[0].c, code);
    }
    const arms = [...Map.groupBy(kinds, ([, code]) => code)].map(([code, all]) => `${all.map(([name]) => string(name)).join(" | ")} => ${code},`);
    this.extras.set(key, { module, name: "recipe", line: 1e6, code: `/// `+"`handleRecipeType`"+`\npub(crate) fn recipe(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, kind: &str) -> Result<(), Error> {\nmatch strip_minecraft_namespace(kind) {\n${arms.join("\n")}\n_ => Ok(()),\n}\n}` });
    return key;
  }

  /** A handler that has a name, as more than one packet has it */
  private sharedHandler(body: Body, lambda: Node, name: string): string {
    if (lambda.k !== "lambda") return this.handlerOf(body, lambda);
    const step = body.around.step ?? refuse(lambda, "a handler of an unknown step");
    const module = this.moduleOf(body.around.of, step);
    const known = this.named.get(lambda);
    if (known) return known;
    for (let number = 2; this.extras.has(`${module}::${name}_packet`); number++) name = `${name.replace(/_\d+$/, "")}_${number}`;
    const code = body.handler(lambda).replace("|wrapper, context| {", `pub(crate) fn ${name}_packet(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {`);
    this.extras.set(`${module}::${name}_packet`, { module, name: `${name}_packet`, code, line: lambda.l });
    this.named.set(lambda, `${module}::${name}_packet`);
    return `${module}::${name}_packet`;
  }

  private readonly named = new Map<Node, string>();

  /** What is in a field of the only object of a class, and what looks at it from there */
  private inField(body: Body, node: Node): { field: Node; inner: Body } | null {
    if ((node.k !== "id" && !(node.k === "sel" && node.static)) || node.s !== "field") return null;
    for (let of: Class | null | undefined = this.program.classes.get(erased(node.o ?? "")) ?? body.around.of; of; of = of.outer) {
      const field = of.fields.get(node.n!);
      if (field) return field.init && (this.life(of) === "one" || node.k === "sel") ? { field, inner: new Body(this, { ...body.around, of, dynamic: of.name }) } : null;
    }
    return null;
  }

  /** `handler(DIMENSION_HANDLER)` */
  fieldHandler(body: Body, node: Node): string | null {
    const found = this.inField(body, node);
    if (found?.field.init.k !== "lambda") return null;
    return this.sharedHandler(found.inner, found.field.init, snake(node.n!));
  }

  /** `map(dimensionTransformer)`: a value that is changed into another one */
  transformer(body: Body, node: Node, read?: Node): string | null {
    const it = this.transforms(body, node, read ? 1 : 2);
    if (!it) return null;
    const [from, to] = [...(read ? [body.expression(read)] : []), ...it.types] as [Value, Value];
    return `{\nlet value = wrapper.read(${from.code})?;\nlet value = ${it.call("wrapper", "value")};\nwrapper.write(${to.code}, value);\n}`;
  }

  /** What it changes a value with, `transform` of its own */
  transforms(body: Body, node: Node, count: number): { types: Value[]; type: string; call: (wrapper: string, value: string) => string } | null {
    const found = this.inField(body, node);
    const init = (node.k === "new" ? node : found?.field.init) as Node | undefined;
    const of = init?.k === "new" && init.body ? this.program.classes.get(init.body.n!) : undefined;
    if (!init || !of || this.program.above(of)?.simple !== "ValueTransformer" || init.args.length !== count) return null;
    const inner = found?.inner ?? body;
    const method = of.methods.find((it) => it.name === "transform" && it.sig[0] === WRAPPER) ?? refuse(node, "a transformer that doesn't transform");
    if ([...walk(method.node.body)].some((it) => it.n === "this" || (it.s === "field" && !it.static && it.n !== "protocol"))) return refuse(node, "a transformer that needs something");
    method.node.static = true;
    const given = (code: string, type: string, mode: "mut" | "own"): Node => ({ k: "given", l: node.l, t: type, value: { code, type, mode } });
    const call = (wrapper: string, value: string) => {
      const it: Node = { k: "call", l: node.l, static: true, o: of.name, n: method.name, sig: method.sig, t: method.node.t!, args: [given(wrapper, WRAPPER, "mut"), given(value, method.sig[1]!, "own")] };
      return inner.owned(this.call(inner, it, method, null), it, method.node.t!);
    };
    return { types: (init.args as Node[]).map((it) => inner.expression(it)), type: method.node.t!, call };
  }

  /** The types that a step knows its entities by */
  entityTable(step: Step | null): string | null {
    const rewriter = step && this.program.method(step.protocol.name, "getEntityRewriter", [])?.node.t;
    const found = rewriter ? this.program.method(erased(rewriter), "typeFromId", ["int"]) : null;
    const name = found?.node.body ? [...walk(found.node.body)].map((it) => /^EntityTypes(\d\w*?)(?:\.EntityType)?$/.exec(simple(it.o ?? ""))?.[1]).find((it) => it !== undefined) : undefined;
    return name ? `ENTITY_TYPES_${name.toUpperCase()}` : null;
  }

  onlyEntities(of: Class): string | null {
    const all = new Set([...walk(of.node)].flatMap((it) => (/^EntityTypes\d/.test(simple(it.o ?? "")) ? [simple(it.o!)] : [])));
    return all.size === 1 ? `ENTITY_TYPES_${[...all][0]!.slice(11).toUpperCase()}` : null;
  }

  /** A static method that gets the protocol belongs to the step of it */
  private stepOfStatic(method: Method): Step | null {
    return method.sig.some((it) => this.program.is(it, PROTOCOL)) ? (this.steps.get(stepOf(method.of.file) ?? "") ?? null) : null;
  }

  /** What a method that does nothing but make a handler gives, and where it stands: `return wrapper -> ...` */
  givenHandler(body: Body, node: Node): [Body, Node] {
    const receiver = node.static ? null : node.of ? body.expression(node.of) : body.self(node);
    const dynamic = (receiver && this.dynamic(receiver, body)) || node.o || "";
    const method = this.program.method(dynamic, node.n!, node.sig ?? []);
    const all = (method?.node.body?.all ?? []) as Node[];
    if (!method || all.length === 0) return refuse(node, `${node.n} as a handler`);
    const inner = new Body(this, { ...body.around, of: method.of, dynamic });
    inner.prepare(method.node.body, method.node.params).forEach((it, index) => {
      const value = body.expression(node.args[index]!);
      if (node.args[index]!.k !== "lit" && node.args[index]!.k !== "lambda" && node.args[index]!.c === undefined && !/^(-?\d+|true|false|entity_type!\(.*\)|&TYPES_\w+\.\w+)$/.test(value.code) && value.symbol !== "type" && !(node.args[index]!.k === "ref" && node.args[index]!.static) && !(node.args[index]!.k === "sel" && this.known.packets.has(simple(node.args[index]!.o ?? "")))) refuse(node, "a handler that is made with a value");
      inner.parameter(it, value);
    });
    // One of two handlers, by something that is known: `if (clearEntitiesOnChange) { return wrapper -> ...`
    const [first, second] = all as [Node, Node | undefined];
    const known = all.length === 2 && first.k === "if" && !first.else && first.if.k === "id" ? inner.expression(first.if).code : null;
    const result = all.length === 1 ? first : known === "true" ? (first.then.k === "block" && first.then.all.length === 1 ? first.then.all[0] : first.then) : known === "false" ? second : null;
    if (result?.k !== "return" || !["lambda", "ref", "call"].includes(result.a?.k)) return refuse(node, `${node.n} as a handler`);
    const given = result.a as Node;
    return given.k === "call" ? this.givenHandler(inner, given) : [inner, given];
  }

  handlerOf(body: Body, node: Node): string {
    if (node.k === "id") return this.sharedHandler(body, body.functionOf(node), snake(node.n!));
    if (node.k === "lambda") return body.handler(node);
    if (node.k === "new" && node.body) {
      const of = this.program.classes.get(node.body.n!)!;
      const method = of.methods.find((it) => it.name === "register");
      if (!method || this.program.above(of)?.simple !== "PacketHandlers") return refuse(node, "a handler of an unknown class");
      // Its own methods don't know anything of it
      for (const it of walk(method.node.body)) if (it.k === "call" && !it.of && !it.o && of.methods.some((one) => one !== method && one.name === it.n)) Object.assign(it, { o: of.name, static: true });
      for (const it of of.methods) if (it !== method && !it.node.static && ![...walk(it.node.body)].some((one) => one.n === "this" || one.s === "field")) it.node.static = true;
      return body.handler({ k: "lambda", l: node.l, params: [], body: method.node.body });
    }
    if (node.k === "sel" && node.static) {
      const own = this.fieldByHand(this.program.classes.get(erased(node.o ?? "")) ?? refuse(node, `${node.n} as a handler`), node.n!);
      return own ?? refuse(node, `${simple(node.o ?? "?")}.${node.n} as a handler`);
    }
    if (node.k === "ref") {
      // `PacketWrapper::cancel`
      const own = API[`${simple(node.o ?? "")}.${node.n}/0`];
      if (node.o === WRAPPER && typeof own === "string" && own.startsWith("*")) {
        const of: Node = { k: "given", l: node.l, t: WRAPPER, value: { code: "wrapper", type: WRAPPER, mode: "mut" } };
        return `|wrapper, _| {\n${body.template(own, { ...node, k: "call", args: [], of }, false).code};\nOk(())\n}`;
      }
      const receiver = node.static ? null : node.of ? body.expression(node.of) : body.self(node);
      const found = receiver && this.dynamic(receiver, body) ? this.dispatch(node, this.dynamic(receiver, body)!) : this.program.method(node.o ?? "", node.n!, node.sig ?? []);
      if (!found) return refuse(node, `${simple(node.o ?? "?")}.${node.n} as a handler`);
      const wrapper: Value = { code: "wrapper", type: WRAPPER, mode: "mut" };
      const context = body.around.context;
      body.around.context = "context";
      try {
        const key = `${found.of.simple}.${found.name}/1`;
        const api = API[key];
        const given: Node = { ...node, k: "call", args: [{ k: "given", l: node.l, t: WRAPPER, value: wrapper }], ...(receiver ? { of: { k: "given", l: node.l, t: receiver.type, value: receiver } } : {}) };
        if (api) return `|wrapper, context| {\n${(typeof api === "string" ? body.template(api, given, false) : api(body, given as any, false)).code};\nOk(())\n}`;
        const { code } = this.call(body, { ...node, k: "call", t: "void", args: [], handled: wrapper }, found, receiver);
        const direct = /^([\w:]+)\(wrapper, context\)\?$/.exec(code);
        return direct ? direct[1]! : `|wrapper, context| {\n${code};\nOk(())\n}`;
      } finally {
        body.around.context = context;
      }
    }
    if (node.k === "call") {
      const known = API[`${simple(node.o ?? "?")}.${node.n}/${(node.sig ?? []).length}`];
      if (known) return body.expression(node).code;
      const receiver = node.static ? null : node.of ? body.expression(node.of) : body.self(node);
      const dynamic = receiver && this.dynamic(receiver, body);
      if (dynamic === undefined) return refuse(node, `${node.n} as a handler`);
      const [inner, given] = this.givenHandler(body, node);
      return this.handlerOf(inner, given);
    }
    return refuse(node, `a handler that is a ${node.k}`);
  }

  construct(body: Body, node: Node): Value {
    const name = node.body?.n ?? erased(node.o || node.t!);
    const title = `new ${simple(node.t!)}/${node.sig?.length}`;
    const of = this.program.classes.get(name) ?? refuse(node, title);
    const type = this.types.of(of.name) ?? refuse(node, `the type ${of.simple}`);
    if (this.life(of) === "one") return { code: "RULES", type: of.name, mode: "symbol", symbol: "rewriter" };
    if (node.body) return refuse(node, `a class without a name below ${simple(of.node.super ?? "?")}`);
    if (type.kind === "symbol") return refuse(node, title);
    const own = of.methods.find((it) => it.name === "<init>" && it.sig.join() === node.sig!.join());
    this.struct(of, node);
    if (of.node.kind === "record" && !own) {
      const fields = [...of.fields.values()].filter((it) => !it.static);
      const values = fields.map((it, index) => {
        const argument = node.args[index] as Node;
        const value = body.expression(argument);
        // One that has another of its kind
        if (it.t === of.name && this.isOptional(of, it)) return `${variable(it.n!)}: ${body.optionalOwned(value, argument, it.t!)}.map(Box::new)`;
        return `${variable(it.n!)}: ${this.isOptional(of, it) ? body.optionalOwned(value, argument, it.t!) : body.owned(value, argument, it.t!)}`;
      });
      return { code: `${type.rust} { ${values.join(", ")} }`, type: node.t!, mode: "own" };
    }
    if (!own) return node.args.length === 0 ? { code: `${type.rust}::default()`, type: node.t!, mode: "own" } : refuse(node, title);
    return { ...this.call(body, { ...node, k: "call", t: of.name }, own, null), mode: "own", optional: false };
  }

  /** `new`: gives each field a value, one after the other, and then puts them together */
  private constructor_(it: Written): string {
    const { method, name } = it;
    const { of, node } = method;
    const others: string[] = [];
    const known: Value[] = [];
    let context: string | null = null;
    (node.params as Node[]).forEach((one, index) => {
      const parameter = this.parameter(method, index) ?? refuse(one, `${simple(one.t!)} as a parameter`);
      const code = variable(one.n!);
      if (parameter.how === "context") {
        context = "context";
        return void known.push({ code: "context", type: one.t!, mode: "symbol", symbol: parameter.symbol });
      }
      if (parameter.how === "wrapper") {
        others.unshift("wrapper: &mut Wrapper<'_>");
        return void known.push({ code: "wrapper", type: one.t!, mode: "mut" });
      }
      if (parameter.how !== "value") return void refuse(one, `${simple(one.t!)} for a constructor`);
      // What it is given stays in the object
      const { rust, optional } = parameter;
      const reference = rust.kind === "text" ? "&str" : rust.rust;
      others.push(`${code}: ${optional ? `Option<${reference}>` : reference}`);
      known.push({ code, type: one.t!, mode: rust.kind === "text" ? "ref" : "place", optional });
    });
    this.struct(of, node);
    const type = this.types.of(of.name)!.rust;
    const self: Value = { code: "", type: of.name, mode: "symbol", symbol: "new" };
    const body = new Body(this, { of, step: null, dynamic: of.name, self, context, target: { label: null, used: false, type: "void", optional: false, inPlace: null } });
    const isRegister = (one: Node) => one.k === "do" && one.a.k === "call" && /^register(Empty)?$/.test(one.a.n!) && /StructuredDataKey</.test(one.a.args[0]?.t ?? "");
    const hasTable = (node.body.all as Node[]).some(isRegister);
    // What it registers for components becomes functions, so nothing has to be kept
    const fields = [...of.fields.values()].filter((one) => !one.static && !(hasTable && one.t!.startsWith(`java.util.Map<${KEY}`)));
    const variables = body.prepare(node.body, node.params);
    variables.forEach((one, index) => body.parameter(one, { ...known[index]!, of: one }));
    const lines = fields.map((field) => {
      const rust = this.types.of(field.t!) ?? refuse(field, `the type ${simple(field.t!)}`);
      const optional = this.isOptional(of, field);
      const full = optional ? `Option<${rust.rust}>` : rust.rust;
      const start = this.first(of, field) ?? (field.final ? null : "Default::default()");
      return `let ${field.final ? "?" : "mut "}this_${snake(field.n!)}: ${full}${start === null ? "" : ` = ${start}`};`;
    });
    const all = (node.body.all as Node[]).filter((one) => !isRegister(one));
    if (all.length === 1 && all[0]!.k === "do" && all[0]!.a.k === "call" && all[0]!.a.n === "this") {
      const call = all[0]!.a as Node;
      const { code } = this.construct(body, { k: "new", l: call.l, o: of.name, t: of.name, sig: call.sig, args: call.args });
      return `pub(crate) fn ${name}(${others.join(", ")}) -> Result<${type}, Error> {\nOk(${code})\n}`;
    }
    const isAbove = (one: Node | undefined) => one?.k === "do" && one.a.k === "call" && (one.a.n === "super" || one.a.n === "<init>");
    if (isAbove(all[0]) && all[0]!.a.args.length > 0) refuse(all[0]!, "a constructor that calls another one");
    const code = body.statements(isAbove(all[0]) ? all.slice(1) : all);
    if (/return /.test(code)) refuse(node, "a constructor that returns");
    // One that is only filled here
    fields.forEach((field, index) => {
      const isFilled = new RegExp(`\\bthis_${snake(field.n!)}\\.(push|put|insert|add|extend)\\b`).test(code);
      lines[index] = lines[index]!.replace(/^let \?/, isFilled ? "let mut " : "let ");
    });
    if (!/\bcontext\b/.test(code)) it.context = false;
    const parameters = [...(context && it.context ? ["context: &mut Context<'_>"] : []), ...others];
    return `pub(crate) fn ${name}(${parameters.join(", ")}) -> Result<${type}, Error> {\n${lines.join("\n")}\n${code}\nOk(${type} { ${fields.map((field) => `${variable(field.n!)}: this_${snake(field.n!)}`).join(", ")} })\n}`;
  }

  /** The value that stands behind a field in its class */
  private first(of: Class, field: Node, init: Node | undefined = field.init): string | null {
    const own = this.program.classes.get(erased(field.t!));
    // What is by hand starts as it is by itself
    if (own && this.structByHand(own)) return null;
    if (!init) return null;
    const body = new Body(this, { of, step: null, dynamic: of.name, self: null, context: null, target: { label: null, used: false, type: "void", optional: false, inPlace: null } });
    body.prepare(init, []);
    const value = body.expression(init);
    return this.isOptional(of, field) ? body.optionalOwned(value, init, field.t!) : body.owned(value, init, field.t!);
  }

  /** What a constructor without parameters puts into the fields, also with methods of the class: `this.reset()`. The first statement that does something else is refused. */
  private madeWith(of: Class, constructor: Method): Map<string, Node> {
    const values = new Map<string, Node>();
    const run = (method: Method, depth: number) => {
      for (const it of (method.node.body?.all ?? []) as Node[]) {
        const what = it.k === "do" ? (it.a as Node) : it;
        const isOwn = !what.of || (what.of as Node).n === "this";
        if (what.k === "call" && ["super", "<init>"].includes(what.n!)) continue;
        const field = what.k === "assign" && (what.op ?? "=") === "=" ? of.fields.get(what.a.n as string) : undefined;
        if (field && !field.static && (what.a.k === "id" ? what.a.s === "field" : what.a.k === "sel" && what.a.of.n === "this") && ![...walk(what.b)].some((one) => one.k === "id" && one.s !== "class" && !(one.s === "field" && of.fields.get(one.n!)?.static))) {
          values.set(what.a.n as string, what.b);
          continue;
        }
        const next = what.k === "call" && isOwn && what.args.length === 0 && what.o === of.name ? this.program.method(of.name, what.n!, []) : null;
        if (!next || depth > 4) return refuse(it, `what a ${of.simple} does when it is made`);
        run(next, depth + 1);
      }
    };
    run(constructor, 0);
    return values;
  }

  /** Whether `==` says the same as the `equals` that the compiler makes, which isn't so for numbers with a point */
  isEasyToCompare(of: Class): boolean {
    const isOwn = of.methods.some((it) => it.name === "equals" && it.node.body);
    return of.node.kind === "record" && !isOwn && [...of.fields.values()].every((it) => it.static || /^(int|long|short|byte|char|boolean|java\.lang\.String)$/.test(it.t!));
  }

  isOptional(of: Class, field: Node): boolean {
    if (field.nullable) return true;
    if (of.node.kind === "record" && isArray(field.t!) && this.isMadeWithout(of, field)) return true;
    // Records are made of what was read, and a tag may be the one that is none. Java only notices when somebody uses it.
    if (of.node.kind === "record" && !field.static && /^com\.viaversion\.nbt\.tag\.(Compound)?Tag$/.test(field.t!)) return true;
    // An empty item is null until 1.20.3
    if (of.node.kind === "record" && !field.static && field.t === ITEM && stepOf(of.file) && this.hasNullItems({ java: stepOf(of.file)! }, "client")) return true;
    const kind = this.types.of(field.t!)?.kind;
    if (kind === "copy" && !field.static && /[.]/.test(field.t!) && this.isEmptied(of, field.n!)) return true;
    // It is null until somebody gives it a value
    return of.node.kind !== "record" && !field.static && !field.init && !field.final && !/^(int|long|short|byte|char|float|double|boolean)$/.test(field.t!);
  }

  private readonly madeWithout = new Map<Node, boolean>();

  /** Whether the step of a record gives it a `null` for this */
  private isMadeWithout(of: Class, field: Node): boolean {
    const known = this.madeWithout.get(field);
    if (known !== undefined) return known;
    const index = [...of.fields.values()].filter((it) => !it.static).indexOf(field);
    const all = [...this.program.classes.values()].filter((it) => stepOf(it.file) === stepOf(of.file)).flatMap((it) => it.methods);
    const is = all.some((it) => it.node.body && [...walk(it.node.body)].some((one) => one.k === "new" && erased(one.o ?? "") === of.name && isNull(one.args[index])));
    this.madeWithout.set(field, is);
    return is;
  }

  /** Whether a class takes the value of one of its fields away again */
  private isEmptied(of: Class, name: string): boolean {
    return of.methods.some((it) => it.node.body && [...walk(it.node.body)].some((one) => one.k === "assign" && one.a.n === name && isNull(one.b)));
  }

  /** What stands for a class whose objects are kept in another way: `// Instead of: Class #hash`, for all of its fields */
  private structByHand(of: Class): ByHand | undefined {
    return this.known.byHand.get(`${stepOf(of.file) ? stepModule(stepOf(of.file)!) : "api"} ${of.simple}`);
  }

  struct(of: Class, at: Node) {
    if (this.structs.has(of.name)) return;
    const byHand = this.structByHand(of);
    if (byHand) {
      this.usedByHand.set(byHand, { k: "block", l: 0, all: [...of.fields.values()] });
      return;
    }
    if (of.node.kind === "enum") {
      const constants = [...of.fields.values()].filter((it) => it.s === "enum_constant").map((it) => `${it.n},`);
      this.structs.set(of.name, `#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n#[allow(non_camel_case_types, clippy::upper_case_acronyms)]\npub(crate) enum ${this.name(of)} {\n${constants.join("\n")}\n}`);
      return;
    }
    this.structs.set(of.name, "");
    const above = this.program.above(of);
    if (above && !of.isFlat && this.life(above) !== "stored" && !["ProtocolStorablesBase", "EntityTrackerBase"].includes(above.simple)) {
      this.structs.delete(of.name);
      refuse(at, `${of.simple}, which is more than its own class`);
    }
    const names: string[] = [];
    const defaults: string[] = [];
    const isRecord = of.node.kind === "record";
    const constructors = of.methods.filter((it) => it.name === "<init>");
    const hasDefault = !isRecord && (constructors.length === 0 || constructors.some((it) => it.sig.length === 0) || (this.program.is(of.name, `${VIA}api.connection.StoredObject`) && constructors.every((it) => it.node.body?.all.length === 1)) || (this.program.is(of.name, `${VIA}api.data.entity.EntityTracker`) && constructors.every((it) => it.node.body?.all.length === 1)));
    const plain = hasDefault && this.life(of) === "stored" ? constructors.find((it) => it.sig.length === 0 && it.node.body) : undefined;
    const settled = plain ? this.madeWith(of, plain) : new Map<string, Node>();
    const all = [...of.fields.values()].filter((it) => !it.static);
    // The types of fields are structs too. `false` if there is none for one of them.
    const isThere = (type: string) => (type.match(/[\w.]+/g) ?? []).every((one) => {
      const inner = this.program.classes.get(one);
      if (!inner || !this.types.of(one)?.rust.startsWith("crate::generated")) return true;
      try {
        this.struct(inner, at);
        return true;
      } catch (error) {
        if (!(error instanceof Refused)) throw error;
        return false;
      }
    });
    try {
      for (const it of all) {
        const type = isThere(it.t!) ? this.types.of(it.t!) : null;
        const name = variable(it.n!);
        if (!type || type.kind === "symbol") {
          // Whoever asks for it is refused
          if (isRecord) return refuse(at, `the type ${simple(it.t!)}`);
          names.push(`// ${name}: ${simple(it.t!)}`);
          continue;
        }
        const optional = this.isOptional(of, it);
        names.push(`pub(crate) ${name}: ${optional ? `Option<${type.rust}>` : type.rust},`);
        if (!hasDefault) continue;
        const init = settled.get(it.n!) ?? it.init;
        // The parts of a tracker have little to do with each other, so some of them can be written by hand
        const code = init && this.program.is(of.name, `${VIA}api.data.entity.EntityTracker`) ? this.attempted(() => this.first(of, it, init) ?? "Default::default()") : (this.first(of, it, init) ?? "Default::default()");
        if (code === null) {
          names.pop();
          names.push(`// ${name}: ${simple(it.t!)}`);
          continue;
        }
        if (code.includes("?")) refuse(it, "a first value that can fail");
        defaults.push(`${name}: ${code},`);
      }
    } catch (error) {
      this.structs.delete(of.name);
      throw error;
    }
    const derived = isRecord ? (this.types.of(of.name)?.kind === "copy" ? "Debug, Clone, Copy, PartialEq" : this.isEasyToCompare(of) ? "Debug, Clone, PartialEq" : "Debug, Clone") : "Debug, Clone";
    // A packet can neither be shown nor copied
    const holdsPackets = names.some((it) => it.includes("Wrapper<"));
    const title = this.name(of);
    const code = `${holdsPackets ? "" : `#[derive(${derived})]\n`}pub(crate) struct ${title} {\n${names.join("\n")}\n}`;
    this.structs.set(of.name, !hasDefault ? code : `${code}\n\nimpl Default for ${title} {\nfn default() -> Self {\nSelf {\n${defaults.join("\n")}\n}\n}\n}`);
  }

  // Fields

  field(body: Body, node: Node, owner: string, name: string, receiver: Value | null): Value {
    const own = (code: string): Value => ({ code, type: node.t!, mode: "own" });
    if (owner === "component" && /^\*\w+\.0$/.test(name)) return { code: name.slice(1, -1) + "1", type: node.t!, mode: "symbol", symbol: "type" };
    if (owner === "component") return this.componentType(body, node, name);
    const title = simple(owner);
    const packets = this.known.packets.get(title);
    if (packets) {
      // Old names of a packet are fields with the constant of the new one
      const other = this.program.classes.get(erased(owner))?.fields.get(name);
      return own(`packets::${packets}::${other && other.s !== "enum_constant" && other.init?.k === "id" ? other.init.n : name}`);
    }
    // What ViaRewind has for clients before 1.8
    const packed = ({ "RewindTypes.COMPRESSED_NBT": "COMPRESSED_NBT", "RewindTypes.COMPRESSED_NBT_ITEM": "COMPRESSED_NBT_ITEM", "RewindTypes.COMPRESSED_NBT_ITEM_ARRAY": "COMPRESSED_NBT_ITEM_ARRAY",
      "RewindTypes.ENTITY_DATA_LIST1_7": "TYPES_1_7.entity_data", "ChunkType1_7_6.TYPE": "crate::chunk::old::PACKED_CHUNK", "BulkChunkType1_7_6.TYPE": "crate::chunk::old::PACKED_CHUNKS" } as Record<string, string>)[`${title}.${name}`];
    if (packed) return { code: `&${packed}`, type: node.t!, mode: "symbol", symbol: "type", optional: /NBT(_ITEM)?$/.test(name) };
    if (title === "Types" || title === "RewindTypes") {
      const type = this.known.types.get(name);
      if (!type) {
        if (/^ITEM1_(8|13(_2)?)_SHORT_ARRAY$/.test(name)) return { code: `&${name}`, type: node.t!, mode: "symbol", symbol: "type" };
        const arrays = { ITEM1_20_2_ARRAY: "1_20_3", ITEM1_13_2_ARRAY: "1_20", ITEM1_13_ARRAY: "1_13", ITEM1_8_ARRAY: "1_12", }[name];
        if (arrays) return { code: `&TYPES_${arrays}.items`, type: node.t!, mode: "symbol", symbol: "type" };
        const list = /^ENTITY_DATA_LIST(1_8|1_9|1_12)$/.exec(name)?.[1];
        if (list) return { code: `&TYPES_${list}.entity_data`, type: node.t!, mode: "symbol", symbol: "type" };
        if (/^ITEM1_(20_2|13_2|13|8)$/.test(name)) return { code: `&OPTIONAL_${name}`, type: node.t!, mode: "symbol", symbol: "type", optional: true };
        const of = this.program.classes.get(erased(owner))!;
        const field = of.fields.get(name);
        return field?.init?.k === "new" ? this.typeField(of, field, node) : refuse(node, `Types.${name}`);
      }
      return { code: name, type: node.t!, mode: "symbol", symbol: "type", optional: type.optional, rust: `&'static Named<${type.type}>` };
    }
    if (title === "Unit") return own("()");
    // Numbers, whose names are only for people
    if (title === "EnumTypes") return { code: "VAR_INT", type: "com.viaversion.viaversion.api.type.Type<java.lang.Integer>", mode: "symbol", symbol: "type", rust: "&'static Named<VarInt>" };
    if (title === "StructuredDataKey" && /StructuredDataKeys/.test(simple(node.t ?? ""))) return { code: "", type: node.t!, mode: "symbol", symbol: "keys", rust: "Types1_20_5" };
    if (title === "StructuredDataKey") {
      return this.known.components.has(name) ? { code: name, type: node.t!, mode: "symbol", symbol: "component" } : refuse(node, `the component ${name}`);
    }
    const ofObjects = /^EntityTypes(\w+)\.ObjectType$/.exec(title)?.[1];
    if (ofObjects && receiver === null) return own(`object_type!(OBJECT_TYPES_${ofObjects}, ${string(name)})`);
    if (simple(node.t ?? "") === "EntityPositionHandler") return { code: "", type: node.t!, mode: "symbol", symbol: "positions" };
    if (/^EntityTypes\d/.test(title) && receiver === null) return { ...own(`entity_type!(ENTITY_TYPES_${title.slice(11).replace(/\.EntityType$/, "").toUpperCase()}, ${string(name)})`), type: `${VIA}api.minecraft.entities.EntityType` };
    if (title === "AttributeModifiers1_21.Display" && name === "DEFAULT") return own("java::Display::DEFAULT");
    if (/^Types1_\w+$/.test(title) && receiver === null && this.known.versions.has(`TYPES_${title.slice(5)}`)) {
      const types = `TYPES_${title.slice(5)}`;
      if (name === "ENTITY_DATA_TYPES") return { code: types, type: node.t!, mode: "symbol", symbol: "entity data types" };
      const part = ({ PARTICLE: "particle", ENTITY_DATA_LIST: "entity_data" } as Record<string, string>)[name] ?? refuse(node, `${title}.${name}`);
      return { code: `&${types}.${part}`, type: node.t!, mode: "symbol", symbol: "type" };
    }
    // Before 1.13 they were the constants of an enum, in the order of their numbers
    if (/^EntityDataTypes1_(7_6_10|8|9|12)$/.test(title)) {
      const place = [...this.program.classes.get(erased(owner))!.fields.values()].filter((it) => it.s === "enum_constant").findIndex((it) => it.n === name);
      return place === -1 ? refuse(node, `${title}.${name}`) : { ...own(`${place}`), type: "com.viaversion.viaversion.api.minecraft.entitydata.EntityDataType", literal: true };
    }
    if (/^VersionedTypes/.test(title)) return { code: `TYPES_${name.slice(1)}`, type: node.t!, mode: "symbol", symbol: "version" };
    if (receiver?.symbol === "entity data types") {
      const type = this.program.classes.get(erased(receiver.type));
      for (let it = type ?? null; it; it = this.program.above(it)) {
        const given = it.fields.has(name) ? [it.fields.get(name)!.init, ...it.methods.flatMap((one) => (one.name === "<init>" ? (one.node.body.all as Node[]) : []))
          .map((one) => (one.k === "do" && one.a.k === "assign" && one.a.a.n === name ? one.a.b : null))] : [];
        const id = (given.find((one) => one?.k === "call" && one.n === "add") as Node | undefined)?.args[0].c;
        if (typeof id === "number") return { ...own(`${id}`), literal: true };
      }
      return refuse(node, `the type ${name} of data of ${simple(receiver.type)}`);
    }
    if (receiver?.symbol === "keys") {
      const key = versionKey(this.program, receiver.type, name, receiver.rust === "Types26_1");
      return key && this.known.components.has(key) ? { code: key, type: node.t!, mode: "symbol", symbol: "component" } : refuse(node, `the component ${name}`);
    }
    if (receiver?.symbol === "version") return this.versionType(node, name, receiver);
    const of = this.program.classes.get(erased(owner)) ?? refuse(node, `${title}.${name}`);
    const field = of.fields.get(name) ?? refuse(node, `${title}.${name}`);
    const type = field.t!;
    const byHand = this.fieldByHand(of, name);
    if (byHand) return entry(type) ? { code: byHand, type, mode: "symbol", symbol: "by hand" } : own(`${byHand}()`);
    if (of.node.kind === "enum" && field.s === "enum_constant") {
      const rust = this.types.of(of.name)!.rust;
      if (rust.startsWith("crate::")) this.struct(of, node);
      return own(`${rust}::${name}`);
    }
    if (!field.static && name === "protocol" && this.life(of) === "one") {
      const step = body.around.step ?? refuse(node, "the protocol of an unknown step");
      return { code: "RULES", type: step.protocol.name, mode: "symbol", symbol: "protocol" };
    }
    if (this.program.is(type, `${VIA}api.data.MappingData`)) {
      const step = this.steps.get(stepOf(of.file) ?? "") ?? refuse(node, "data of no step");
      if (!step.table) return refuse(node, `the data of ${step.java}`);
      return { code: `(&tables::${step.table})`, type: field.init?.o || type, mode: "symbol", symbol: "data" };
    }
    if (this.program.is(type, REWRITER) || isRewriterName(type)) {
      return { code: "RULES", type: this.made(field.init ?? this.assigned(of, name) ?? refuse(node, `the rewriter ${title}.${name}`)) ?? refuse(node, `the rewriter ${title}.${name}`), mode: "symbol", symbol: "rewriter" };
    }
    if (field.static && this.program.is(type, TYPE)) return this.typeField(of, field, node);
    if (!field.static && !field.init && this.life(of) === "one" && this.program.is(type, TYPE)) return this.constructed(body, node, of, name);
    const life = this.life(of);
    const kind = this.types.of(type) ?? refuse(node, `the type ${simple(type)}`);
    if (field.static || life === "one") {
      if (kind.kind === "symbol") {
        if (!field.init || !["sel", "id"].includes(field.init.k)) return refuse(node, `the static ${simple(type)}`);
        const inner = new Body(this, { ...body.around, of, dynamic: of.name });
        inner.prepare(field.init, []);
        return inner.expression(field.init);
      }
      if (!field.init) return this.loaded(body, node, of, name) ?? this.constructed(body, node, of, name);
      return this.static(of, field, node);
    }
    if (life === "enum" && receiver && receiver.symbol === undefined) {
      const constants = [...of.fields.values()].filter((it) => it.s === "enum_constant");
      const values = constants.map((it) => {
        const constructor = of.methods.find((one) => one.name === "<init>" && one.sig.join() === it.init.sig.join()) ?? refuse(node, `${title}.${name}`);
        const given = (constructor.node.body.all as Node[]).find((one) => one.k === "do" && one.a.k === "assign" && one.a.a.n === name)?.a.b as Node | undefined;
        const index = given?.k === "id" ? (constructor.node.params as Node[]).findIndex((one) => one.n === given.n) : -1;
        const value = it.init.args[index] as Node | undefined;
        return { name: it.n!, code: value?.c === undefined ? refuse(node, `${title}.${name}`) : body.owned(body.expression(value), value, type) };
      });
      const chosen = values.find((it) => receiver.code.endsWith(`::${it.name}`));
      if (chosen) return own(chosen.code);
      return own(`(match ${receiver.code} { ${values.map((it) => `${this.types.of(of.name)!.rust}::${it.name} => ${it.code}`).join(", ")} })`);
    }
    const optional = this.isOptional(of, field);
    if (receiver?.symbol === "new") return { code: `this_${snake(name)}`, type, mode: "place", optional };
    if (receiver === null) return refuse(node, `${title}.${name} without an object`);
    // One that was taken out is a value like others
    if (life === "stored" && receiver.mode === "symbol") {
      this.struct(of, node);
      const inner = this.program.classes.get(erased(type));
      if (inner && this.life(inner) === "stored") return { code: receiver.code, type, mode: "symbol", symbol: "stored", optional, place: `${this.stored(of, receiver.code, node, body.around.step)}.${variable(name)}` };
      return { code: `${this.stored(of, receiver.code, node, body.around.step)}.${variable(name)}`, type, mode: "place", optional };
    }
    if (receiver.fields?.has(name)) return receiver.fields.get(name)!();
    if (receiver.mode === "symbol") return refuse(node, `${title}.${name} of ${receiver.symbol}`);
    this.struct(of, node);
    return { code: `${receiver.code.replace(/^\*/, "")}.${variable(name)}`, type, mode: "place", optional };
  }

  /** What the data of a step read from a file of their own */
  private loaded(body: Body, node: Node, of: Class, name: string): Value | null {
    const method = this.program.is(of.name, `${VIA}api.data.MappingData`) ? of.methods.find((it) => it.name === "loadExtras" && it.node.body) : null;
    const all = (method?.node.body.all ?? []) as Node[];
    const given = all.find((it) => it.k === "do" && it.a.k === "assign" && !it.a.op && it.a.a.n === name)?.a.b as Node | undefined;
    if (!method || !given) return null;
    const files = new Map(all.filter((it) => it.k === "var" && it.init?.k === "call" && ["loadNBT", "loadNBTFromFile"].includes(it.init.n!)).map((it) => [it.n!, it.init as Node]));
    const whole = (it: Node): Node => (it.k === "id" && files.has(it.n!) ? files.get(it.n!)! : it.k === "call" && it.of ? { ...it, of: whole(it.of) } : it);
    const inner = new Body(this, { ...body.around, of, dynamic: of.name, self: null });
    const root = whole(given);
    inner.prepare(root, []);
    return inner.expression(root);
  }

  /** The class of the object that `new` makes, or a static method that does nothing else */
  private made(node: Node): string | null {
    if (node.k === "new") return node.body?.n ?? erased(node.o || node.t!);
    if (node.k !== "call") return null;
    const all = this.program.method(node.o!, node.n!, node.sig!)?.node.body?.all as Node[] | undefined;
    const given = all?.at(-1)?.k === "return" ? (all.at(-1)!.a as Node) : null;
    if (all?.length === 1 && given && node.static) return this.made(given);
    // One that also tells it something
    const own = this.program.is(node.o ?? "", `${VIA}api.protocol.Protocol`) && given?.k === "id" ? all!.find((it) => it.k === "var" && it.n === given.n) : null;
    return own?.init?.k === "new" ? this.made(own.init) : null;
  }

  /** What a rewriter of a step was given or has made when it was made itself */
  /** The only thing that a class puts into a field */
  private assigned(of: Class, name: string): Node | null {
    const all = of.methods.flatMap((it) => (it.node.body ? [...walk(it.node.body)] : [])).filter((it) => it.k === "assign" && !it.op && it.a.n === name && it.a.s === "field");
    return all.length === 1 ? (all[0]!.b as Node) : null;
  }

  private constructed(body: Body, at: Node, owner: Class, name: string): Value {
    const step = body.around.step ?? refuse(at, `${owner.simple}.${name} of an unknown step`);
    const refused = () => refuse(at, `${owner.simple}.${name}, which gets its value later`);
    const field = [...step.protocol.fields.values()].find((it) => it.init && this.made(it.init) === body.around.dynamic);
    let node = (field?.init as Node | undefined) ?? refused();
    const inside = (of: Class) => new Body(this, { of, step, dynamic: body.around.dynamic, self: null, context: null, target: { label: null, used: false, type: "void", optional: false, inPlace: null } });
    let from = inside(step.protocol);
    from.prepare(node, []);
    // The variables of a constructor only count when the value itself is given there
    const enter = (method: Method, args: Node[], variables: boolean): Body => {
      const next = inside(method.of);
      // Only what is asked for has to be known
      const attempt = (action: () => void) => {
        try {
          action();
        } catch (error) {
          if (!(error instanceof Refused)) throw error;
        }
      };
      next.prepare(method.node.body, method.node.params).forEach((it, index) => attempt(() => next.parameter(it, from.expression(args[index]!))));
      if (variables) for (const it of method.node.body.all as Node[]) if (it.k === "var") attempt(() => next.statements([it]));
      return next;
    };
    // A method that makes it
    while (node.k === "call" && node.static) {
      const method = this.program.method(node.o!, node.n!, node.sig!) ?? refused();
      const [only] = method.node.body.all as Node[];
      if (only?.k !== "return") return refused();
      from = enter(method, node.args, false);
      node = only.a;
    }
    if (node.k !== "new") return refused();
    let of = this.program.classes.get(erased(node.body ? node.body.super : (node.o ?? node.t!))) ?? refused();
    for (;;) {
      const constructor = of.methods.find((it) => it.name === "<init>" && it.sig.join() === node.sig!.join()) ?? refused();
      const all = constructor.node.body.all as Node[];
      const given = of === owner ? (all.find((it) => it.k === "do" && it.a.k === "assign" && (it.a.a.n as string) === name)?.a.b as Node | undefined) : undefined;
      from = enter(constructor, node.args, given !== undefined);
      if (given) return from.expression(given);
      const call = all[0]?.k === "do" && all[0].a.k === "call" && ["super", "this", "<init>"].includes(all[0].a.n!) ? (all[0].a as Node) : refused();
      node = call;
      if (erased(call.o!) !== of.name) of = this.program.classes.get(erased(call.o!)) ?? refused();
    }
  }

  /** A value that never changes and that all share */
  private static(of: Class, field: Node, at: Node): Value {
    const id = `${of.name}.${field.n}`;
    const module = this.moduleOf(of);
    const name = snake(field.n!).toUpperCase();
    const type = field.t!;
    const init = field.init as Node;
    const texts = (all: Node[]) => all.map((it) => (typeof it.c === "string" ? string(it.c) : refuse(at, `the static ${simple(type)}`)));
    let made: { type: string; code: string } | null = null;
    const tag = this.filledTag(of, field, at);
    if (tag) {
      this.statics.set(id, { module, code: `pub(crate) fn ${snake(field.n!)}() -> Result<Compound, Error> {\n${tag}\n}` });
      return { code: `${module}::${snake(field.n!)}()?`, type, mode: "own" };
    }
    const filled = this.filled(of, field, at);
    if (filled) {
      this.statics.set(id, { module, code: `pub(crate) static ${name}: [${filled.of}; ${filled.count}] = [${filled.code}];` });
      return { code: `&${module}::${name}`, type, mode: "symbol", symbol: "constants" };
    }
    if (simple(type) === "KeyMappings" && init.k === "new") {
      const all = init.args.length === 1 && init.args[0].k === "array" ? init.args[0].values : init.args;
      // `EnumTypes.NAME.names()`
      const names = all[0]?.k === "call" && all[0].n === "names" && all[0].of?.k === "sel" ? (this.program.classes.get(erased(all[0].of.o ?? ""))?.fields.get(all[0].of.n!)?.init?.args as Node[] | undefined) : undefined;
      const own = typeof (names ?? all)[0]?.c === "string" ? texts(names ?? all) : refuse(at, "KeyMappings of something else");
      made = { type: "KeyMappings", code: `KeyMappings::Known(&[${own.join(", ")}])` };
    } else if (init.k === "array" && init.values) {
      const inside = type.slice(0, -2);
      const constant = (it: Node): string => it.c === undefined ? refuse(at, `the static ${simple(type)}`) : typeof it.c === "string" && inside === "java.lang.String" ? string(it.c) : /^(float|double)$/.test(inside) && !/[.E]/.test(String(it.c)) ? `${it.c}.0` : String(it.c);
      const rust = inside === "java.lang.String" ? "&'static str" : /^[a-z]+$/.test(inside) ? this.types.of(inside)!.rust : refuse(at, `the static ${simple(type)}`);
      made = { type: `[${rust}; ${init.values.length}]`, code: `[${(init.values as Node[]).map(constant).join(", ")}]` };
    }
    if (!made && simple(element(type)) === "StructuredDataKey" && init.k === "call" && init.n === "of") {
      const inner = new Body(this, { of, step: null, dynamic: of.name, self: null, context: null, target: { label: null, used: false, type: "void", optional: false, inPlace: null } });
      const all = (init.args as Node[]).flatMap((it) => (it.k === "array" ? (it.values as Node[]) : [it])).map((it) => inner.expression(it));
      if (all.some((it) => it.symbol !== "component")) return refuse(at, "components that aren't named");
      made = { type: `[&'static Component; ${all.length}]`, code: `[${all.map((it) => `&${it.code}`).join(", ")}]` };
    }
    const constants = made ? null : this.constants(init);
    if (constants) {
      const { of: inside, code, count } = constants;
      this.statics.set(id, { module, code: `pub(crate) static ${name}: [${inside}; ${count}] = [${code}];` });
      return { code: `&${module}::${name}`, type, mode: "symbol", symbol: "constants" };
    }
    if (!made) {
      // Made anew each time, which is the same as long as nobody changes it
      const rust = this.types.of(type)!.rust;
      const inner = new Body(this, { of, step: null, dynamic: of.name, self: null, context: null, target: { label: null, used: false, type: "void", optional: false, inPlace: null } });
      inner.prepare(init, []);
      const code = inner.owned(inner.expression(init), init, type);
      if (!code.includes("?")) {
        this.statics.set(id, { module, code: `pub(crate) fn ${snake(field.n!)}() -> ${rust} {\n${code}\n}` });
        return { code: `${module}::${snake(field.n!)}()`, type, mode: "own" };
      }
      this.statics.set(id, { module, code: `pub(crate) fn ${snake(field.n!)}() -> Result<${rust}, Error> {\nOk(${code})\n}` });
      return { code: `${module}::${snake(field.n!)}()?`, type, mode: "own" };
    }
    this.statics.set(id, { module, code: `pub(crate) static ${name}: ${made.type} = ${made.code};` });
    return { code: `&${module}::${name}`, type, mode: "ref", static: true };
  }

  /** What a class puts into a map or a set as soon as it is there. Everything else that a class does with it then is refused where the field is asked for. */
  /** What is in a map that another class fills with constants, `Other.getMap().entrySet()` */
  private entriesOf(node: Node, at: Node): Node[][] | null {
    if (node.k !== "call" || !/[eE]ntrySet$/.test(node.n!) || !node.of) return null;
    const get = node.of;
    const method = get.k === "call" && get.args.length === 0 ? this.program.method(get.o ?? "", get.n!, get.sig ?? []) : null;
    const only = method?.node.body?.all.length === 1 && method.node.body.all[0].k === "return" ? (method.node.body.all[0].a as Node) : null;
    const of = method?.of ?? (get.k === "sel" ? this.program.classes.get(erased(get.o ?? "")) : undefined);
    const field = of?.fields.get((only ?? get).n ?? "");
    return of && field?.static ? this.puts(of, field, at) : null;
  }

  private puts(of: Class, field: Node, at: Node): Node[][] | null {
    // A rewriter runs both once, before there is a packet
    const isFirst = (it: Method) => it.name === "<init>" || it.name === "registerRewrites";
    const isIt = (it: Node) => it.n === field.n && ((it.k === "id" && it.s === "field") || (it.k === "sel" && (it.o === of.name || it.of?.n === "this")));
    const refused = () => refuse(at, `${field.n}, which a class fills in another way than with constants`);
    const own = (it: Node) => (it.k === "call" && (!it.of || it.of.s === "class" || it.of.n === "this") && it.o === of.name ? this.program.method(of.name, it.n!, it.sig ?? []) : null);
    // To call it, to give it away, or to put something at a place of it, also in a method that helps
    const changes = (it: Node, seen: Method[] = []): boolean => [...walk(it)].some((one) => {
      // How many there are is also asked while others are filled
      if ((one.k === "call" && !(one.n === "size" && one.args.length === 0) && [one.of, ...(one.args as Node[])].some((part) => part && isIt(part))) || (one.k === "assign" && [...walk(one.a)].some(isIt))) return true;
      const helper = own(one);
      return !!helper?.node.body && !seen.includes(helper) && changes(helper.node.body, [...seen, helper]);
    });
    const blocks = field.static ? (of.node.members as Node[]).filter((it) => it.k === "block" && it.static) : of.methods.filter((it) => isFirst(it) && it.node.body).map((it) => it.node.body as Node);
    const others = of.methods.filter((it) => it.node.body && (field.static || !isFirst(it)));
    const helpers = new Set<Method>();
    const all: Node[][] = [];
    let isPut = false;
    const constant = (c: number | string): Node => ({ k: "lit", l: at.l, c, t: typeof c === "string" ? "java.lang.String" : "int" });
    // Another map of the class that is filled together with this one, and may be asked how many it has
    const together = new Map<string, Set<unknown>>();
    const putInto = (it: Node): string | null => (it.k === "call" && it.n === "put" && it.of?.k === "id" && it.of.s === "field" && it.of.n !== field.n ? it.of.n! : null);
    type Known = Map<string, Node>;
    const value = (it: Node, known: Known): Node => {
      if (it.c !== undefined) return it;
      if (it.k === "id" && known.has(it.n!)) return known.get(it.n!)!;
      if (it.k === "new" && !it.body && this.program.classes.get(it.t ?? "")?.node.kind === "record") return { ...it, args: (it.args as Node[]).map((one) => value(one, known)) };
      if (it.k === "cast") {
        const inside = value(it.a, known);
        const bits = ({ byte: 24, short: 16, int: 0 } as Record<string, number>)[it.t!];
        return typeof inside.c === "number" && bits !== undefined ? constant((inside.c << bits) >> bits) : refused();
      }
      if (it.k === "bin") {
        const [a, b] = [value(it.a, known).c, value(it.b, known).c];
        if (it.op === "+" && (typeof a === "string" || typeof b === "string")) return constant(`${a}${b}`);
        const compute: Record<string, (a: number, b: number) => number> = {
          "+": (a, b) => (a + b) | 0, "-": (a, b) => (a - b) | 0, "*": Math.imul, "|": (a, b) => a | b, "&": (a, b) => a & b, "<<": (a, b) => a << b,
          "<": (a, b) => +(a < b), "<=": (a, b) => +(a <= b),
        };
        return typeof a === "number" && typeof b === "number" && compute[it.op] ? constant(compute[it.op]!(a, b)) : refused();
      }
      if (it.k === "call" && it.of?.k === "id" && known.get(it.of.n!)?.k === "entry") return (known.get(it.of.n!)![/Key$/.test(it.n!) ? "a" : "b"]) as Node;
      if (it.k === "call" && it.n === "size" && it.of && isIt(it.of)) return constant(new Set(all.map((one) => one[0]!.c)).size);
      if (it.k === "call" && it.n === "size" && it.of?.k === "id" && it.of.s === "field") {
        const name = it.of.n!;
        const isPutHere = (one: Method) => !!one.node.body && [...walk(one.node.body)].some((call) => putInto(call) === name);
        const isElsewhere = of.methods.some((one) => isPutHere(one) && !helpers.has(one)) || blocks.some((one) => [...walk(one)].some((call) => putInto(call) === name));
        return isElsewhere ? refused() : constant(together.get(name)?.size ?? 0);
      }
      if (it.k === "call" && it.n === "namespaced" && simple(it.o ?? "") === "Key") {
        const inside = value(it.args[0], known).c;
        return typeof inside === "string" ? constant(inside.includes(":") ? inside : `minecraft:${inside}`) : refused();
      }
      return refused();
    };
    const run = (it: Node, known: Known): void => {
      if (it.k === "do" || it.k === "expr") return run(it.a, known);
      if (it.k === "var" && it.init) {
        // What the class keeps of others is no matter
        try {
          known.set(it.n!, value(it.init, known));
        } catch (error) {
          if (!(error instanceof Refused) || changes(it.init)) throw error;
        }
        return;
      }
      const other = putInto(it);
      if (other) together.set(other, (together.get(other) ?? new Set()).add(value(it.args[0], known).c));
      if (!changes(it)) return;
      isPut = true;
      if (it.k === "block") return (it.all as Node[]).forEach((one) => run(one, known));
      if (it.k === "call" && it.of && isIt(it.of)) {
        if (it.n === "defaultReturnValue") return;
        const count = it.n === "put" ? 2 : it.n === "add" ? 1 : refused();
        const given = (it.args as Node[]).map((one) => value(one, known));
        return given.length === count ? void all.push(given) : refused();
      }
      const helper = own(it);
      if (helper?.node.body) {
        helpers.add(helper);
        return run(helper.node.body, new Map((helper.node.params as Node[]).map((one, index) => [one.n!, this.attempted(() => value(it.args[index], known)) ?? ({ k: "none", l: at.l } as Node)])));
      }
      if (it.k === "for" && it.init.length === 1 && it.next.length === 1) {
        const [first, next] = [it.init[0] as Node, (it.next[0].a ?? it.next[0]) as Node];
        if (first.k !== "var" || !first.init || next.k !== "un" || !next.op.includes("++") || next.a?.n !== first.n) return refused();
        for (let i = value(first.init, known).c as number, count = 0; value(it.while ?? refused(), new Map([...known, [first.n!, constant(i)]])).c; i++) {
          if (++count > 100_000) return refused();
          run(it.body, new Map([...known, [first.n!, constant(i)]]));
        }
        return;
      }
      if (it.k === "each") {
        const entries = this.entriesOf(it.in, at) ?? refused();
        // Their order isn't known here
        const before = all.length;
        for (const [a, b] of entries) run(it.body, new Map([...known, [it.var.n!, { k: "entry", l: at.l, a, b } as Node]]));
        const keys = all.slice(before).map((one) => one[0]!.c);
        return new Set(keys).size === keys.length ? undefined : refused();
      }
      return refused();
    };
    for (const it of blocks) run(it, new Map());
    // Nobody may do so afterwards
    for (const it of others) if (!helpers.has(it)) for (const one of walk(it.node.body)) {
      const isRead = one.k !== "call" || !one.of || !isIt(one.of) || !/^(put|add|remove|clear|compute|merge|replace|set|retain|poll|push|pop)/.test(one.n!);
      if (!isRead || (own(one) && helpers.has(own(one)!))) return refuse(at, `${field.n}, which a class changes later`);
    }
    return isPut ? all : null;
  }

  private attempted<T>(what: () => T): T | null {
    try {
      return what();
    } catch (error) {
      if (error instanceof Refused) return null;
      throw error;
    }
  }

  /** A tag that a class fills once and then only copies: made anew each time, by what the class does when it is there */
  private filledTag(of: Class, field: Node, at: Node): string | null {
    const isIt = (it: Node) => it.k === "id" && it.n === field.n && it.s === "field";
    const type = field.t!;
    if (simple(type) !== "CompoundTag" || field.init?.k !== "new" || field.init.args.length > 0) return null;
    const blocks = (of.node.members as Node[]).filter((it) => it.k === "block" && it.static && [...walk(it)].some(isIt));
    if (blocks.length !== 1) return null;
    const onlyCopied = of.methods.every((it) => !it.node.body || [...walk(it.node.body)].every((one) => !isIt(one) || [...walk(it.node.body)].some((call) => call.k === "call" && call.n === "copy" && call.of === one)));
    if (!onlyCopied) return refuse(at, `${field.n}, which a class changes later`);
    const local = (it: unknown): unknown =>
      Array.isArray(it) ? it.map(local) : it && typeof it === "object" ? (isIt(it as Node) ? { ...it, n: "made", s: "local_variable" } : Object.fromEntries(Object.entries(it).map(([key, value]) => [key, local(value)]))) : it;
    const made = { k: "var", l: at.l, n: "made", t: type, s: "local_variable", init: field.init } as Node;
    const result = { k: "return", l: at.l, a: { k: "id", l: at.l, n: "made", t: type, s: "local_variable" } } as unknown as Node;
    const block = { k: "block", l: at.l, all: [made, ...(local(blocks[0]!.all) as Node[]), result] } as unknown as Node;
    const body = new Body(this, { of, step: null, dynamic: of.name, self: null, context: null, target: { label: null, used: false, type, optional: false, inPlace: null } });
    body.prepare(block, []);
    return body.statements(block.all);
  }

  private filled(of: Class, field: Node, at: Node) {
    const all = this.puts(of, field, at);
    if (!all?.length) return null;
    const init = field.init as Node;
    // The last value of a key counts. How many are expected doesn't.
    const isEmpty = (init.k === "new" || (init.k === "call" && init.n === "create")) && (init.args as Node[]).every((it) => it.k === "lit" && typeof it.c !== "boolean");
    const last = [...new Map(all.map((it) => [it[0]!.c, it])).values()];
    const made = !isEmpty ? null : all[0]!.length === 1 ? this.list(last.map((it) => it[0]!)) : this.pairs(last);
    return made ?? refuse(at, `what is put into ${field.n}`);
  }

  /** The pairs of a map of constants in the order in which a `HashMap` gives them */
  inOrder(field: Node, at: Node): string {
    const of = this.program.classes.get(erased(field.o ?? "")) ?? refuse(at, "a map of constants");
    const declared = of.fields.get(field.n!)!;
    const all = this.puts(of, declared, at);
    if (!all || simple(declared.init.o ?? "") !== "HashMap" || all.some((it) => typeof it[0]!.c !== "string")) return refuse(at, "the order of this map");
    let size = 16;
    while (all.length > (size / 4) * 3) size *= 2;
    const place = (text: string) => {
      let hash = 0;
      for (let i = 0; i < text.length; i++) hash = (Math.imul(hash, 31) + text.charCodeAt(i)) | 0;
      return (hash ^ (hash >>> 16)) & (size - 1);
    };
    // Those with the same place stay in the order in which they came, also when the map grows
    const sorted = all.map((it) => ({ it, place: place(it[0]!.c as string) })).sort((a, b) => a.place - b.place).map((it) => it.it);
    const name = `${snake(field.n!).toUpperCase()}_IN_ORDER`;
    const known = sorted.map((it) => it.map((one) => this.constant(one)!));
    this.statics.set(`${of.name}.${name}`, { module: this.moduleOf(of), code: `pub(crate) static ${name}: [(${known[0]!.map((it) => it.type).join(", ")}); ${known.length}] = [${known.map(([key, value]) => `(${key!.code}, ${value!.code})`).join(", ")}];` });
    return `${this.moduleOf(of)}::${name}`;
  }

  /** A set or a map of constants, in the order of the keys so that they are found fast */
  private constants(init: Node): { of: string; code: string; count: number } | null {
    const name = init.k === "call" ? `${simple(init.o ?? "")}.${init.n}` : init.k === "new" ? "new" : "";
    if (init.k === "new" && init.args.length === 1 && /^(Hash|LinkedHash|IntOpenHash|IntArray)?(Set|Map)$/.test(simple(init.o ?? ""))) {
      const [all] = init.args as Node[];
      if (all!.k === "array") return this.list(all!.values);
      return all!.k === "call" ? this.constants(all!) : null;
    }
    const args = (init.args ?? []) as Node[];
    const all = args.length === 1 && args[0]!.k === "array" ? (args[0]!.values as Node[]) : args;
    if (/^((?:Immutable)?Set|List|IntSet|Arrays|Sets|IntList)\.(of|asList|newHashSet|copyOf)$/.test(name)) return this.list(all);
    if (name === "Map.of" && all.length % 2 === 0) return this.pairs(all.filter((_, index) => index % 2 === 0).map((it, index) => [it, all[2 * index + 1]!]));
    if (name === "Map.ofEntries") return all.every((it) => it.k === "call" && it.n === "entry") ? this.pairs(all.map((it) => it.args)) : null;
    return null;
  }

  /** A set of constants that a method keeps in a variable, for the handlers in it */
  localConstants(body: Body, variable: Node): Value | null {
    if (variable.init?.k !== "call" || !isSet(variable.t!)) return null;
    const constants = this.constants(variable.init);
    if (!constants) return null;
    const { of } = body.around;
    const [module, name] = [this.moduleOf(of), snake(variable.n!).toUpperCase()];
    this.statics.set(`${of.name}.${this.current.at(-1)}.${variable.n}`, { module, code: `pub(crate) static ${name}: [${constants.of}; ${constants.count}] = [${constants.code}];` });
    return { code: `&${module}::${name}`, type: variable.t!, mode: "symbol", symbol: "constants" };
  }

  private constant(it: Node): { code: string; type: string } | null {
    if (typeof it.c === "string") return { code: string(it.c), type: "&str" };
    // A record of numbers
    const of = it.k === "new" ? this.program.classes.get(it.t ?? "") : undefined;
    if (of?.node.kind === "record" && (it.args as Node[]).every((one) => /^(boolean|number)$/.test(typeof one.c))) {
      this.struct(of, it);
      const type = `${this.moduleOf(of)}::${this.name(of)}`;
      const names = [...of.fields].filter(([, one]) => !one.static).map(([name]) => variable(name));
      return { code: `${type} { ${names.map((name, index) => `${name}: ${it.args[index].c}`).join(", ")} }`, type };
    }
    return typeof it.c === "number" ? { code: String(it.c), type: "i32" } : null;
  }

  private list(all: Node[]) {
    const known = all.map((it) => this.constant(it));
    if (known.length === 0 || known.some((it) => it?.type !== known[0]?.type || !it)) return null;
    return { of: known[0]!.type, code: this.sorted(known.map((it) => ({ key: it!, code: it!.code }))), count: known.length };
  }

  private pairs(all: Node[][]) {
    const known = all.map((it) => it.map((one) => this.constant(one)));
    if (known.length === 0 || known.some((it) => it.some((one, index) => !one || one.type !== known[0]![index]?.type))) return null;
    return { of: `(${known[0]!.map((it) => it!.type).join(", ")})`, code: this.sorted(known.map(([key, value]) => ({ key: key!, code: `(${key!.code}, ${value!.code})` }))), count: known.length };
  }

  private sorted(all: { key: { code: string; type: string }; code: string }[]): string {
    const compare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
    return [...all].sort((a, b) => (a.key.type === "i32" ? Number(a.key.code) - Number(b.key.code) : compare(a.key.code, b.key.code))).map((it) => it.code).join(", ");
  }

  // How values are written

  /** A constant that is a type of a value */
  private typeField(of: Class, field: Node, at: Node): Value {
    const byHand = TYPES_BY_HAND[`${of.simple}.${field.n}`];
    if (byHand) return { code: byHand[0].includes("::") ? byHand[0] : `effects::${byHand[0]}`, type: field.t!, mode: "symbol", symbol: "type", optional: false, rust: `&'static Named<${byHand[1]}>` };
    if (!field.init) return refuse(at, `the type ${of.simple}.${field.n}`);
    const key = `${of.name}.${field.n} type`;
    const known = this.madeTypes.get(key);
    if (known) return known;
    if (this.making.has(key)) return refuse(at, `the type ${of.simple}.${field.n}, which has itself inside`);
    this.making.add(key);
    try {
      return this.typeOfField(of, field, key);
    } finally {
      this.making.delete(key);
    }
  }

  private readonly making = new Set<string>();

  private typeOfField(of: Class, field: Node, key: string): Value {
    const body = new Body(this, { of, step: null, dynamic: of.name, self: null, context: null, target: { label: null, used: false, type: "void", optional: false, inPlace: null } });
    body.prepare(field.init, []);
    const name = `${of.outer ? `${snake(of.simple.split(".").slice(1).join("_")).toUpperCase()}_` : ""}${field.n}`;
    const module = this.moduleOf(of);
    const it = this.typeMade(body, field.init, `${this.name(of)}${field.n![0]}${field.n!.slice(1).toLowerCase().replace(/_([a-z])/g, (_, one: string) => one.toUpperCase())}`, module);
    // Another name for one that is there
    const result: Value = it.isNew
      ? { code: `${module}::${name}`, type: field.t!, mode: "symbol", symbol: "type", optional: it.optional, rust: `&'static Named<${it.rust}>` }
      : { code: it.code, type: field.t!, mode: "symbol", symbol: "type", optional: it.optional, rust: it.rust };
    const value = it.isNew && it.optional ? this.types.of(this.program.argumentsOf(field.t!, TYPE)?.[0] ?? "")?.rust : undefined;
    if (it.isNew) this.extras.set(key, { module, name, code: `pub(crate) const ${name}: &Named<${it.rust}> = {\nstatic IT: Named<${it.rust}> = Named::new(${string(`${of.simple}.${field.n}`)}, ${it.code});\n&IT\n};${value ? this.boxed(`Option<${value}>`, false) : ""}`, line: 0.5, file: of.file });
    this.madeTypes.set(key, result);
    return result;
  }

  private readonly madeTypes = new Map<string, Value>();

  /** The code of a type and what its type is */
  private typeMade(body: Body, node: Node, title: string, module: string): { code: string; rust: string; optional: boolean; isNew: boolean } {
    if ((node.k === "call" ? node.n === "of" && simple(node.o ?? "") === "TransformingType" : node.k === "new" && simple(node.body ? node.body.super : node.o) === "TransformingType") && node.args.length === 4) return this.transforming(body, node, title, module);
    if (node.k !== "new") {
      const it = body.expression(node);
      if (it.symbol !== "type" || !it.rust) return refuse(node, "a type that is made in another way");
      return { code: it.code, rust: it.rust, optional: !!it.optional, isNew: false };
    }
    const name = simple(node.body ? node.body.super : node.o);
    // Knows its registry only for hashes
    if (name === "SynchronizedRegistryValueType") return { code: "VAR_INT", rust: "&'static Named<VarInt>", optional: false, isNew: false };
    // Only hashes ask which registry it is
    const usual = !node.body && { HolderSetType: "HOLDER_SET", TagKeyType: "IDENTIFIER", TextComponentTagType: "TAG" }[name];
    if (usual) {
      const it = this.field(body, node, `${VIA}api.type.Types`, usual, null);
      return { code: it.code, rust: it.rust!, optional: !!it.optional, isNew: false };
    }
    if (name === "SynchronizedRegistryEitherType") return { code: "java::EitherOf(Of(VAR_INT), Of(STRING))", rust: "java::EitherOf<Of<VarInt>, Of<Text>>", optional: false, isNew: true };
    const resolvable = !node.body && { ResolvableIntType: ["INT", "Int"], ResolvableFloatType: ["FLOAT", "Float"] }[name];
    if (resolvable) return { code: `java::EitherOf(Of(${resolvable[0]}), java::LateKey)`, rust: `java::EitherOf<Of<${resolvable[1]}>, java::LateKey>`, optional: false, isNew: true };
    const part = (it: { code: string; rust: string; optional: boolean; isNew: boolean }) => (it.isNew ? it : { ...it, code: `Of(${it.code})`, rust: it.rust.replace(/^&'static Named<(.*)>$/, "Of<$1>") });
    const inner = (index: number, suffix: string) => part(this.typeMade(body, node.args[index], `${title}${suffix}`, module));
    // A list has no places for nothing
    const present = (it: ReturnType<typeof inner>) => (it.optional ? { ...it, code: `Present(${it.code})`, rust: `Present<${it.rust}>` } : it);
    if (!node.body && name === "ArrayType" && node.args.length === 1) {
      const it = present(inner(0, "Item"));
      return { code: `Array(${it.code})`, rust: `Array<${it.rust}>`, optional: false, isNew: true };
    }
    if (!node.body && name === "ArrayType" && typeof node.args[1]?.c === "number") {
      const it = present(inner(0, "Item"));
      return { code: `ShortArray(${it.code}, ${node.args[1].c})`, rust: `ShortArray<${it.rust}>`, optional: false, isNew: true };
    }
    if (name === "OptionalType" && node.args.length === 1 && !this.program.classes.get(node.body?.n ?? "")?.methods.some((it) => it.name === "read")) {
      const it = inner(0, "Item");
      return { code: `Optional(${it.code})`, rust: `Optional<${it.rust}>`, optional: true, isNew: true };
    }
    if (!node.body && name === "EitherType") {
      const [a, b] = [inner(0, "Left"), inner(1, "Right")];
      return { code: `java::EitherOf(${a.code}, ${b.code})`, rust: `java::EitherOf<${a.rust}, ${b.rust}>`, optional: false, isNew: true };
    }
    if (!node.body && name === "EitherHolderType") {
      const it = inner(0, "Holder");
      return { code: `java::EitherOf(${it.code}, Of(STRING))`, rust: `java::EitherOf<${it.rust}, Of<Text>>`, optional: false, isNew: true };
    }
    // The class of a type that can be missing only says which one that is
    const above = node.body ? null : this.program.classes.get(erased(node.o ?? ""));
    if (above && simple(above.node.super ?? "") === "OptionalType" && node.args.length === 0) {
      const given = above.methods.find((it) => it.name === "<init>")?.node.body.all[0].a.args[0] as Node | undefined;
      if (!given) return refuse(node, `the type ${name}`);
      const it = part(this.typeMade(new Body(this, { ...body.around, of: above }), given, title, module));
      return { code: `Optional(${it.code})`, rust: `Optional<${it.rust}>`, optional: true, isNew: true };
    }
    const value = this.program.argumentsOf(node.t!, TYPE)?.[0] ?? this.program.argumentsOf(node.body?.super ?? "", TYPE)?.[0];
    const named = this.program.classes.get(erased(node.o ?? ""));
    const isOwn = !node.body && !!named && ["read", "write"].every((one) => named.methods.some((it) => it.name === one && it.sig[0] === BUFFER && it.node.body));
    if ((!node.body && !isOwn) || !value) return refuse(node, `the type ${name}`);
    const of = isOwn ? named! : this.program.classes.get(node.body.n!)!;
    const isHolder = name === "HolderType";
    if (!isOwn && !isHolder && name !== "Type" && name !== "OptionalType") return refuse(node, `a type below ${name}`);
    const inside = isHolder ? (this.program.argumentsOf(node.body.super, `${VIA}api.type.types.misc.HolderType`)?.[0] ?? value) : value;
    const rust = this.types.of(inside) ?? refuse(node, `the type ${simple(inside)}`);
    const known = this.program.classes.get(erased(inside));
    if (known) this.struct(known, node);
    const find = (names: string[], count: number) => of.methods.find((it) => names.includes(it.name) && it.sig.length === count && it.sig[0] === BUFFER && it.node.body) ?? refuse(node, `${names[0]} of ${name}`);
    const [read, write] = [find(["read", "readDirect"], 1), find(["write", "writeDirect"], 2)];
    const optional = this.optionalResult(read);
    // What a type is made with is known where it is made
    const maker = isOwn ? of.methods.find((it) => it.name === "<init>" && it.node.body && it.sig.length === node.args.length) : undefined;
    const fields = new Map(((maker?.node.body.all ?? []) as Node[]).flatMap((it) => {
      const index = it.k === "do" && it.a.k === "assign" && it.a.b.k === "id" ? (maker!.node.params as Node[]).findIndex((one) => one.n === it.a.b.n) : -1;
      return index < 0 ? [] : [[it.a.a.n as string, () => body.expression(node.args[index])] as const];
    }));
    const make = (method: Method, given: Value[], result: string) => {
      const target = { label: null, used: false, type: result, optional: result !== "void" && optional, inPlace: null };
      const inner = new Body(this, { of, step: null, dynamic: of.name, self: { code: "", type: of.name, mode: "symbol", symbol: "codec", fields }, context: null, target });
      inner.prepare(method.node.body, method.node.params).forEach((it, index) => inner.parameter(it, given[index]!));
      return inner.statements(method.node.body.all);
    };
    const buffer = (code: string): Value => ({ code, type: BUFFER, mode: "symbol", symbol: "buffer" });
    const full = optional ? `Option<${rust.rust}>` : rust.rust;
    const written = make(write, [buffer("output"), { code: optional ? "value.as_ref()" : rust.kind === "copy" ? "(*value)" : "value", type: inside, mode: rust.kind === "copy" && !optional ? "own" : "ref", optional }], "void");
    this.extras.set(`${module}::${title}`, { module, name: title, line: node.l, file: null, code: `pub(crate) struct ${title};

impl Type for ${title} {
type Value = ${full};

fn read(&self, input: &mut Input<'_>) -> Result<${full}, Error> {
${make(read, [buffer("input")], inside)}
}

fn write(&self, output: &mut Vec<u8>, value: &${full}) -> Result<(), Error> {
${written}
Ok(())
}
}${this.boxed(full, isHolder)}` });
    const path = `${module}::${title}`;
    return { code: isHolder ? `HolderOf(${path})` : path, rust: isHolder ? `HolderOf<${path}>` : path, optional, isNew: true };
  }

  /** `TransformingType.of`: another type, whose values are something else outside */
  private transforming(body: Body, node: Node, title: string, module: string): { code: string; rust: string; optional: boolean; isNew: boolean } {
    const [type, , made, given] = node.args as Node[];
    const inner = this.typeMade(body, type!, `${title}Inside`, module);
    const [from, to] = [this.program.argumentsOf(type!.t!, TYPE)?.[0], this.program.argumentsOf(node.t!, TYPE)?.[0]];
    if (!from || !to) return refuse(node, "a type that is made of a type like this");
    const known = this.program.classes.get(erased(to));
    if (known) this.struct(known, node);
    const [rust, inside] = [this.types.of(to) ?? refuse(node, `the type ${simple(to)}`), this.types.of(from) ?? refuse(node, `the type ${simple(from)}`)];
    if ((rust.kind === "copy" && !known) || inside.kind === "text") return refuse(node, "a type that is made of a type like this");
    const read = body.function(made!, [{ code: "it", type: from, mode: "own", optional: inner.optional }], to);
    const write = body.function(given!, [{ code: "value", type: to, mode: "ref" }], from, inner.optional);
    this.extras.set(`${module}::${title}`, { module, name: title, line: node.l, file: null, code: `pub(crate) struct ${title};

impl Type for ${title} {
type Value = ${rust.rust};

fn read(&self, input: &mut Input<'_>) -> Result<${rust.rust}, Error> {
let it = ${inner.code}.read(input)?;
${read}
}

fn write(&self, output: &mut Vec<u8>, value: &${rust.rust}) -> Result<(), Error> {
let it: ${inner.optional ? `Option<${inside.rust}>` : inside.rust} = ${write.replace(/^Ok\((.*)\)$/s, "$1")};
${inner.code}.write(output, &it)
}
}${this.boxed(rust.rust, false)}` });
    return { code: `${module}::${title}`, rust: `${module}::${title}`, optional: false, isNew: true };
  }

  private readonly inPackets = new Set<string>();

  /** Values of our own types can stand in a packet, see `boxed!`. The others say that themselves. */
  private boxed(value: string, isHolder: boolean): string {
    const all = [value, ...(value.startsWith("Option<") ? [] : [`Vec<${value}>`]), ...(isHolder ? [`Holder<${value}>`] : [])].filter((it) => it.includes("crate::generated") && !this.inPackets.has(it));
    all.forEach((it) => this.inPackets.add(it));
    return all.length === 0 ? "" : `\n\ncrate::value::boxed!(${all.join(", ")});`;
  }

  /** The type of a value that has another one in each version */
  isOfStep(of: Class, step: Step): boolean {
    return stepOf(of.file) === step.java;
  }

  /** What there is no version of its own for has the items and the data of entities of the last one that has some */
  lastTypes(version: string): string | undefined {
    const known = [...this.known.versions].map((it) => /^TYPES_(\w+)$/.exec(it)?.[1]).filter((it) => it !== undefined && versionNumber(it) <= versionNumber(version)) as string[];
    return known.sort((a, b) => versionNumber(b) - versionNumber(a))[0];
  }

  /** Whether the client or the server of a step can have no item at all, which there is before 1.20.5 */
  hasNullItems(step: Pick<Step, "java">, direction: "client" | "server"): boolean {
    const [, major, minor, patch] = (direction === "client" ? /to(\d+)_(\d+)(?:_(\d+))?(?:_\d+)?$/ : /^v(\d+)_(\d+)(?:_(\d+))?(?:_\d+)?to/).exec(step.java)!;
    return Number(major) === 1 && (Number(minor) < 20 || (minor === "20" && Number(patch ?? 0) < 5));
  }

  versionType(node: Node, name: string, receiver: Value): Value {
    if (name === "entityDataTypes") return { code: receiver.code, type: /^[A-Z]$/.test(node.t!) ? (typeArguments(receiver.type)[1] ?? node.t!) : node.t!, mode: "symbol", symbol: "entity data types" };
    const types: Record<string, string> = { particle: "particle", particles: "particles", item: "item", itemArray: "items", entityDataList: "entity_data", optionalItem: "optional_item",
      itemTemplate: "template", itemTemplateArray: "templates", itemCost: "cost", optionalItemCost: "optional_cost", lengthPrefixedItem: "length_prefixed" };
    // `fill`, which the tables of the versions have done
    if (name === "structuredData") return { code: "", type: node.t!, mode: "symbol", symbol: "the components of a version" };
    if (name === "structuredDataKeys") return { code: "", type: node.t!, mode: "symbol", symbol: "keys", rust: simple(receiver.type) };
    if (name === "optionalItemTemplate") return { code: `&${receiver.code}.${simple(receiver.type) === "Types26_1" ? "optional_template" : /^Types1/.test(simple(receiver.type)) ? "item" : refuse(node, "the items of an unknown version")}`, type: node.t!, mode: "symbol", symbol: "type" };
    const code = types[name] ?? refuse(node, `the type ${name} of a version`);
    return { code: `&${receiver.code}.${code}`, type: node.t!, mode: "symbol", symbol: "type", optional: /^optionalItem(Cost)?$/.test(name) };
  }

  /** Whether two components are of the same type but for the names of their enums, which only hashes ask for */
  private hasSameBytes(a: string, b: string): boolean {
    const { fields } = this.program.classes.get(`${VIA}api.minecraft.data.StructuredDataKey`)!;
    const isEnum = (it: Node) => /\.EnumType$/.test(erased(it.t ?? ""));
    const same = (a: Node | undefined, b: Node | undefined): boolean => {
      if (!a || !b || a.k !== b.k) return false;
      if (isEnum(a) && isEnum(b)) return true;
      if (a.c !== undefined || b.c !== undefined) return a.c === b.c;
      if (a.k === "sel") {
        if (a.o === b.o && a.n === b.n) return true;
        const [first, second] = [a, b].map((it) => this.program.classes.get(erased(it.o ?? ""))?.fields.get(it.n!)?.init as Node | undefined);
        return same(first, second);
      }
      if (a.k !== "new" || a.body || b.body || a.o !== b.o || a.args.length !== b.args.length) return false;
      return (a.args as Node[]).every((it, index) => same(it, b.args[index]));
    };
    const [first, second] = [a, b].map((it) => fields.get(it)?.init.args[1] as Node | undefined);
    return same(first, second);
  }

  isSameType(a: string, b: string): boolean {
    const { fields } = this.program.classes.get(`${VIA}api.minecraft.data.StructuredDataKey`)!;
    const [first, second] = [a, b].map((it) => {
      const type = fields.get(it)?.init.args[1] as Node | undefined;
      return type?.k === "sel" ? `${type.o}.${type.n}` : null;
    });
    return (first !== null && first === second) || this.hasSameBytes(a, b);
  }

  private componentType(_: Body, node: Node, name: string): Value {
    const predicates = /^CAN_(PLACE_ON|BREAK)(1_2[01]_5)$/.exec(name);
    if (predicates) return { code: `ADVENTURE${predicates[2]}`, type: `${TYPE}<${VIA}api.minecraft.item.data.AdventureModePredicate>`, mode: "symbol", symbol: "type", rust: "&'static Named<AdventureModeType>" };
    const of = this.program.classes.get(`${VIA}api.minecraft.data.StructuredDataKey`)!;
    const field = of.fields.get(name) ?? refuse(node, "the type of a component that a variable stands for");
    const type = field.init.args[1] as Node;
    if (type.k === "new") return this.typeField(of, { k: "var", l: field.l, n: name, t: type.t!, init: type }, node);
    const body = new Body(this, { of, step: null, dynamic: of.name, self: null, context: null, target: { label: null, used: false, type: "void", optional: false, inPlace: null } });
    body.prepare(type, []);
    const it = body.expression(type);
    return it.symbol === "type" ? it : refuse(node, `the type of the component ${name}`);
  }
}
