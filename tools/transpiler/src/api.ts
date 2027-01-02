/**
 * What the methods and constants of Java are in Rust, where they aren't translated themselves: the libraries of Java, and those parts of
 * Via that are written by hand because they have to be fast or small.
 *
 * Keys are `Class.method/number of parameters`. How a line is written stands at `Body.template`.
 */

import type { Body, Value } from "./body.ts";
import { isStatement, refuse } from "./body.ts";
import { paren, snake, string, variable } from "./names.ts";
import { erased, type Node, simple, typeArguments, walk } from "./tree.ts";
import { element, entry, isList, isNumber, isSet, isText, unboxed } from "./types.ts";

export type Call = Node & { args: Node[]; sig: string[] };
type Entry = string | ((body: Body, node: Call, change: boolean) => Value);

/** A number whose type Rust can't see where any would do. It would take an int. */
const exact = (code: string, type: string | undefined): string =>
  /^-?\d+$/.test(code) && /^(byte|long|java\.lang\.(Byte|Long))$/.test(type ?? "") ? `${code}_i${/byte/i.test(type!) ? 8 : 64}` : code;

const own = (code: string, type: string, optional = false): Value => ({ code, type, mode: "own", optional });
const symbol = (name: string, type: string, code = "", optional = false): Value => ({ code, type, mode: "symbol", symbol: name, optional });
const nothing = (code: string): Value => own(code, "void");

// Packets

export const isOwnPacket = (it: Value) => it.mode === "mut";

const packet = (body: Body, node: Node): Value => givenPacket(body, node.of ?? refuse(node, "a packet that isn't named"));
const givenPacket = (body: Body, node: Node): Value => {
  const it = body.expression(node);
  return it.symbol !== undefined ? refuse(node, "a packet") : it;
};

const asGiven = (body: Body, node: Node): string => {
  const it = givenPacket(body, node);
  return it.mode === "mut" ? it.code : `&mut ${it.code}`;
};

/** Whether something is done with a packet or a connection, so that nothing else can have it at that time */
export const isUsed = (code: string, name: string) => new RegExp(`(^|[^\\w.])${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(\\.|\\b(?!\\w))`).test(code);

const handler = (body: Body, wrapper: string, lambda: Node): string => {
  const given: Value = { code: wrapper, type: "com.viaversion.viaversion.api.protocol.packet.PacketWrapper", mode: "place" };
  return `{\n${body.inline(lambda, [given], false)}\n}`;
};

const create = (body: Body, node: Call, action: Node | null): Value => {
  const type = body.expression(node.args[0]!);
  if (type.mode === "symbol") return refuse(node, "a packet of an unknown kind");
  const made = `Wrapper::new(${body.owned(type, node.args[0]!)})`;
  return own(action ? `{\nlet mut packet = ${made};\n${handler(body, "packet", action)}\npacket\n}` : made, node.t!);
};

const send = (how: string) => (body: Body, node: Call): Value => {
  const isLater = how.endsWith("_later");
  const it = packet(body, node);
  const context = body.around.context ?? refuse(node, "a connection while a step is registered");
  // Who writes it can ask the connection too
  const isMade = !isOwnPacket(it) && new RegExp(`\\b${context}\\b`).test(it.code);
  if (isMade) return nothing(`{\nlet packet = ${it.code};\n${context}.${how}(packet)${isLater ? "" : "?"};\n}`);
  if (!isOwnPacket(it)) return nothing(`${context}.${how}(${it.code})${isLater ? "" : "?"}`);
  // One that was made here, and not the one that is handled
  if (isLater && it.code !== "wrapper" && body.isLastUse(node.of!)) return nothing(`${context}.${how}(${it.code}.take())`);
  return isLater ? refuse(node, "sending the packet itself later") : nothing(`${context}.send_now(${it.code}, Direction::${how === "send_to_server" ? "Serverbound" : "Clientbound"})?`);
};

/** The type of a value in a packet: how it is written in Rust, and whether its value is an `Option` */
const ofType = (body: Body, node: Node): Value => {
  program = body.program;
  const it = body.expression(node);
  return it.symbol === "type" ? it : refuse(node, "the type of a value");
};
const TYPE = "com.viaversion.viaversion.api.type.Type";
const VIA = "com.viaversion.viaversion.";
let program: Body["program"];
const inside = (type: Value) => program.argumentsOf(type.type, TYPE)?.[0] ?? "java.lang.Object";

const part = (body: Body, node: Call, type: Value, code: string): Value => {
  const value = inside(type);
  if (body.kind(value, node) === "copy") return own(`*${code}`, value, type.optional);
  return type.optional ? { code: `${code}.as_mut()`, type: value, mode: "mut", optional: true } : { code, type: value, mode: "mut" };
};

const given = (body: Body, node: Node, type: Value): string => {
  const it = body.expression(node);
  return type.optional ? body.optionalOwned(it, node, inside(type)) : body.owned(it, node, inside(type));
};

const index = (body: Body, node: Node) => (typeof node.c === "number" ? String(node.c) : `java::index(${body.copy(node, "int")})?`);

// Tags

const NBT = "com.viaversion.nbt.tag.";
/** What a class of tags is called in the enum */
const tagKind = (type: string) => /(\w+)Tag$/.exec(simple(type))?.[1] ?? null;

const putNumber = (kind: string): Entry => (body, node) => {
  const value = body.owned(body.expression(node.args[1]!), node.args[1]!, node.sig[1]!);
  const tag = paren(body.present(body.expression(node.of!, true), node, true).code);
  const name = body.text(body.expression(node.args[0]!), node.args[0]!);
  // What is read out of the tag itself is read first
  const root = /^\W*(\w+)/.exec(tag)![1]!;
  return nothing(isUsed(value, root) && /[.(]/.test(value) ? `{\nlet given = ${value};\n${tag}.put(${name}, Tag::${kind}(given));\n}` : `${tag}.put(${name}, Tag::${kind}(${value}))`);
};

const classLiteral = (body: Body, node: Node): string => /^class (.*)$/.exec(body.expression(node).symbol ?? "")?.[1] ?? refuse(node, "a class that isn't named");

const tagOf = (code: string, type: string, optional: boolean, change: boolean): Value => {
  const kind = tagKind(type);
  if (kind === null || kind === "" || kind === "Number") return { code, type, mode: change ? "mut" : "ref", optional };
  const copy = ["Byte", "Short", "Int", "Long", "Float", "Double"].includes(kind);
  const name = kind.replace(/([a-z])([A-Z])/g, "$1_$2").toLowerCase();
  return { code: `java::${name}_tag${copy || !change ? "" : "_mut"}(${code})?`, type, mode: copy ? "own" : change ? "mut" : "ref", optional };
};

/** What is looked for in a text: another text or a character */
const part_ = (body: Body, node: Call) => {
  const it = node.args[0]!;
  if (unboxed(node.sig[0]!) !== "int") return body.text(body.expression(it), it);
  return typeof it.c === "number" ? string(String.fromCharCode(it.c)) : refuse(it, "a character that a variable has");
};

/** `ParticleData`, by the type that it is written with */
/** A particle gets something that perhaps was taken out of it */
const withArgument = (body: Body, node: Call, value: string, code: (value: string) => string): Value => {
  const particle = paren(body.present(body.expression(node.of!, true), node, true).code);
  return nothing(isUsed(value, particle) ? `{\nlet given = ${value};\n${particle}.${code("given")}\n}` : `${particle}.${code(value)}`);
};

const argument = (body: Body, node: Node, value: Node): string => {
  const type = ofType(body, node);
  const kinds: Record<string, string> = { VAR_INT: "VarInt", INT: "Int", FLOAT: "Float", DOUBLE: "Double", STRING: "Text", BLOCK_POSITION1_14: "Position" };
  const kind = kinds[type.code] ?? (type.code.endsWith(".item") ? "Item" : refuse(node, `the type ${type.code} of an argument of a particle`));
  return `Argument::${kind}(${body.owned(body.expression(value), value, inside(type))})`;
};

// Items

const component = (body: Body, node: Node): Value => {
  const it = body.expression(node);
  return it.symbol === "component" ? it : refuse(node, "a component that isn't named");
};
const componentValue = (it: Value) => typeArguments(it.type)[0]!;

export const getComponent: Entry = (body, node, change) => {
  const key = component(body, node.args[0]!);
  const type = componentValue(key);
  const items = paren(body.present(body.expression(node.of!, true), node, true).code);
  if (simple(type) === "CompoundTag" || (simple(type) === "Tag" && simple(node.t!) === "CompoundTag")) return { code: `${items}.compound(&${key.code})?`, type: `${NBT}CompoundTag`, mode: "mut", optional: true };
  if (type.endsWith("item.Item[]")) return own(`${items}.items(&${key.code})`, type, true);
  if (change && body.kind(type, node) === "object" && !type.endsWith("[]")) return refuse(node, `a change inside of a ${simple(type)} of a component`);
  const field = body.world.field(body, node, "component", key.code, key);
  return own(`${items}.value(&${key.code}, ${field.code})?${field.optional ? ".flatten()" : ""}`, type, true);
};

export const setComponent: Entry = (body, node) => {
  const key = component(body, node.args[0]!);
  const type = componentValue(key);
  const value = body.expression(node.args[1]!);
  const items = paren(body.present(body.expression(node.of!, true), node, true).code);
  if (type.endsWith("item.Item[]")) return nothing(`${items}.put_items(&${key.code}, ${body.owned(value, node.args[1]!, type)})`);
  if (simple(type) === "CompoundTag") return nothing(`${items}.put_compound(&${key.code}, ${body.owned(value, node.args[1]!, type)})`);
  const field = body.world.field(body, node, "component", key.code, key);
  return nothing(`${items}.put_value(&${key.code}, ${field.code}, &${field.optional ? body.optionalOwned(value, node.args[1]!, type) : paren(body.owned(value, node.args[1]!, type))})?`);
};

// The connection

const context = (body: Body, node: Node) => body.around.context ?? refuse(node, "a connection while a step is registered");

const tracker: Entry = (body, node) => symbol("tracker", node.t!, context(body, node));

// Steps

const TO: Record<string, string> = { register: "register", append: "append", replace: "replace" };

/** `registerClientbound` and its like */
const register = (kind: string): Entry => (body, node) => {
  if (simple(node.args[0]!.t ?? "") === "State") {
    // `packet.getId(), -1`: the client gets nothing
    if (kind === "register" && node.args.length === 4) {
      const [, from, to, action] = node.args as [Node, Node, Node, Node];
      if (from.k !== "call" || from.n !== "getId" || to.c !== -1) return refuse(node, "packets that are only numbers");
      return nothing(`registry.register_nothing(${body.copy(from.of!)}, ${body.world.handler(body, action, from.of!)})`);
    }
    if (kind === "cancel" && node.args.length === 2) {
      const from = node.args[1]!;
      return from.k === "call" && from.n === "getId" ? nothing(`registry.cancel_number(${body.copy(from.of!)})`) : refuse(node, "packets that are only numbers");
    }
    // With a state the packet stays what it is, whatever the step does with the others
    if (kind !== "register" || node.args.length !== 3) return refuse(node, `${kind} with a state`);
    const packet = node.args[1]!;
    if (!body.program.is(packet.t!, "com.viaversion.viaversion.api.protocol.packet.PacketType")) return refuse(node, "a packet that is only a number");
    return nothing(`registry.register_same(${body.copy(packet)}, ${body.world.handler(body, node.args[2]!, packet)})`);
  }
  const [from, second, third] = node.args as [Node, Node, Node | undefined];
  const packet = body.copy(from);
  if (kind === "cancel") return nothing(`registry.cancel(${packet})`);
  const isPacket = (it: Node) => body.program.is(it.t!, "com.viaversion.viaversion.api.protocol.packet.PacketType");
  const none = "|_, _| Ok(())";
  const isNone = (it: Node | undefined): it is undefined => !it || (it.k === "lit" && it.c === undefined);
  const handler = (it: Node | undefined) => (isNone(it) ? none : body.world.handler(body, it, from));
  if (kind === "register" && isNone(second) && !isNone(third)) return nothing(`registry.register_nothing(${packet}, ${body.world.handler(body, third, from)})`);
  if (!isPacket(second)) return nothing(`registry.${TO[kind]}(${packet}, ${handler(second)})`);
  if (kind === "register" && isNone(third)) return nothing(`registry.rename(${packet}, ${body.copy(second)})`);
  return kind === "register" ? nothing(`registry.register_to(${packet}, ${body.copy(second)}, ${handler(third)})`) : refuse(node, `${kind} with another packet`);
};

/** How a version writes its things, `null` for steps between versions that have no such class */
/** `new Types1_20_3()`: a class of ViaBackwards that gives what the one with the same name in the API has */
const VERSION = /^Types(1_\d+(?:_\d+)?)$/;

const versionTypes = (name: string): Entry => (body, node) => {
  const protocol = body.expression(node.of ?? { k: "id", n: "this", l: node.l });
  const method = body.world.dispatch(node, protocol.type);
  const [only] = (method?.node.body?.all ?? []) as Node[];
  if (only?.k === "return" && only.a.k === "lit") return { code: "None", type: "null", mode: "own", optional: true };
  const made = only?.k === "return" && only.a.k === "new" ? VERSION.exec(simple(only.a.o ?? only.a.t!))?.[1] : null;
  if (made && body.world.hasVersion(`TYPES_${made}`)) return symbol("version", (only!.a.o ?? only!.a.t!) as string, `TYPES_${made}`);
  if (only?.k !== "return" || only.a.k !== "sel") return refuse(node, name);
  const it = body.world.field(body, only.a, only.a.o!, only.a.n!, null);
  return body.world.hasVersion(it.code) ? it : refuse(node, `the types of ${only.a.n}`);
};

/** One of the parts of the data of a step */
const table = (name: string): Entry => (body, node) => symbol("mappings", node.t!, `${body.expression(node.of!).code || "RULES"}.data().${name}.as_ref()`.replace(").data()", ")"), true);
const mappedId = (name: string): Entry => (body, node) => {
  const it = body.expression(node.of!);
  const step = body.around.step;
  if (name === "block_states" && step && (it.code === "RULES" ? body.world.hasOwnStates(step) : body.world.hasOwnStates(step, simple(node.of!.t!)))) return own(`RULES.new_block_state(${body.copy(node.args[0]!)})`, node.t!);
  // `BackwardsMappingData` has these of its own, without the check. A `MappingData` of a step of ViaBackwards is one of them.
  const isOwn = ["items", "blocks", "attributes"].includes(name);
  if (isOwn && !body.around.step) return refuse(node, `${node.n} without a step`);
  const check = isOwn && body.around.step?.isBackwards ? "" : "valid_";
  return own(`java::${check}new_id(${it.code}${it.code.endsWith(".data()") || it.code.includes("tables::") ? "" : ".data()"}.${name}.as_ref(), ${body.copy(node.args[0]!)})?`, node.t!);
};

// What a step does with the data of entities

interface Filter { type?: string; exact?: boolean; index?: string; kind?: string; isKept?: boolean }

const EVENT = "event: &mut Event<'_, '_>";

const filter = (add: (body: Body, node: Call) => Filter): Entry => (body, node) => {
  const before = node.of ? body.expression(node.of) : null;
  return symbol("filter", node.t!, JSON.stringify({ ...(before?.symbol === "filter" ? JSON.parse(before.code) : {}), ...add(body, node) }));
};

const filtered = (write: (body: Body, node: Call, name: string) => string, also: (body: Body, node: Call) => Filter = () => ({})): Entry => (body, node) => {
  const before = body.expression(node.of!);
  if (before.symbol !== "filter") return refuse(node, "a filter that isn't written here");
  const it = { ...JSON.parse(before.code), ...also(body, node) } as Filter;
  const conditions = [
    ...(it.type ? [`event.is${it.exact ? "_exactly" : "_a"}(${it.type})`] : []), ...(it.index ? [`event.data.index == ${it.index}`] : []), ...(it.kind ? [`event.data.kind == ${it.kind}`] : []),
    ...(it.isKept === undefined ? [] : [`${it.isKept ? "" : "!"}event.keeps_type`]),
  ];
  // `TEXT_DISPLAY_22`: the type and the place that it is for
  const part = [/"(\w+)"/.exec(it.type ?? "")?.[1], it.index].filter((one) => one).join("_");
  const own = body.world.partByHand(body, node, part);
  return body.world.configure(body, node, "filter", conditions.join(" && "), (name) => (own ? `use ${own} as ${name};` : write(body, node, name)));
};

const simpleFilter = (code: (it: string) => string) => filtered((body, node, name) => `fn ${name}(${EVENT}) -> Result<(), Error> {\n${code(body.copy(node.args[0]!, "int"))}\nOk(())\n}`);

/** `buffer.readBoolean()` and its like */
const buffer = (type: string, writes: boolean): Entry => (body, node) => {
  const to = body.expression(node.of!).code;
  const java = type === "UNSIGNED_BYTE" ? "short" : type.toLowerCase();
  if (!writes) return own(`${type}.read(${to})?`, node.t!);
  return nothing(`${type}.write(${to}, &${paren(body.copy(node.args[0]!, java))})?`);
};

/** A tag and a number can be missing there, all other values always are what their type says */
const dataValue: Entry = (body, node, change) => {
  const inside = { Particle: "particle", Item: "item" }[simple(node.t!)] ?? (/^((java\.util\.List<.*\.Particle>)|.*\.Particle\[\])$/.test(node.t!) ? "particles" : null);
  if (inside) {
    // Java gives the object itself, so whoever changes it changes the data
    const of = paren(body.expression(node.of!, change).code);
    return { code: `java::data_${inside}${change ? "_mut" : ""}(${change ? "&mut " : "&"}${of}.value)?`, type: node.t!, mode: change ? "mut" : "ref", optional: inside === "item" && !change };
  }
  if (/^(int|java\.lang\.Integer)$/.test(node.t!)) return own(`java::data_number(&${paren(body.expression(node.of!).code)}.value)?`, node.t!, true);
  const value = `&${paren(body.expression(node.of!).code)}.value`;
  if (simple(node.t!) === "BlockPosition") return own(`java::data::<Option<BlockPosition>>(${value})?`, node.t!, true);
  if (simple(node.t!) === "CompoundTag") return own(`java::data_compound(${value})?`, node.t!, true);
  if (simple(node.t!) === "Tag") return own(`java::data_tag(${value})?`, node.t!, true);
  if (simple(node.t!) === "JsonElement") return change ? { code: `java::data_json_mut(&mut ${paren(body.expression(node.of!, true).code)}.value)?`, type: node.t!, mode: "mut", optional: true } : own(`java::data_json(${value})?`, node.t!, true);
  if (simple(node.t!) === "ResolvableProfile") return own(`java::data_as(${value}, &crate::item::components::RESOLVABLE_PROFILE, ${body.world.field(body, node, `${VIA}api.type.Types`, "RESOLVABLE_PROFILE", null).code})?`, node.t!, true);
  const known = body.world.types.of(node.t!);
  return own(`java::data${isText(node.t) ? "::<String>" : known?.kind === "copy" ? `::<${known.rust}>` : ""}(${value})?`, node.t!);
};

/** A field of a value whose type is written by hand */
const fieldOf = (body: Body, node: Call, name: string, change: boolean, optional: boolean): Value =>
  ({ code: `${paren(body.present(body.expression(node.of!, change), node, change).code)}.${name}`, type: node.t!, mode: "place", optional });

const constants = (body: Body, node: Node): string => {
  const it = body.expression(node);
  return it.symbol === "constants" ? it.code : refuse(node, "a set or a map that isn't known here");
};

const isConstants = (body: Body, node: Node): boolean => body.expression(node).symbol === "constants";

/** The texts of a stream of constants */
const known = (body: Body, node: Node): string[] | null => {
  const listed = (it: Node): string[] | null => {
    const init = (it.k === "id" || it.k === "sel" ? body.program.classes.get(erased(it.o ?? body.around.of.name))?.fields.get(it.n!)?.init : it) as Node | undefined;
    const all = (init?.k === "array" ? init.values : init?.k === "call" && init.n === "of" ? init.args : []) as Node[];
    return all.length > 0 && all.every((one) => typeof one.c === "string") ? all.map((one) => one.c as string) : null;
  };
  if (node.k !== "call") return null;
  if (node.n === "stream" && simple(node.o ?? "") === "Arrays") return listed(node.args[0]!);
  const [before, lambda] = [node.n === "filter" ? known(body, node.of!) : null, node.args[0]];
  if (!before || lambda?.k !== "lambda") return null;
  let test = lambda.body as Node;
  const isNot = test.k === "un" && test.op === "!";
  if (isNot) test = test.a;
  const names = test.k === "call" && test.n === "contains" && test.args[0]?.n === lambda.params[0].n ? listed(test.of!) : null;
  return names && before.filter((it) => names.includes(it) !== isNot);
};

const isInverse = (it: Node): boolean => it.k === "call" && it.n === "inverse" && simple(it.o ?? "") === "BiMap";

/** Which entity another one stands for, and which one that is: the first fields of a `Replacement` */
export const replaced = (body: Body, node: Node): string => (node.args as Node[]).map((it) => body.expression(it).code).join(", by: ");

/** What a map of primitive values gives when it has nothing: 0, or what its class has told it */
const absent = (body: Body, map: Node): string => {
  const of = body.world.program.classes.get(erased(map.o ?? ""));
  const field = of?.fields.get(map.n ?? "");
  if (!of || !field) return refuse(map, `what ${map.n} gives when it has nothing`);
  const told = [...walk(of.node)].filter((it) => it.k === "call" && it.n === "defaultReturnValue" && it.of?.n === field.n && it.args.length === 1).map((it) => (it.args[0] as Node).c);
  if (told.length > 1 || (told.length === 1 && typeof told[0] !== "number")) return refuse(map, `what ${map.n} gives when it has nothing`);
  return String(told[0] ?? 0);
};

const hiddenLevels = (body: Body, node: Node): Value => {
  const all = [...walk({ k: "all", l: node.l, all: node.args } as Node)].filter((it) => it.k === "lit").map((it) => it.c);
  if (all.length === 0 || all.some((it) => typeof it !== "number")) return refuse(node, "enchantments that aren't written here");
  return body.world.configure(body, node, "legacy hidden levels", all.join(", "), () => "");
};

const legacySound = (body: Body, node: Node, isAdded: boolean): Value => {
  const [id, to, pitch] = (node.args as Node[]).map((it) => body.copy(it));
  return body.world.configure(body, node, "legacy sound", `rewriter::legacy_sounds::Sound { id: ${id}, new: ${to ?? -1}, is_added: ${isAdded}, pitch: ${isAdded ? `Some(${pitch ?? "-1.0"})` : "None"} }`, () => "");
};

const mapGet: Entry = (body, node, change) => {
  const found = entryOf(body, node, change);
  if (!found.optional || node.t !== "int" || !/2Int\w*Map$/.test(simple(node.of!.t!))) return found;
  return own(`${found.code}.unwrap_or(${absent(body, node.of!)})`, "int");
};

const entryOf = (body: Body, node: Call, change: boolean): Value => {
  const [map, key] = [node.of!, node.args[0]!];
  const types = entry(map.t!);
  if (!types) return refuse(node, `an entry of a ${simple(map.t!)}`);
  // `(inverse ? map.inverse() : map).get(name)`
  if (map.k === "cond" && [map.a as Node, map.b as Node].every((it) => isInverse(it) || isConstants(body, it))) return body.expression({ ...map, t: node.t!, a: { ...node, of: map.a }, b: { ...node, of: map.b } });
  // Beside a map that is a function by hand there is one for the way back
  if (isInverse(map)) {
    const it = body.expression(map.of!);
    if (it.symbol === "by hand") return own(`${it.code}_back(${isText(key.t) ? body.text(body.expression(key), key) : body.copy(key, types[0])})`, types[1], true);
  }
  if (isInverse(map) && !isText(key.t)) return { code: `java::key_of(${constants(body, map.of!)}, ${body.copy(key, "int")})`, type: types[1], mode: "ref", optional: true };
  if (isInverse(map)) return own(`java::find_key(${constants(body, map.of!)}, ${body.text(body.expression(key), key)})`, types[1], true);
  const [name, value] = types;
  const filled_ = body.expression(map);
  if (filled_.symbol === "translations") return own(`java::translation(RULES, ${body.text(body.expression(key), key)})`, value, true);
  if (filled_.symbol === "by hand" && node.sig![0] === "java.lang.Object") {
    const it = body.expression(key);
    if (it.optional) return own(isText(it.type) ? `${body.optionalText(it)}.and_then(${filled_.code})` : `${body.optionalOwned(it, key, it.type)}.and_then(${filled_.code})`, value, true);
  }
  if (filled_.symbol === "by hand") return own(`${filled_.code}(${isText(key.t) ? body.text(body.expression(key), key) : body.copy(key, name)})`, value, body.kind(value, node) !== "copy");
  if (!isConstants(body, map)) {
    const code = `${filled(body, node, change)}.get${change ? "_mut" : ""}(${keyOf(body, key, name)})`;
    if (body.kind(value, node) === "copy") return own(`${code}.copied()`, value, true);
    return { code, type: value, mode: change ? "mut" : "ref", optional: true };
  }
  if (isText(key.t)) {
    const it = body.expression(key);
    const code = it.optional ? `${body.optionalText(it)}.and_then(|it| java::find(${constants(body, map)}, it))` : `java::find(${constants(body, map)}, ${body.text(it, key)})`;
    return { code, type: value, mode: isText(value) ? "ref" : "own", optional: true };
  }
  return { code: `java::find(${constants(body, map)}, ${body.copy(key, "int")})${unboxed(value) === "char" ? ".map(|it| it as u16)" : ""}`, type: value, mode: isText(value) ? "ref" : "own", optional: true };
};

const processText: Entry = (body, node) => {
  const given = node.of ? body.expression(node.of) : null;
  // A rewriter of its own, which is written by hand
  if (given?.code.startsWith("crate::by_hand::")) return nothing(`rewriter::text::process_json(${given.code}, ${context(body, node)}, ${body.argument(node.args[1]!, node.sig![1]!, true, true)})?`);
  return processTextOfStep(body, node, false);
};
const processTextOfStep: Extract<Entry, Function> = (body, node) => isText(node.sig![1]!) ? own(`rewriter::text::process_json_text(RULES, ${context(body, node)}, ${body.text(body.expression(node.args[1]!), node.args[1]!)})?`, node.t!) : nothing(`rewriter::text::${body.around.step?.protocol.methods.some((it) => it.name === "getComponentRewriter") ? "process_text" : "process_json"}(RULES, ${context(body, node)}, ${body.argument(node.args[1]!, node.sig![1]!, true, true)})?`);

/** An item that is changed and given back: the same one where somebody has it, or one that only goes through this */
const changedItem = (direction: "client" | "server"): Entry => (body, node) => {
  const how = node.of?.n === "super" ? "base_to" : "to";
  const code = (context: string, item: string) => `rewriter::item::${how}_${direction}(RULES, ${context}, ${item}${direction === "client" ? ", false" : ""})?`;
  const it = body.expression(node.args[1]!, true);
  const change = context(body, node);
  const step = body.around.step ?? refuse(node, "an item of an unknown step");
  const isNull = body.world.hasNullItems(step, direction);
  if (isNull && it.mode !== "own" && isStatement(node)) {
    // Whoever has it doesn't get the new object that Java makes of some
    const isAnother = step.isBackwards && direction === "client" && !node.isKept && ![...body.program.family(erased(node.o ?? ""))].some((it) => it.simple === "LegacyBlockItemRewriter");
    if (isAnother && how === "base_to") return refuse(node, "an item that is another one afterwards");
    const change = (item: string) => (isAnother ? `rewriter::tagged_item::to_client_and_forget(RULES, ${context(body, node)}, ${item})?` : code(context(body, node), item));
    if (!it.optional) return nothing(change(body.changeable(it, node.args[1]!)));
    return nothing(`if let Some(item) = ${it.mode !== "mut" ? `${paren(it.code)}.as_mut()` : it.of ? `${it.code}.as_deref_mut()` : it.code} {\n${change("item")};\n}`);
  }
  if (it.optional || isNull || node.args[1]!.isReplaced) {
    const item = node.args[1]!.isReplaced && it.mode === "mut" ? (it.optional ? `${paren(it.code)}.map(std::mem::take)` : `std::mem::take(${it.code})`) : node.args[1]!.isReplaced && it.mode === "place" ? (it.optional ? `${it.code}.take()` : `std::mem::take(&mut ${it.code})`) : body.optionalOwned(it, node.args[1]!, node.t!).replace(/^Some\((.*)\)$/s, "$1");
    const given = it.optional ? `${paren(item)}.${body.world.hasNullItems(step, direction === "client" ? "server" : "client") ? "unwrap_or_else(Item::hole)" : "unwrap_or_default()"}` : item;
    return own(`{\nlet mut item = ${given};\n${code(change, "&mut item")};\n${isNull ? "item.or_nothing()" : "item"}\n}`, node.t!, isNull);
  }
  if (it.mode !== "own" && isStatement(node)) return nothing(code(change, body.changeable(it, node.args[1]!)));
  if (it.mode !== "own") return own(`{\n${code(change, body.changeable(it, node.args[1]!))};\n${body.owned(body.expression(node.args[1]!), node.args[1]!)}\n}`, node.t!);
  return own(`{\nlet mut item = ${body.owned(it, node.args[1]!)};\n${code(change, "&mut item")};\nitem\n}`, node.t!);
};

/** `$0` of a map or a set that somebody fills while the program runs */
const filled = (body: Body, node: Node, change: boolean) => {
  const it = body.expression(node.of!, change);
  return it.symbol === "constants" ? refuse(node, "a change of something that never changes") : paren(body.present(it, node, change).code);
};
const keyOf = (body: Body, node: Node, type: string) => isText(type) ? body.text(body.expression(node), node) : `&${paren(body.owned(body.expression(node), node, type))}`;

/** `set.contains(&key)`. If both are asked from the connection the key comes first. */
const withKey = (place: string, does: string, key: string, rest = "") =>
  /\bcontext\b/.test(place) && /^&.*\bcontext\b/.test(key) ? `{\nlet key = ${key.slice(1)};\n${place}.${does}(&key)${rest}\n}` : `${place}.${does}(${key})${rest}`;

const mapEntries = (of: string): [string, Entry][] => Object.entries({
  "put/2": (body, node) => {
    const [key, value] = entry(node.of!.t!)!;
    return nothing(`${filled(body, node, true)}.put(${body.owned(body.expression(node.args[0]!), node.args[0]!, key)}, ${body.owned(body.expression(node.args[1]!), node.args[1]!, value)})?`);
  },
  "getOrDefault/2": (body, node) => {
    const [key, value] = entry(node.of!.t!)!;
    if (body.kind(value, node) !== "copy") {
      if (isConstants(body, node.of!)) return refuse(node, "a value in the place of a missing one");
      // `null` can stand in the place of a missing one too
      const other = body.expression(node.args[1]!);
      if (other.optional) return own(`${filled(body, node, false)}.get(${keyOf(body, node.args[0]!, key)}).cloned().or(${other.mode === "ref" ? `${paren(other.code)}.map(Into::into)` : `${paren(other.code)}.clone()`})`, value, true);
      return own(`${filled(body, node, false)}.get(${keyOf(body, node.args[0]!, key)}).cloned().unwrap_or(${body.owned(body.expression(node.args[1]!), node.args[1]!, value)})`, value);
    }
    const found = isConstants(body, node.of!) ? entryOf(body, node, false).code : `${filled(body, node, false)}.get(${keyOf(body, node.args[0]!, key)}).copied()`;
    return own(`${found}.unwrap_or(${body.copy(node.args[1]!, value)})`, value);
  },
  // The new value doesn't depend on the key
  "computeIfAbsent/2": (body, node) => {
    const [key, value] = entry(node.of!.t!)!;
    const [given, made] = node.args as [Node, Node];
    const lambda = made.k === "lambda" && ["new", "array"].includes(made.body.k) && ![...walk(made.body)].some((it) => it.k === "id") ? (made.body as Node) : refuse(node, "a value for a key that isn't there");
    return { code: `${filled(body, node, true)}.or_put(${body.owned(body.expression(given), given, key)}, ${body.owned(body.expression(lambda), lambda, value)})?`, type: value, mode: "mut" };
  },
  "remove/1": (body, node) => own(withKey(filled(body, node, true), "remove", keyOf(body, node.args[0]!, entry(node.of!.t!)![0])), node.t!, true),
  "size/0": "$0.len() as i32",
  "isEmpty/0": "$0.is_empty()",
  "clear/0": "*$0.clear()",
  "get/1": mapGet,
  "getInt/1": mapGet,
  "forEach/1": forEachPair,
  "containsKey/1": (body, node, change) => own(isConstants(body, node.of!) ? `${entryOf(body, node, change).code}.is_some()` : withKey(filled(body, node, false), "contains", keyOf(body, node.args[0]!, entry(node.of!.t!)![0])), "boolean"),
  // The one of numbers and objects is only there for items, see below
} as Record<string, Entry>).filter(([name]) => name !== "computeIfAbsent/2" || of !== "Int2ObjectMap").map(([name, it]) => [`${of}.${name}`, it]);

const forEachPair: Entry = (body, node) => {
  const [key, value] = entry(node.of!.t!)!.map((type, index) => ({ code: ["key", "value"][index]!, type, mode: "ref" as const }));
  for (const it of [key!, value!]) if (isText(it.type)) it.code += ".as_str()";
  return nothing(`for (key, value) in ${filled(body, node, false)}.entries()? {\n(|| -> Result<(), Error> ${body.function(node.args[0]!, [key!, value!], "void")})()?;\n}`);
};

/** `keys.stream().map(StructuredDataKey::identifier).toList()` */
const namesOf = (body: Body, node: Node): string | null => {
  const [map, stream] = [node.of as Node | undefined, node.of?.of as Node | undefined];
  if (node.k !== "call" || node.n !== "toList" || map?.n !== "map" || stream?.n !== "stream") return null;
  const key = map.args[0] as Node;
  return key.k === "ref" && key.n === "identifier" && simple(key.o ?? "") === "StructuredDataKey" ? `${paren(body.expression(stream.of!).code)}.iter().map(|it| it.name)` : null;
};

const setEntries = (of: string): [string, Entry][] => Object.entries({
  "add/1": (body, node) => own(`${filled(body, node, true)}.add(${body.owned(body.expression(node.args[0]!), node.args[0]!, element(node.of!.t!))})?`, "boolean"),
  "remove/1": (body, node) => own(`${filled(body, node, true)}.remove(${keyOf(body, node.args[0]!, element(node.of!.t!))})`, "boolean"),
  "contains/1": contains,
  "containsAll/1": (body, node) => own(`${namesOf(body, node.args[0]!) ?? `${body.expression(node.args[0]!).code}.iter()`}.all(|it| ${paren(body.present(body.expression(node.of!), node, false).code)}.contains(it))`, "boolean"),
  "size/0": "$0.len() as i32",
  "isEmpty/0": "$0.is_empty()",
  "clear/0": "*$0.clear()",
} as Record<string, Entry>).map(([name, it]) => [`${of}.${name}`, it]);

const contains: Entry = (body, node) => {
  const [set, key] = [node.of!, node.args[0]!];
  // Java may say less about the type than what is known here
  const type = isList(set.t!) && !isText(element(set.t!)) && !isConstants(body, set) ? body.expression(set).type : set.t!;
  if (!isConstants(body, set) && isList(type) && isText(element(type))) return own(`${paren(body.present(body.expression(set), node, false).code)}.iter().any(|it| it == ${body.text(body.expression(key), key)})`, "boolean");
  if (!isConstants(body, set)) return own(`${paren(body.present(body.expression(set), node, false).code)}.contains(${keyOf(body, key, element(set.t!))})`, "boolean");
  return own(`java::is_one_of(${constants(body, set)}, ${isText(key.t) ? body.text(body.expression(key), key) : body.copy(key, "int")})`, "boolean");
};

const removeIf: Entry = (body, node) => {
  const of = node.of!;
  if (of.k === "call" && of.n === "getValue" && simple(of.of?.t ?? "") === "ListTag") {
    const list = body.changeable(body.expression(of.of!, true), of.of!);
    const how = ({ StringTag: "remove_strings", CompoundTag: "remove_compounds" } as Record<string, string>)[simple(element(of.of!.t!))] ?? refuse(node, "Collection.removeIf of a list of this kind");
    return nothing(`java::${how}(${list}, |value| ${body.function(node.args[0]!, [{ code: "value", type: element(of.of!.t!), mode: "ref" }], "boolean")})?`);
  }
  if (/^(Hash|Linked|Int|Long)*(Open)?(Hash)?Set$/.test(simple(of.t!)) && of.k !== "call") {
    const set = body.changeable(body.expression(of, true), of);
    const type = element(of.t!);
    return nothing(`java::remove_from_set(${set}, |value| ${body.function(node.args[0]!, [{ code: "value", type, mode: "ref" }], "boolean")})?`);
  }
  const pair = of.k === "call" && /^(entrySet|int2IntEntrySet|values)$/.test(of.n!) ? entry(of.of!.t!) : null;
  if (pair) {
    const map = body.changeable(body.expression(of.of!, true), of.of!);
    const given: Value = of.n === "values" ? { code: "value", type: pair[1], mode: "ref" } : { code: "entry", type: `java.util.Map.Entry<${pair.join(",")}>`, mode: "symbol", symbol: "pair" };
    const names = of.n === "values" ? "_, value" : "entry_key, entry_value";
    return own(`java::remove_from_map(${map}, |${names}| ${body.function(node.args[0]!, [given], "boolean")})?`, "boolean");
  }
  if (of.k === "call" && of.n === "entrySet" && simple(of.of?.t ?? "") === "CompoundTag") {
    const from = body.changeable(body.expression(of.of!, true), of.of!);
    return nothing(`java::remove_if(${from}, |entry_value| ${body.function(node.args[0]!, [{ code: "entry", type: element(of.t!), mode: "symbol", symbol: "entry" }], "boolean")})?`);
  }
  if (of.k !== "call" || of.n !== "values" || simple(of.of?.t ?? "") !== "CompoundTag") return refuse(node, "Collection.removeIf of something else than the values of a tag");
  const from = body.changeable(body.expression(of.of!, true), of.of!);
  return nothing(`java::remove_if(${from}, |value| ${body.function(node.args[0]!, [{ code: "value", type: `${NBT}Tag`, mode: "ref" }], "boolean")})?`);
};

const entryValue: Entry = (body, node, change) => {
  const it = body.expression(node.of!);
  if (it.symbol === "entry") return tagEntryValue(body, node, change);
  const type = typeArguments(it.type)[1]!;
  return change ? refuse(node, "a change of a value in a map") : { code: `${it.code}_value${isText(type) && !it.static ? ".as_str()" : ""}`, type, mode: "ref" };
};
const tagEntryValue = (body: Body, node: Call, change: boolean): Value => ({ code: `${body.expression(node.of!).code}_value`, type: `${NBT}Tag`, mode: change ? "mut" : "ref" });

const dataHandler = (body: Body, lambda: Node, name: string): string => body.separate(name, EVENT, lambda, [
  symbol("event", lambda.params?.[0]?.t, "event"), { code: "event.data", type: "com.viaversion.viaversion.api.minecraft.entitydata.EntityData", mode: "place" },
], "event.context");

const COMPOUND = `com.viaversion.nbt.tag.CompoundTag`;

/** `dataTypeMapper()`, which collects ids of types before it does something */
interface TypeMapper extends Record<TypeList, string[]> { of?: string }
type TypeList = "added" | "removed" | "skipped";

/** The version of a type of data like `entityDataTypes.wolfVariantType` */
const versionOf = (body: Body, type: Node): string => (type.k === "sel" ? body.expression(type.of ?? type.a).code : "");

const typeMapper = (key: TypeList): Entry => (body, node) => {
  const before = JSON.parse(body.expression(node.of!).code) as TypeMapper;
  const of = key === "added" ? before.of : versionOf(body, node.args[0]!);
  return symbol("type mapper", node.t!, JSON.stringify({ ...before, [key]: [...before[key], body.copy(node.args[0]!)], of }));
};

/** The rewriter of texts of a step reads and writes them as JSON or as tags */
const isJson = (body: Body, it: Value) => !body.world.readsTags(it.symbol === "this" ? (body.around.dynamic ?? it.type) : it.type, body.around.step);

/** What a step says about tags while it registers its packets or after its data are there */
/** A handler that another one calls at its end or in its middle */
const handled = (body: Body, node: Node, code: string): Value => {
  if (/^[\w:]+$/.test(code)) return nothing(`${code}(wrapper, ${context(body, node)})?`);
  const inside = /^\|wrapper, (_|context)\| \{\n([\s\S]*;)\nOk\(\(\)\)\n?\}$/.exec(code);
  if (!inside || inside[2]!.includes("return ") || (inside[1] === "context" && context(body, node) !== "context")) return refuse(node, "a handler that stops on its own");
  return nothing(`{\n${inside[2]}\n}`);
};

/** The class that something in a variable really has: `CommandRewriter<...> it = new CommandRewriter1_19(this)` */
const madeAs = (body: Body, node: Node): string => {
  const made = body.variables.get(node)?.node.init as Node | undefined;
  return made?.k === "new" ? (made.body?.n ?? erased(made.o ?? made.t!)) : erased(node.t!);
};

/** The numbers of an array that a loop fills: `for (int i = 0; i < x.length; i++) x[i] = i + 1;` */
const counted = (body: Body, node: Node): number[] | null => {
  const it = node.k === "id" ? body.variables.get(node) : null;
  const size = it?.node.init?.k === "array" && !it.node.init.values ? it.node.init.sizes?.[0]?.c : undefined;
  if (typeof size !== "number" || size > 1024) return null;
  const all = (body.around.of.methods.flatMap((one) => (one.node.body ? [...walk(one.node.body)] : [])) as Node[]).filter((one) => one.k === "for" && [...walk(one)].some((id) => id.k === "id" && body.variables.get(id) === it));
  const only = all.length === 1 ? JSON.stringify(all[0], (key, value) => (["l", "e", "t", "s", "o", "sig", "loops", "lambdas", "static"].includes(key) ? undefined : value)) : "";
  const known = `{"k":"for","init":[{"k":"var","n":"i","init":{"k":"lit","c":0}}],"while":{"k":"bin","op":"<","a":{"k":"id","n":"i"},"b":{"k":"sel","n":"length","of":{"k":"id","n":"${node.n}"}}},"next":[{"k":"do","a":{"k":"un","op":"x++","a":{"k":"id","n":"i"}}}],"body":{"k":"block","all":[{"k":"do","a":{"k":"assign","a":{"k":"at","a":{"k":"id","n":"${node.n}"},"i":{"k":"id","n":"i"}},"b":{"k":"bin","op":"+","a":{"k":"id","n":"i"},"b":{"k":"lit","c":1}}}}]}}`;
  return only === known ? Array.from({ length: size }, (_, index) => index + 1) : refuse(node, "an array that is filled in another way");
};

const tagChange = (list: string, kinds: string[], more = "") => (body: Body, node: Call, _: boolean): Value => {
  const parts = kinds.map((kind, index) => {
    const it = node.args[index]!;
    if (kind === "type") return body.copy(it);
    if (kind === "ids") {
      const ids = (node.args.slice(index) as Node[]).flatMap((one): (number | Node)[] => (one.k === "array" ? (one.values as Node[]) : (counted(body, one) ?? [one]))).map((one) => (typeof one === "number" ? one : typeof one.c === "number" ? one.c : refuse(one, "ids of a tag that aren't written here")));
      return `&[${ids.join(", ")}]`;
    }
    if (typeof it.c !== "string") return refuse(it, "the name of a tag that isn't written here");
    return JSON.stringify(kind === "name" ? it.c.replace(/^(minecraft)?:/, "") : it.c);
  });
  const code = parts.join(", ") + more;
  return body.world.configure(body, node, "tags", `${list} ${parts.length > 1 ? `(${code})` : code}`, () => "");
};

/** `(Number) data.getValue()` */
const numberIn = (body: Body, node: Call): string => {
  const from = (node.of!.k === "cast" ? node.of!.a : node.of!) as Node;
  if (from.k !== "call" || !/^(getValue|value)$/.test(from.n!) || simple(from.o ?? "") !== "EntityData") return refuse(node, "a number of any kind");
  return `&${paren(body.expression(from.of!).code)}.value`;
};

/** Notes where an entity is, for `EntityPositionHandler` */
const positioned = (body: Body, node: Call, entity: Node | null, given: Node[]): Value => {
  const wrapper = packet(body, { ...node, of: node.args[0]! } as Call).code;
  const at = ["x", "y", "z"].map((it, index) => `${it}: ${body.copy(given[index]!, "double")}`).join(", ");
  const id = entity ? body.copy(entity, "int") : `*${wrapper}.get(VAR_INT, 0)?`;
  return nothing(`let entity = ${id};\nrewriter::position::cache(${context(body, node)}, entity, rewriter::position::Position { ${at} }, ${given.slice(3).map((it) => body.copy(it)).join(", ")})`);
};

/** Only constants say which version they are of */
const idOfEntity: Entry = (body, node) => {
  const { code } = body.expression(node.of!);
  const of = /^entity_type!\((\w+), /.exec(code)?.[1] ?? body.world.onlyEntities(body.around.of) ?? refuse(node, "the id of an entity of an unknown version");
  return own(`tables::${of}.id(${code})`, "int");
};

const identities = new Map<string, Node>();
const identity = (type: string): Node => {
  const known = identities.get(type);
  if (known) return known;
  const parameter: Node = { k: "var", l: 0, n: "it", t: type, s: "parameter" };
  const made: Node = { k: "lambda", l: 0, n: "identity", params: [parameter], body: { k: "id", l: 0, n: "it", t: type, s: "parameter" } };
  identities.set(type, made);
  return made;
};

export const API: Record<string, Entry> = {
  "EntityRewriter.filter/0": filter(() => ({})),
  "EntityDataFilter.Builder.type/1": filter((body, node) => ({ type: body.copy(node.args[0]!) })),
  "EntityDataFilter.Builder.exactType/1": filter((body, node) => ({ type: body.copy(node.args[0]!), exact: true })),
  "EntityDataFilter.Builder.index/1": filter((body, node) => ({ index: body.copy(node.args[0]!) })),
  "EntityDataFilter.Builder.dataType/1": filter((body, node) => {
    const kind = body.copy(node.args[0]!);
    const kept = body.world.keptTypes.get(body.around.step!);
    if (!kept?.ids.includes(kind)) return { kind };
    // The same number is another type in the other version
    const of = versionOf(body, node.args[0]!) || refuse(node, "a type of data of an unknown version");
    return { kind, isKept: of === kept.of };
  }),
  "EntityDataFilter.Builder.handler/1": filtered((body, node, name) => dataHandler(body, node.args[0]!, name)),
  "EntityDataFilter.Builder.mapDataType/1": filtered((body, node, name) => {
    const given: Value = { code: "event.data.kind", type: "int", mode: "own" };
    const code = body.function(node.args[0]!, [given], "int");
    return `fn ${name}(${EVENT}) -> Result<(), Error> {\nlet kind = (|| -> Result<i32, Error> ${code.startsWith("{") ? code : `{\n${code}\n}`})()?;\nrewriter::entity_data::set_kind(RULES, event.data, kind)\n}`;
  }),
  // A type that isn't there is a mistake of whoever has sent it
  "EntityDataTypes1_12.byId/1": (body, node) => own(`rewriter::entity_data::known_kind(RULES, ${body.copy(node.args[0]!)})?`, "com.viaversion.viaversion.api.minecraft.entitydata.EntityDataType"),
  "AbstractEntityDataTypes.byId/1": (body, node) => own(`rewriter::entity_data::known_kind(RULES, ${body.copy(node.args[0]!)})?`, "com.viaversion.viaversion.api.minecraft.entitydata.EntityDataType"),
  "EntityDataFilter.Builder.cancel/1": filtered((_, __, name) => `fn ${name}(${EVENT}) -> Result<(), Error> {\nevent.cancel();\nOk(())\n}`, (body, node) => ({ index: body.copy(node.args[0]!) })),
  "new EntityScaleHelper/2": (body, node) => symbol("scale helper", node.t!, body.copy(node.args[1]!)),
  "EntityScaleHelper.addBabyScale/3": (body, node) => {
    const helper = body.expression(node.of!);
    if (helper.symbol !== "scale helper") return refuse(node, "a helper that isn't made here");
    const [type, scale, index] = [body.copy(node.args[0]!), body.copy(node.args[1]!, "float"), body.copy(node.args[2]!, "int")];
    return body.world.configure(body, node, "filter", `event.is_a(${type}) && event.data.index == ${index}`, (name) =>
      `fn ${name}(${EVENT}) -> Result<(), Error> {\nrewriter::entity_data::scale_baby(RULES, event, ${helper.code}, ${scale})\n}`);
  },
  "EntityDataFilter.Builder.toIndex/1": simpleFilter((it) => `event.data.index = ${it};`),
  "EntityDataFilter.Builder.addIndex/1": simpleFilter((it) => `event.add_index(${it});`),
  "EntityDataFilter.Builder.removeIndex/1": simpleFilter((it) => `event.remove_index(${it});`),
  "EntityRewriter.registerEntityDataTypeHandler/7": (body, node) => {
    // What is written for these types is the same for all versions
    const names = ["item", "block_state", "optional_block_state", "particle", "particles", "text", "optional_text"];
    const types = node.args.map((it, index) => `${names[index]}: ${it.k === "lit" && it.c === undefined ? "None" : `Some(${body.copy(it)})`}`);
    return body.world.configure(body, node, "filter", "", (name) =>
      `fn ${name}(${EVENT}) -> Result<(), Error> {\nrewriter::entity_data::change(RULES, event, &rewriter::entity_data::Changing { ${types.join(", ")} })\n}`);
  },
  // The same with fewer types
  "EntityRewriter.registerEntityDataTypeHandler/5": (body, node, change) => {
    const none: Node = { k: "lit", l: node.l, t: "null" };
    return (API["EntityRewriter.registerEntityDataTypeHandler/7"] as Extract<Entry, Function>)(body, { ...node, args: [...node.args, none, none] }, change);
  },
  // How ViaBackwards has it
  "EntityRewriterBase.registerEntityDataTypeHandler/6": (body, node, change) => {
    const none: Node = { k: "lit", l: node.l, t: "null" };
    const [item, state, optionalState, particle, text, optionalText] = node.args as Node[];
    return (API["EntityRewriter.registerEntityDataTypeHandler/7"] as Extract<Entry, Function>)(body, { ...node, args: [item!, state!, optionalState!, particle!, none, text!, optionalText!] }, change);
  },
  "EntityRewriter.registerEntityDataTypeHandler/3": (body, node, change) => {
    const none: Node = { k: "lit", l: node.l, t: "null" };
    const [item, state, particle] = node.args as [Node, Node, Node];
    return (API["EntityRewriter.registerEntityDataTypeHandler/7"] as Extract<Entry, Function>)(body, { ...node, args: [item, none, state, particle, none, none, none] }, change);
  },
  "EntityRewriter.dataTypeMapper/0": (_, node) => symbol("type mapper", node.t!, JSON.stringify({ added: [], removed: [], skipped: [] })),
  "EntityDataFilter.DataTypeMapper.added/1": typeMapper("added"),
  "EntityDataFilter.DataTypeMapper.removed/1": typeMapper("removed"),
  "EntityDataFilter.DataTypeMapper.skip/1": typeMapper("skipped"),
  "EntityDataFilter.DataTypeMapper.register/0": (body, node) => {
    const { added, removed, skipped, of } = JSON.parse(body.expression(node.of!).code) as TypeMapper;
    if (of !== undefined && body.around.step) body.world.keptTypes.set(body.around.step, { ids: [...removed, ...skipped], of });
    // Java sorts them, too: it begins with the highest removed one and with the lowest added one
    const sorted = (it: string[]) => it.map((one) => (/^\d+$/.test(one) ? Number(one) : refuse(node, `the type ${one}, which isn't a number`))).sort((a, b) => a - b);
    const lists = [sorted(added), sorted(removed).reverse(), sorted(skipped)].map((it) => `&[${it.join(", ")}]`).join(", ");
    return body.world.configure(body, node, "filter", "", (name) => `fn ${name}(${EVENT}) -> Result<(), Error> {\nrewriter::entity_data::map_type(RULES, event, ${lists})\n}`);
  },
  "EntityDataHandlerEvent.index/0": "$0.data.index",
  "EntityDataHandlerEvent.setIndex/1": "$0.data.index = $1",
  "EntityDataHandlerEvent.cancel/0": "$0.cancel()",
  "EntityDataHandlerEvent.cancelled/0": "$0.is_cancelled",
  "EntityDataHandlerEvent.entityId/0": "$0.entity",
  "EntityDataHandlerEvent.entityType/0": "$0.of_type -> own?",
  "EntityDataHandlerEvent.data/0": (body, node) => ({ code: `${body.expression(node.of!).code}.data`, type: node.t!, mode: "place" }),
  "EntityDataHandlerEvent.user/0": (body, node) => symbol("user", node.t!, `${body.expression(node.of!).code}.context`),
  "EntityDataHandlerEvent.trackedEntity/0": (body, node) => symbol("tracked", node.t!, `${body.expression(node.of!).code}.context|${body.expression(node.of!).code}.entity`, true),
  "EntityDataHandlerEvent.dataAtIndex/1": "$0.others.at($1, $0.extra)? -> mut?",
  "EntityDataType.typeId/0": (body, node) => own(body.copy(node.of!), "int"),
  "EntityDataHandlerEvent.hasExtraData/0": "$0.has_extra()",
  "EntityDataHandlerEvent.createExtraData/1": "$0.extra.push($1o)",
  "EntityData.setId/1": (body, node) => nothing(`${body.expression(node.of!, true).code}.index = ${body.copy(node.args[0]!)}`),
  "EntityData.dataType/0": (body, node) => (body.startsAs(node.of!, "dataAtIndex") ? own(`java::new_kind(${body.shared(body.present(body.expression(node.of!), node, false), node)})`, node.t!) : body.template("$0.kind", node, false)),
  "EntityData.setDataType/1": (body, node) => {
    const [data, kind] = [body.expression(node.of!, true).code, body.copy(node.args[0]!)];
    const set = (kind: string) => `rewriter::entity_data::set_kind(RULES, &mut ${data}, ${kind})?`;
    return nothing(/^\w+$/.test(kind) ? set(kind) : `{\nlet kind = ${kind};\n${set("kind")}\n}`);
  },
  "EntityData.setValue/1": (body, node) => {
    const [to, given] = [body.expression(node.of!, true).code, node.args[0]!];
    // The item that it already has
    const item = given.k === "call" ? /^handleItemTo(Client|Server)$/.exec(given.n!) : null;
    const from = item && (given.args[1].k === "cast" ? (given.args[1].a as Node) : null);
    if (item && from?.k === "call" && from.n === "getValue" && from.of?.k === "id" && node.of!.k === "id" && from.of.n === node.of!.n) {
      const isToClient = item[1] === "Client";
      return nothing(`rewriter::item::to_${isToClient ? "client" : "server"}(RULES, ${context(body, given)}, java::data_item_mut(&mut ${to}.value)?${isToClient ? ", false" : ""})?`);
    }
    if (given.k === "lit" && given.c === undefined) return nothing(`java::set_null(&mut ${to})?`);
    const value = body.expression(given);
    if (/^(int|java\.lang\.Integer)$/.test(value.type)) {
      const number = body.optionalOwned(value, given, "int");
      return nothing(number.includes(`${to}.value`) ? `{\nlet value = ${number};\njava::set_number(&mut ${to}, value)?;\n}` : `java::set_number(&mut ${to}, ${number})?`);
    }
    if (simple(value.type) === "CompoundTag") return nothing(`java::set_compound(&mut ${to}, ${body.optionalOwned(value, given, value.type)})?`);
    const code = exact(body.owned(value, given), value.type);
    return nothing(code.includes(`${to}.value`) ? `{\nlet value = ${code};\njava::set_data(&mut ${to}, value)?;\n}` : `java::set_data(&mut ${to}, ${code})?`);
  },
  "ChunkType1_9_3.forEnvironment/1": (body, node) => symbol("type", node.t!, `crate::chunk::old::chunk_1_9_3(${body.copy(node.args[0]!)})`),
  "ChunkType1_8.forEnvironment/1": (body, node) => symbol("type", node.t!, `crate::chunk::old::chunk_1_8(${body.copy(node.args[0]!)})`),
  "ChunkType1_9_1.forEnvironment/1": (body, node) => symbol("type", node.t!, `crate::chunk::old::chunk_1_9_1(${body.copy(node.args[0]!)})`),
  "ChunkType1_13.forEnvironment/1": (body, node) => symbol("type", node.t!, `crate::chunk::old::chunk_1_13(${body.copy(node.args[0]!)})`),
  "BlockRewriter.legacy/1": (_, node) => symbol("rewriter", node.t!, "RULES"),
  "BlockPosition.getRelative/1": "$0.relative($1)",
  "PacketHandlers.softFailing/2": (body, node, change) => (API["PacketHandlers.handlerSoftFail/1"] as Extract<Entry, Function>)(body, { ...node, args: [node.args[1]!] } as Call, change),
  "JsonObject.size/0": (body, node) => own(`rewriter::text::as_object(${body.shared(body.expression(node.of!), node.of!)})?.len() as i32`, "int"),
  "ProtocolStorables.clientWorld/0": (body, node) => symbol("client world", node.t!, context(body, node)),
  "ViaVersionConfig.get1_16WorldNamesMap/0": (body, node) => symbol("names of worlds", node.t!, ""),
  "WorldIdentifiers.overworld/0": () => ({ code: '"minecraft:overworld"', type: "java.lang.String", mode: "ref" }),
  "WorldIdentifiers.nether/0": () => ({ code: '"minecraft:the_nether"', type: "java.lang.String", mode: "ref" }),
  "WorldIdentifiers.end/0": () => ({ code: '"minecraft:the_end"', type: "java.lang.String", mode: "ref" }),
  "ClientWorld.getEnvironment/0": (body, node) => own(`${body.expression(node.of!).code}.world().environment`, node.t!),
  "Environment.id/0": "$0.id()",
  "ClientWorld.setEnvironment/1": (body, node) => own(`rewriter::entity::set_environment(${body.expression(node.of!).code}, ${body.copy(node.args[0]!, "int")})`, "boolean"),
  "EntityRewriter.handleEntityData/3": (body, node) => {
    const [id, all, connection] = node.args as [Node, Node, Node];
    return nothing(`rewriter::entity_data::handle(RULES, ${context(body, connection)}, ${body.copy(id)}, ${body.changeable(body.expression(all, true), all)})?`);
  },
  "new EntityData/3": (body, node) => {
    const value = node.args[2]!;
    // The value of another one, whatever it is
    if (value.k === "call" && /^(value|getValue)$/.test(value.n!) && simple(value.o ?? "") === "EntityData") {
      return own(`rewriter::entity_data::like(RULES, ${body.copy(node.args[0]!, "int")}, ${body.copy(node.args[1]!)}, ${body.shared(body.expression(value.of!), value.of!)})?`, node.t!);
    }
    const isPosition = simple(value.t ?? "") === "BlockPosition";
    if ((isPosition || (value.k === "lit" && value.c === undefined)) && node.args[1]!.n === "optionalBlockPositionType") {
      return own(`java::entity_data(${body.copy(node.args[0]!, "int")}, ${body.copy(node.args[1]!)}, ${isPosition ? body.optionalOwned(body.expression(value), value, value.t!) : "None::<BlockPosition>"})`, node.t!);
    }
    if (!/^(boolean|byte|int|long|float|java\.lang\.(Boolean|Byte|Integer|Long|Float|String)|com\.viaversion\.viaversion\.api\.minecraft\.(Particle|Quaternion|item\.(Data)?Item))$/.test(value.t ?? "")) return refuse(node, "data of an entity that aren't a number or a text");
    if (/^optional|State/.test(node.args[1]!.n ?? "")) return refuse(node, "data of an entity that can be nothing");
    return own(`java::entity_data(${body.copy(node.args[0]!, "int")}, ${body.copy(node.args[1]!)}, ${exact(body.owned(body.expression(value), value), value.t)})`, node.t!);
  },
  "EntityData.setTypeAndValue/2": (body, node) => {
    const it = body.expression(node.of!, true).code;
    const [type, value] = [node.args[0]!, node.args[1]!];
    const isKept = it === "event.data" && body.world.keptTypes.has(body.around.step!) ? (versionOf(body, type) || refuse(node, "a type of data of an unknown version")) === body.world.keptTypes.get(body.around.step!)!.of : null;
    const kept = isKept === null ? "" : `event.keeps_type = ${isKept};\n`;
    // Texts can be nothing in Java, whatever their type says
    const text = { JsonElement: "Json", Tag: "Text" }[simple(value.t!)];
    if (text) return nothing(`let value = ${body.optionalOwned(body.expression(value), value, value.t!)};\n${kept}${it}.kind = ${body.copy(type)};\n${it}.value = crate::entity_data::Data::${text}(value)`);
    const kind = `${kept}${it}.kind = ${body.copy(type)};`;
    // How a value is written depends on its type
    if (/^optionalVarInt/.test(type.n ?? "")) return nothing(`${kind}\njava::set_optional_number(&mut ${it}, ${body.optionalOwned(body.expression(value), value, "int")})`);
    if (value.k === "lit" && value.c === undefined) return /^optional/.test(type.n ?? "") ? nothing(`${kind}\njava::set_nothing(&mut ${it})`) : refuse(node, "a type that can't be nothing");
    if (simple(value.t!) === "CompoundTag") return nothing(`${kind}\njava::set_nothing(&mut ${it});\njava::set_compound(&mut ${it}, ${body.optionalOwned(body.expression(value), value, value.t!)})?`);
    const given = body.expression(value);
    if (given.optional && simple(value.t!) !== "Item") return refuse(node, "a value that can be nothing");
    // No item is an item too
    const code = given.optional ? `${paren(body.optionalOwned(given, value, value.t!))}.unwrap_or_else(Item::hole)` : body.owned(given, value);
    // Also what stands for a part of it
    const isInside = code.includes(`${it}.value`) || [...walk(node.args[1]!)].some((one) => one.k === "id" && body.isValueOf(one, node.of!));
    return nothing(`${isInside ? `let value = ${code};\n` : ""}${kept}${it}.kind = ${body.copy(node.args[0]!)};\njava::put_data(&mut ${it}, ${isInside ? "value" : code})`);
  },

  // What a step does with registries
  "RegistryDataRewriter.addHandler/2": (body, node) => {
    const [key, lambda] = [node.args[0]!, node.args[1]!];
    if (typeof key.c !== "string") return refuse(node, "a registry without a name");
    const own = body.world.partByHand(body, node, key.c);
    if (own) return body.world.configure(body, node, "registry entry", key.c, (name) => `use ${own} as ${name};`);
    return body.world.configure(body, node, "registry entry", key.c, (name) => body.separate(name, "key: &str, tag: &mut Compound", lambda, [
      { code: "key", type: "java.lang.String", mode: "ref" }, { code: "tag", type: COMPOUND, mode: "mut" },
    ], null));
  },
  // What a rewriter of entities tells while it registers its filters, `replacements` in step.ts reads the rest
  "EntityRewriterBase.mapEntityTypeWithData/2": (body, node) => body.world.configure(body, node, "replacement", replaced(body, node), () => ""),
  "EntityRewriterBase.handleEntityData/3": (body, node, change) => (API["EntityRewriter.handleEntityData/3"] as Extract<Entry, Function>)(body, node, change),
  // Read again where all of them are listed
  "EntityReplacement.plainName/0": (body, node, change) => body.expression(node.of!, change),
  "EntityReplacement.EntityDataCreator.createData/1": (body, node) => {
    const [from, given] = [node.of as Node, node.args[0] as Node];
    if (from.k !== "call" || from.n !== "defaultData" || given.k !== "new" || simple(given.o ?? given.t!) !== "WrappedEntityData" || given.args.length !== 2) return refuse(node, "data of an entity that come from somewhere else");
    const [all, user] = given.args as [Node, Node];
    return nothing(`${body.copy(from.of!)}.create_data(${context(body, user)}, ${body.changeable(body.expression(all, true), all)})?`);
  },
  "EntityReplacement.spawnEntityData/1": (body, node) => {
    let made = node.of!;
    while (made.k === "call" && /^(tag|json|plain)Name$/.test(made.n!)) made = made.of!;
    if (made.k !== "call" || made.n !== "mapEntityTypeWithData") return refuse(node, "an entity with a name and data");
    const lambda = body.functionOf(node.args[0]!);
    return body.world.configure(body, node, "replacement", replaced(body, made), (name) =>
      body.separate(name, "context: &mut Context<'_>, all: &mut Vec<EntityData>", lambda, [{ code: "all", type: "com.viaversion.viabackwards.api.entities.storage.WrappedEntityData", mode: "mut" }], "context"));
  },
  "EntityRewriterBase.entityDataForType/1": "rewriter::entity_data::replacement(RULES, $1) -> own?",
  "EntityReplacement.replacementId/0": (body, node, change) => body.template(simple(body.expression(node.of!).type) === "EntityObjectData" ? "$0.id" : "$0.id(RULES)", node, change),
  "EntityReplacement.hasBaseData/0": "$0.spawn.is_some()",
  "WrappedEntityData.user/0": (body, node) => symbol("user", node.t!, context(body, node)),
  "WrappedEntityData.has/1": (body, node) => (node.args[0]!.t === "int" ? own(`$all.iter().any(|it| it.index == ${body.copy(node.args[0]!)})`.replace("$all", body.expression(node.of!).code), node.t!) : refuse(node, "whether there are such data")),
  "WrappedEntityData.get/1": "$0.iter().find(|it| it.index == $1) -> ref?",
  "WrappedEntityData.add/1": "*$0.push($1o)",
  "RegistryDataRewriter.addEntries/2": (body, node) => {
    const [key, entries] = [node.args[0]!, node.args[1]!];
    if (typeof key.c !== "string") return refuse(node, "a registry without a name");
    return body.world.configure(body, node, "entries", key.c, (name) => body.within(() => {
      const first = body.preparing(node);
      return `fn ${name}() -> Result<Vec<RegistryEntry>, Error> {\n${first}${first ? "\n" : ""}Ok(${body.owned(body.expression(entries), entries)})\n}`;
    }));
  },
  "RegistryDataRewriter.addEnchantmentEffectRewriter/2": (body, node) => {
    const [key, action] = [node.args[0]!, body.functionOf(node.args[1]!)];
    if (typeof key.c !== "string") return refuse(node, "an effect without a name");
    return body.world.configure(body, node, "effect", key.c, (name) => body.separate(name, "effect: &mut Compound", action, [{ code: "effect", type: COMPOUND, mode: "mut" }], null));
  },
  "RegistryDataRewriter.removeEnchantmentEffects/1": (body, node) => {
    const all = (node.args as Node[]).flatMap((it) => (it.k === "array" ? (it.values as Node[]) : [it])).map((it) => (typeof it.c === "string" ? it.c : refuse(node, "an effect without a name")));
    return body.world.configure(body, node, "removed effects", all.join(","), () => "");
  },
  "RegistryDataRewriter.entriesFromTag/1": "rewriter::registry::entries_of($1o)",
  ...Object.fromEntries(["loadNBT", "loadNBTFromFile"].map((it): [string, Entry] => [`MappingDataLoader.${it}/1`, (body, node) => {
    const file = node.args[0]!.c;
    if (typeof file !== "string") return refuse(node, "a file without a name");
    return own(`java::file(tables::${file.replace(/\.nbt$/, "").replace(/\W+/g, "_").toUpperCase()})?`, node.t!, true);
  }])),
  "MapColorRewriter.rewriteMapColors/3": (body, node) => {
    const [wrapper, change, icons] = node.args as [Node, Node, Node];
    const color = body.function(change, [{ code: "color", type: "int", mode: "place" }], "int");
    const count = body.copy(icons);
    return nothing(`${count.includes("?") ? `let icons = ${count};\n` : ""}rewriter::map::change_colors(${body.changeable(body.expression(wrapper, true), wrapper)}, ${count.includes("?") ? "icons" : count}, |color| ${color})?`);
  },
  "List.subList/2": (body, node, change) => {
    if (!change) return refuse(node, "a part of a list");
    const [of, from, to] = [body.expression(node.of!, true), node.args[0] as Node, node.args[1] as Node];
    return symbol("part of a list", node.t!, `${body.changeable(of, node.of!)}, ${body.copy(from)}..${body.copy(to)}`);
  },
  ...Object.fromEntries([3, 4].map((count): [string, Entry] => [`BlockRewriter.registerLevelChunk/${count}`, (body, node) => {
    const [packet, before, after, change] = node.args as [Node, Node, Node, Node | undefined];
    const [from, to] = [before, after].map((it) => `crate::chunk::old::CHUNK_${/^ChunkType(1_\d+(?:_\d+)?)$/.exec(simple(it.o ?? ""))?.[1] ?? refuse(it, "a kind of chunks")}`);
    const own = !change || (change.k === "lit" && change.c === undefined) ? "None" : `Some(${body.world.handler(body, change, "LEVEL_CHUNK")})`;
    return nothing(`rewriter::block::register_level_chunk(registry, RULES, ${body.expression(packet).code}, [${from}, ${to}], ${own})`);
  }])),
  "TagRewriter.register/2": (body, node) =>
    nothing(`rewriter::tag::register(registry, RULES, ${body.expression(node.args[0]!).code}, ${node.args[1]!.k === "lit" ? "None" : `Some(${body.copy(node.args[1]!)})`})`),
  "TagRewriter.removeTags/1": tagChange("removed_registries", ["name"]),
  "TagRewriter.removeTag/2": tagChange("removed", ["type", "name"]),
  "TagRewriter.renameTag/3": tagChange("renamed", ["type", "name", "text"]),
  "TagRewriter.addEmptyTag/2": tagChange("added", ["type", "text"], ", &[]"),
  "TagRewriter.addTagRaw/3": tagChange("added", ["type", "text", "ids"]),
  // Its ids would get new ones, which enchantments only have in steps without this
  "TagRewriter.addTag/3": (body, node, change) =>
    node.args[0]!.n === "ENCHANTMENT" ? tagChange("added", ["type", "text", "ids"])(body, node, change) : refuse(node, "a tag whose ids have to change"),
  "TagRewriter.addEmptyTags/2": (body, node) => {
    const names = (node.args.slice(1) as Node[]).flatMap((it) => (it.k === "array" ? (it.values as Node[]) : [it]));
    names.forEach((it) => tagChange("added", ["type", "text"], ", &[]")(body, { ...node, args: [node.args[0]!, it] } as Call, false));
    return nothing("");
  },
  "RegistryDataRewriter.remove/1": (body, node) => {
    const it = node.args[0]!.c;
    return typeof it === "string" ? body.world.configure(body, node, "removed registry", it, () => "") : refuse(node, "a registry without a name");
  },
  "new RegistryEntry/2": (body, node) => own(`RegistryEntry { key: ${paren(body.text(body.expression(node.args[0]!), node.args[0]!))}.into(), tag: ${body.optionalOwned(body.expression(node.args[1]!), node.args[1]!, `${NBT}Tag`)} }`, node.t!),
  ...Object.fromEntries(["Protocol", "AbstractProtocol"].flatMap((of) => ["register", "append", "replace", "cancel"].flatMap((kind) =>
    ["Clientbound", "Serverbound"].flatMap((to) => [1, 2, 3, 4].map((count): [string, Entry] => [`${of}.${kind}${to}/${count}`, register(kind)]))))),
  "AbstractProtocol.registerPackets/0": (body, node) => {
    const parts = ["getEntityRewriter", "getItemRewriter"].flatMap((it) => {
      const getter: Node = { k: "call", l: node.l, n: it, sig: [], args: [], o: node.o!, t: "com.viaversion.viaversion.api.rewriter.Rewriter" };
      const method = body.world.dispatch(getter, body.around.dynamic);
      if (!method || method.of.simple === "AbstractProtocol" || !method.node.body) return [];
      const rewriter = body.expression({ ...getter, t: method.node.t! });
      if (rewriter.type === "null") return [];
      return ["registerPackets", "registerRewrites"].map((name) =>
        body.expression({ k: "call", l: node.l, n: name, sig: [], args: [], o: rewriter.type, t: "void", of: { k: "given", l: node.l, value: rewriter } }).code);
    });
    return nothing(parts.filter((it) => it !== "").join(";\n"));
  },
  "EntityRewriter.trackWorldDataByKey1_20_5/3": "rewriter::entity::track_world($context, RULES, $2, $3s)?",
  "EntityRewriter.trackWorldDataByKey/3": "rewriter::entity::track_world_named($context, RULES, $2s, $3s)?",
  "EntityRewriter.trackWorld/2": "rewriter::entity::track_world_name($context, RULES, $2s)?",
  "EntityRewriter.cacheDimensionData/2": "rewriter::entity::cache_dimensions($context, $2m)?",
  "EntityRewriter.trackPlayer/2": "rewriter::entity::track_player($context, RULES, $2)?",
  "EntityRewriter.fallingBlockType/0": (_, node) => ({ code: 'RULES.entity_type_named("falling_block")', type: node.t!, mode: "own", optional: true }),
  "EntityRewriter.newEntityId/1": "RULES.new_entity($1)",
  "EntityRewriter.mappedEntityIdentifier/1": "java::new_name_of_entity(RULES, $1)?",
  "RewriterBase.registerPackets/0": () => nothing(""),

  // Commands
  ...Object.fromEntries(["registerDeclareCommands1_19", "handle1_19"].map((name): [string, Entry] => [`CommandRewriter.${name}/1`, (body, node) => {
    const it = body.expression(node.of!);
    const commands = body.world.commands(body, node, it.type);
    if (name === "handle1_19") return nothing(`rewriter::command::handle(RULES, ${body.expression(node.args[0]!).code}, ${context(body, node)}, &${commands})?`);
    return nothing(`registry.register(${body.copy(node.args[0]!)}, |wrapper, context| rewriter::command::handle(RULES, wrapper, context, &${commands}))`);
  }])),
  "CommandRewriter.handleArgument/2": (body, node) => {
    const parsers = body.world.parsers(body, node, node.of?.k === "id" && node.of.n !== "super" && node.of.n !== "this" ? madeAs(body, node.of) : body.around.dynamic);
    const [wrapper, name] = [body.expression(node.args[0]!).code, body.text(body.expression(node.args[1]!), node.args[1]!)];
    const call = (name: string) => `${parsers}(${wrapper}, ${context(body, node)}, ${name})?`;
    return nothing(name.includes(`${wrapper}.`) ? `{\nlet name = ${name.replace(/^&\*/, "")};\n${call("&name")};\n}` : call(name));
  },
  "CommandRewriter.handleSuggestionType/1": (body, node) => nothing(`${body.expression(node.args[0]!).code}.passthrough(STRING)?`),
  "CommandRewriter.handleArgumentType/1": (body, node) => own(`rewriter::command::new_name(RULES, ${body.text(body.expression(node.args[0]!), node.args[0]!)})`, node.t!, true),
  "CommandRewriter.handleArgumentType/2": (body, node) => own(`rewriter::command::new_name(RULES, ${body.text(body.expression(node.args[1]!), node.args[1]!)})`, node.t!, true),
  "CommandRewriter.writeQuotableStringArgument/1": (body, node) => nothing(`rewriter::command::quotable_string_1_19(RULES, ${body.expression(node.args[0]!).code}, ${context(body, node)})?`),
  "CommandRewriter.mappedArgumentTypeId/1": "java::mapped_id_of(RULES.data().argument_types.as_ref(), $1)?",
  "RewriterBase.registerRewrites/0": () => nothing(""),
  "EntityRewriter.registerPackets/0": () => nothing(""),
  "ItemRewriter.registerPackets/0": () => nothing(""),
  "StructuredItemRewriter.registerPackets/0": () => nothing(""),
  "Protocol.types/0": versionTypes("the types before a step"),
  // The tables of the versions have it
  "StructuredDataType.fill/1": () => nothing(""),
  "Protocol.mappedTypes/0": versionTypes("the types after a step"),
  ...Object.fromEntries(["item", "itemArray", "itemTemplate", "optionalItemTemplate", "itemTemplateArray", "itemCost", "optionalItemCost", "particle", "particles", "entityDataList", "lengthPrefixedItem", "structuredDataKeys"]
    .flatMap((name): [string, Entry][] => ["VersionedTypesHolder", "Types1_20_5"].map((of) => [`${of}.${name}/0`, (body, node) => body.world.versionType(node, name, body.expression(node.of!))]))),

  // What a rewriter has from the class above it
  "StructuredItemRewriter.handleItemDataComponentsToClient/3": "rewriter::item::data_to_client(RULES, $context, $2m)?",
  "StructuredItemRewriter.handleItemDataComponentsToServer/3": "rewriter::item::data_to_server(RULES, $2m)?",
  "BackwardsStructuredItemRewriter.backupInconvertibleData/4": "rewriter::item::back_up_mapped(RULES, $context, $2m)?",
  // Nothing, or our shared code has done this before it asks a step
  "StructuredItemRewriter.backupInconvertibleData/4": () => nothing(""),
  "StructuredItemRewriter.restoreBackupData/3": () => nothing(""),
  "BackwardsStructuredItemRewriter.restoreBackupData/3": () => nothing(""),
  "ComponentRewriterBase.processCompoundTag/2": "rewriter::text::process_compound(RULES, $context, $2m)?",
  "NBTComponentRewriter.mappedTranslationKey/1": "rewriter::text::mapped_key(RULES, $1s) -> ref?",
  "NBTComponentRewriter.processCompoundTag/2": "rewriter::text::process_compound(RULES, $context, $2m)?",
  "ComponentRewriterBase.handleTranslate/3": "rewriter::text::handle_translate(RULES, $3m)",
  "NBTComponentRewriter.handleHoverEvent/2": "rewriter::text::handle_hover_event(RULES, $context, $2m)?",
  "JsonNBTComponentRewriter.handleHoverEvent/2": "rewriter::text::handle_hover_event(RULES, $context, $2m)?",
  "NBTComponentRewriter.handleClickEvent/2": "rewriter::text::handle_click_event(RULES, $context, $2m)?",
  "ComponentRewriterBase.handleShowItem/3": (body, node) =>
    nothing(`rewriter::text::show_item(RULES, ${context(body, node)}, ${body.argument(node.args[1]!, COMPOUND, false, true)}, ${body.argument(node.args[2]!, COMPOUND, true, true)})?`),
  "RegistryDataRewriter.handle/1": (body, node) => nothing(`rewriter::registry::handle_packet(RULES, ${body.expression(node.args[0]!).code}, ${context(body, node)})?`),
  "RegistryDataRewriter.updateType/3": (body, node) => nothing(`rewriter::registry::update_type(${body.changeable(body.expression(node.args[0]!, true), node.args[0]!)}, ${body.text(body.expression(node.args[1]!), node.args[1]!)}, ${body.expression(node.args[2]!).code})`),
  "RegistryDataRewriter.updateDialogBody/2": () => nothing(""),
  ...Object.fromEntries(["RegistryDataRewriter", "BackwardsRegistryRewriter"].flatMap((of): [string, Entry][] => [
    // `Vec` in and out, so that a step can go on with it
    [`${of}.handle/3`, "rewriter::registry::handle(RULES, $context, $2, $3o)?"],
    [`${of}.trackDimensionAndBiomes/3`, "rewriter::registry::track_dimensions($context, $2, $3)?"],
    [`${of}.updateEnchantments/2`, "rewriter::registry::handle_enchantments(RULES, $context, $2m)?"],
    [`${of}.updateEnchantmentTerm/1`, "rewriter::registry::handle_term(RULES, $1m)?"],
    [`${of}.updateBlockStateProvider/1`, "rewriter::registry::handle_block_state_provider(RULES, $1m)?"],
    [`${of}.updateBlockState/1`, "rewriter::registry::handle_block_state(RULES, $1m)"],
    [`${of}.handleParticleData/1`, "rewriter::registry::handle_particle(RULES, $1m)?"],
  ])),
  "ComponentRewriterBase.processTag/2": (body, node) => nothing(`rewriter::text::process(RULES, ${context(body, node)}, ${body.argument(node.args[1]!, `${NBT}Tag`, true, true)})?`),
  "StructuredItemRewriter.saveTag/3": (body, node) => {
    const custom = node.args[0]!;
    if (custom.k !== "call" || custom.n !== "createCustomTag") return refuse(node, "saving a tag anywhere but in the data of an item");
    const item = body.changeable(body.expression(custom.args[0], true), custom.args[0]);
    return nothing(`rewriter::item::save(RULES, ${item}, ${body.text(body.expression(node.args[2]!), node.args[2]!)}, ${body.owned(body.expression(node.args[1]!), node.args[1]!, node.sig[1]!)})?`);
  },
  "StructuredItemRewriter.removeCustomTag/2": (body, node) => {
    const [data, custom] = node.args as [Node, Node];
    const components = body.changeable(body.expression(data, true), data);
    const tag = body.expression(custom);
    return nothing(tag.path ? `rewriter::item::remove_if_ours(${components})?` : `rewriter::item::remove_custom(${components}, ${body.shared(tag, custom)})`);
  },
  "StructuredItemRewriter.removeBackupTag/2": "rewriter::item::take(RULES, $1m, $2) -> own?",
  "ItemRewriter.nbtTagName/0": (_, node) => ({ code: "RULES.backup_name()", type: node.t!, mode: "ref" }),
  "BackwardsItemRewriterBase.nbtTagName/0": (_, node) => ({ code: "RULES.backup_name()", type: node.t!, mode: "ref" }),
  "EnchantmentRewriter.registerEnchantment/2": (body, node) => {
    const all = (body.around.of.methods.flatMap((one) => (one.node.body ? [...walk(one.node.body)] : [])) as Node[]).concat([...body.around.of.fields.values()].map((it) => it.init as Node));
    const made = all.filter((it) => it?.k === "new" && simple(it.t ?? "") === "EnchantmentRewriter");
    const json = made.length === 1 ? (made[0]!.args.length === 1 ? true : made[0]!.args[1].c) : undefined;
    const [name, text] = node.args.map((it) => (typeof it.c === "string" ? it.c : refuse(it, "an enchantment that isn't written here")));
    if (json === undefined) return refuse(node, "how enchantments are shown");
    return body.world.configure(body, node, "old enchantment", `${json} (${JSON.stringify(name!.replace(/^minecraft:/, ""))}, ${string(text!)})`, () => "");
  },
  // Before 1.13 they had numbers
  "LegacyEnchantmentRewriter.registerEnchantment/2": (body, node) => {
    const made = (body.around.of.methods.flatMap((one) => (one.node.body ? [...walk(one.node.body)] : [])) as Node[]).filter((it) => it.k === "new" && simple(it.t ?? "") === "LegacyEnchantmentRewriter");
    const glows = made.length === 1 ? (made[0]!.args.length === 1 ? true : made[0]!.args[1].c) : undefined;
    const [id, text] = node.args.map((it) => it.c);
    if (typeof id !== "number" || typeof text !== "string" || typeof glows !== "boolean") return refuse(node, "how enchantments are shown");
    return body.world.configure(body, node, "legacy enchantment", `${glows} (${id}, ${string(text)})`, () => "");
  },
  "LegacyEnchantmentRewriter.setHideLevelForEnchants/1": (body, node) => hiddenLevels(body, node),
  "LegacyEnchantmentRewriter.setHideLevelForEnchants/2": (body, node) => hiddenLevels(body, node),
  "LegacyEnchantmentRewriter.handleToClient/1": "rewriter::legacy_enchantments::to_client(RULES, $1m)?",
  "LegacyEnchantmentRewriter.handleToServer/1": "rewriter::legacy_enchantments::to_server(RULES, $1m)?",
  "LegacyBlockItemRewriter.handleItemToClient/2": changedItem("client"),
  "LegacyBlockItemRewriter.handleItemToServer/2": changedItem("server"),
  "VRBlockItemRewriter.handleItemToClient/2": changedItem("client"),
  "VRBlockItemRewriter.handleItemToServer/2": changedItem("server"),
  "VRBlockItemRewriter.nbtTagName/0": (_, node) => ({ code: "RULES.backup_name()", type: node.t!, mode: "ref" }),
  "LegacyBlockItemRewriter.handleBlockId/1": (body, node) => own(`rewriter::legacy_items::block_id(RULES, ${body.copy(node.args[0]!, "int")})?`, "int"),
  "LegacyBlockItemRewriter.handleBlock/2": (body, node) => own(`rewriter::legacy_items::block(RULES, ${body.copy(node.args[0]!, "int")}, ${body.copy(node.args[1]!, "int")})?`, node.t!, true),
  "LegacyBlockItemRewriter.getMappedItem/2": (body, node) => own(`rewriter::legacy_items::mapped_item(RULES, ${body.copy(node.args[0]!, "int")}, ${body.copy(node.args[1]!, "int")})?`, node.t!, true),
  "LegacyBlockItemRewriter.handleChunk/1": "rewriter::legacy_items::chunk(RULES, $1m)?",
  "IdAndData.getId/0": "$0.id",
  "IdAndData.getData/0": "$0.data",
  "MappedLegacyBlockItem.getId/0": "$0.id",
  "MappedLegacyBlockItem.getData/0": "i32::from($0.data)",
  // A block that has its own handler for the data of the block, and is otherwise what it was
  "Int2ObjectMap.computeIfAbsent/2": (_, node) => {
    const [key, made] = node.args as [Node, Node];
    const id = key.n === "compress" && key.args[1]?.c === -1 ? key.args[0]!.c : undefined;
    const item = made.k === "lambda" ? (made.body as Node) : undefined;
    const data = item?.k === "new" ? (item.args[1] as Node) : undefined;
    if (node.of?.n !== "blockReplacements" || typeof id !== "number" || item?.k !== "new" || item.args[0]?.c !== id || (data?.k === "cast" ? data.a.c : data?.c) !== -1) return refuse(node, "a value for a key that isn't there");
    return symbol("legacy block", node.t!, String(id));
  },
  "MappedLegacyBlockItem.setBlockEntityHandler/1": (body, node) => {
    const of = body.expression(node.of!);
    if (of.symbol !== "legacy block") return refuse(node, "the data of an unknown block");
    return body.world.configure(body, node, "legacy block entity", of.code, (name) => body.separate(name, "tag: &mut Compound", node.args[0]!, [{ code: of.code, type: "int", mode: "own" }, { code: "tag", type: COMPOUND, mode: "mut" }], null));
  },
  "LegacySoundRewriter.added/2": (body, node) => legacySound(body, node, true),
  "LegacySoundRewriter.added/3": (body, node) => legacySound(body, node, true),
  "LegacySoundRewriter.removed/1": (body, node) => legacySound(body, node, false),
  "LegacySoundRewriter.handleSounds/1": (body, node) => own(`rewriter::legacy_sounds::new_id(RULES, ${body.copy(node.args[0]!, "int")})`, "int"),
  "LegacySoundRewriter.hasPitch/1": (body, node) => own(`rewriter::legacy_sounds::has_pitch(RULES, ${body.copy(node.args[0]!, "int")})`, "boolean"),
  "LegacySoundRewriter.handlePitch/1": (body, node) => own(`rewriter::legacy_sounds::pitch(RULES, ${body.copy(node.args[0]!, "int")})`, "float"),
  "LegacyEntityRewriter.mapObjectType/3": (body, node) => body.world.configure(body, node, "object replacement", `(${body.expression(node.args[0]!).code}, rewriter::legacy_items::Object { id: ${body.expression(node.args[1]!).code}.id(), data: ${body.copy(node.args[2]!, "int")} })`, () => ""),
  "LegacyEntityRewriter.getObjectData/1": (body, node) => ({ ...own(`rewriter::legacy_items::object(RULES, ${body.copy(node.args[0]!)})`, "com.viaversion.viabackwards.api.entities.storage.EntityObjectData", true) }),
  "EntityReplacement.objectData/0": "$0.data",
  "EntityObjectData.objectData/0": "$0.data",
  "EnchantmentRewriter.handleToClient/1": "rewriter::old_enchantments::to_client(RULES, $1m)?",
  "EnchantmentRewriter.handleToServer/1": "rewriter::old_enchantments::to_server(RULES, $1m)",
  "ItemRewriter.nbtTagName/1": "rewriter::item::backup_name(RULES, $1)",
  "ParticleRewriter.rewriteParticle/2": (body, node) => nothing(`rewriter::particle::rewrite(RULES, ${body.expression(node.args[0]!).code}, ${body.changeable(body.expression(node.args[1]!, true), node.args[1]!)})?`),
  "ParticleRewriter.passthroughParticle/1": (body, node) => nothing(`rewriter::particle::passthrough(RULES, ${body.expression(node.args[0]!).code}, ${context(body, node)})?`),
  "ItemRewriter.passthroughClientboundItem/1": (body, node) => nothing(`rewriter::item_packets::item(RULES, ${body.expression(node.args[0]!).code}, ${context(body, node)}, false)?`),
  "ItemRewriter.passthroughClientboundItemAndTrackHash/1": (body, node) => nothing(`rewriter::item_packets::item(RULES, ${body.expression(node.args[0]!).code}, ${context(body, node)}, true)?`),
  "ItemRewriter.passthroughClientboundItemTemplate/1": (body, node) => nothing(`rewriter::item_packets::template(RULES, ${body.expression(node.args[0]!).code}, ${context(body, node)})?`),
  "StructuredItemRewriter.handleItemToClient/2": changedItem("client"),
  "ItemRewriter.handleItemToClient/2": changedItem("client"),
  "ItemRewriter.handleItemToServer/2": changedItem("server"),
  "BackwardsItemRewriter.handleItemToClient/2": changedItem("client"),
  "BackwardsItemRewriter.handleItemToServer/2": changedItem("server"),
  "StructuredItemRewriter.handleItemToServer/2": changedItem("server"),
  "BackwardsFullStructuredItemRewriter.handleItemToServer/2": changedItem("server"),
  "Chunk.blockEntities/0": "$0.block_entities -> place",
  "new BlockEntityImpl/4": (body, node) => {
    const [xz, y, type, tag] = node.args as [Node, Node, Node, Node];
    return own(`BlockEntity { xz: ${body.copy(xz)}, y: ${body.copy(y)}, of_type: ${body.copy(type)}, tag: ${body.optionalOwned(body.expression(tag), tag, tag.t!)} }`, node.t!);
  },
  "BlockEntity.withTypeId/1": "BlockEntity { of_type: $1, ..$0.clone() }",
  "Chunk.getX/0": "$0.x",
  "Chunk.getZ/0": "$0.z",
  "BlockRewriter.handleBlockEntities/2": "rewriter::block::handle_block_entities(RULES, $context, $1m)?",
  "SoundRewriter.handleSoundHolder/1": "rewriter::sound::handle_sound(RULES, $1m)?",
  "BlockRewriter.handleChunk/1": (body, node) => nothing(`rewriter::block::handle_old_chunk(RULES, ${body.expression(node.args[0]!, true).code})?`),
  "BlockRewriter.handleChunk1_18/1": (body, node) => ({ code: `rewriter::block::handle_chunk_1_18(RULES, ${body.expression(node.args[0]!).code}, ${context(body, node)})?`, type: node.t!, mode: "mut" }),
  "SoundRewriter.rewriteOptionalSoundEvent/1": (body, node) => own(`rewriter::sound::rewrite_optional(RULES, ${body.owned(body.expression(node.args[0]!), node.args[0]!)})`, node.args[0]!.t!, true),
  "ComponentRewriterBase.passthroughAndProcess/1": (body, node) =>
    nothing(`rewriter::text::passthrough${isJson(body, body.expression(node.of!)) ? "_json" : ""}(RULES, ${body.expression(node.args[0]!).code}, ${context(body, node)})?`),
  "JsonNBTComponentRewriter.convertLegacyEntityContents/1": "*rewriter::text::convert_legacy_entity(RULES, $1m)?",
  "JsonNBTComponentRewriter.convertLegacyItemContents/1": "*rewriter::text::convert_legacy_item(RULES, $1m)?",
  "ComponentRewriterBase.passthroughAndProcessOptional/1": (body, node) =>
    isJson(body, body.expression(node.of!)) ? refuse(node, "an optional text as JSON") : nothing(`rewriter::text::passthrough_optional(RULES, ${body.expression(node.args[0]!).code}, ${context(body, node)})?`),
  "ComponentRewriterBase.removeDataComponents/2": (body, node) => {
    const [tag, keys] = [node.args[0]!, node.args[1]!];
    if (isList(keys.t ?? "")) return nothing(`for it in ${paren(body.expression(keys).code)}.iter() {\nrewriter::text::remove_component(${body.changeable(body.expression(tag, true), tag)}, it.name);\n}`);
    if (keys.k !== "array") return refuse(node, "names of components that aren't written here");
    const names = (keys.values as Node[]).map((it) => (isText(it.t!) ? body.text(body.expression(it), it) : `${component(body, it).code}.name`));
    return nothing(names.map((it) => `rewriter::text::remove_component(${body.changeable(body.expression(tag, true), tag)}, ${it})`).join(";\n"));
  },
  "BlockRewriter1_21_5.handleBlockEntity/2": (body, node) => {
    const entity = body.expression(node.args[1]!, true).code;
    return nothing(`if let Some(tag) = &mut ${entity}.tag {\nrewriter::block::handle_block_entity_1_21_5(RULES, ${context(body, node)}, ${entity}.of_type, tag)?\n}`);
  },
  "TagRewriter.handleGeneric/1": (body, node) => nothing(`rewriter::tag::handle_generic(RULES, ${body.expression(node.args[0]!).code}, ${context(body, node)})?`),
  "TagRewriter.appendNewTags/2": (body, node) => nothing(`rewriter::tag::append_new(RULES, ${body.expression(node.args[0]!).code}, ${body.copy(node.args[1]!)})`),
  "TagRewriter.getHandler/1": (body, node) => own(`|wrapper, context| rewriter::tag::handle_until(RULES, wrapper, context, Some(${body.copy(node.args[0]!)}))`, node.t!),
  "TagRewriter.handle/2": (body, node) => nothing(`rewriter::tag::handle(RULES, ${body.expression(node.args[0]!).code}, Some(${body.copy(node.args[1]!)}))?`),

  // Data
  ...Object.fromEntries(["MappingData", "MappingDataBase"].flatMap((of) => Object.entries({
    getItemMappings: "items", getFullItemMappings: "items", getBlockMappings: "blocks", getFullBlockMappings: "blocks", getBlockStateMappings: "block_states",
    getBlockEntityMappings: "block_entities", getSoundMappings: "sounds", getFullSoundMappings: "sounds", getEntityMappings: "entities", getParticleMappings: "particles", getArgumentTypeMappings: "argument_types",
    getAttributeMappings: "attributes", getMenuMappings: "menus", getRecipeSerializerMappings: "recipe_serializers", getSlotDisplayMappings: "slot_displays",
    getDataComponentSerializerMappings: "data_components",
  }).map(([method, name]): [string, Entry] => [`${of}.${method}/0`, table(name)]))),
  ...Object.fromEntries(["MappingData", "MappingDataBase", "BackwardsMappingData"].flatMap((of) => Object.entries({
    getNewBlockStateId: "block_states", getNewBlockId: "blocks", getNewItemId: "items", getNewParticleId: "particles", getNewAttributeId: "attributes", getNewSoundId: "sounds",
  }).map(([method, name]): [string, Entry] => [`${of}.${method}/1`, mappedId(name)]))),
  ...Object.fromEntries(["FullMappings", "FullMappingsBase", "ParticleMappings"].flatMap((of): [string, Entry][] => [
    [`${of}.id/1`, "java::id_of($0, $1)?"],
    [`${of}.mappedId/1`, "java::mapped_id_of($0, $1)?"],
    [`${of}.identifier/1`, "java::name_of($0, $1)? -> own?"],
    [`${of}.mappedKeyFromMappedId/1`, (body, node) => own(`java::mapped_name_of(${body.expression(node.of!).code}, ${body.copy(node.args[0]!)})?.map(|it| java::Key::of(&it)).transpose()?`, node.t!, true)],
    [`${of}.mappedIdentifier/1`, (body, node) => own(`java::${node.sig[0] === "int" ? "mapped_name_of" : "new_name_of"}(${body.expression(node.of!).code}, ${node.sig[0] === "int" ? body.copy(node.args[0]!) : body.text(body.expression(node.args[0]!), node.args[0]!)})?`, node.t!, true)],
  ])),
  ...Object.fromEntries(["MappingData", "MappingDataBase"].map((of): [string, Entry] => [`${of}.getOldItemId/1`, (body, node) => {
    const it = body.expression(node.of!);
    // `BackwardsMappingData` has its own
    if (body.around.step?.isBackwards || !it.code.includes("tables::")) return refuse(node, "an old item of an unknown step");
    return own(`java::old_item_id(${it.code}.items.as_ref(), ${body.copy(node.args[0]!)})?`, "int");
  }])),
  "MappingData.getPaintingMappings/0": table("paintings"),
  "MappingDataBase.getPaintingMappings/0": table("paintings"),
  "Mappings.getNewIdOrDefault/2": "java::new_id_or($0, $1, $2)?",
  "KeyMappings.idToKey/1": (body, node) => {
    const it = body.expression(node.of!);
    if (it.symbol === "names") return { code: `java::name_at(${it.code}, ${body.copy(node.args[0]!)})`, type: node.t!, mode: "ref", optional: true };
    return { code: `${paren(body.present(it, node, false).code)}.id_to_key(${body.copy(node.args[0]!)})`, type: node.t!, mode: "ref", optional: true };
  },
  "KeyMappings.size/0": "$0.len() as i32",
  "new KeyMappings/1": (body, node) => (node.sig![0] === "java.lang.String[]" ? own(`KeyMappings::sent(${body.owned(body.expression(node.args[0]!), node.args[0]!)})`, node.t!) : refuse(node, "names of another kind")),
  // `getItemMappings().inverse()`, which only is there to be asked
  "BiMappings.inverse/0": (body, node) => symbol("inverse", node.t!, body.expression(node.of!).code),
  "Mappings.getNewId/1": (body, node) => {
    const of = body.expression(node.of!);
    if (of.symbol === "inverse") return own(`java::back_id(${of.code}, ${body.copy(node.args[0]!)})?`, "int");
    return body.template("java::new_id($0, $1)?", node, false);
  },

  // Packets
  "PacketWrapper.passthrough/1": (body, node) => {
    const type = ofType(body, node.args[0]!);
    return part(body, node, type, `${packet(body, node).code}.passthrough(${type.code})?`);
  },
  "PacketWrapper.read/1": (body, node) => {
    const type = ofType(body, node.args[0]!);
    return own(`${packet(body, node).code}.read(${type.code})?`, inside(type), type.optional);
  },
  "PacketWrapper.write/2": (body, node) => {
    const type = ofType(body, node.args[0]!);
    const value = given(body, node.args[1]!, type);
    const to = packet(body, node).code;
    // Rust wants the packet before it looks at what is read from it
    return nothing(isUsed(value, to) ? `{\nlet value = ${value};\n${to}.write(${type.code}, value)\n}` : `${to}.write(${type.code}, ${value})`);
  },
  "PacketWrapper.passthroughAndMap/2": (body, node) => {
    const [type, mapped] = [ofType(body, node.args[0]!), ofType(body, node.args[1]!)];
    const to = packet(body, node).code;
    if (!!type.optional !== !!mapped.optional) {
      const value = mapped.optional ? `Some(${to}.read(${type.code})?)` : `${to}.read(${type.code})?.ok_or(NULL)?`;
      return own(`{\nlet value = ${value};\njava::write_same(${to}, ${mapped.code}, value)\n}`, inside(type), mapped.optional);
    }
    const [read, written] = [unboxed(inside(type)), unboxed(inside(mapped))];
    if (isNumber(read) && isNumber(written) && read !== written) return own(`{\nlet value = ${body.number(`${to}.read(${type.code})?`, read, written)};\n${to}.write(${mapped.code}, value);\nvalue\n}`, inside(mapped));
    return part(body, node, type, `${to}.passthrough_and_map(${type.code}, ${mapped.code})?`);
  },
  "PacketWrapper.get/2": (body, node, change) => {
    const type = ofType(body, node.args[0]!);
    const code = `${packet(body, node).code}.get${change ? "_mut" : ""}(${type.code}, ${index(body, node.args[1]!)})?`;
    if (change) return part(body, node, type, code);
    if (body.kind(inside(type), node) === "copy") return own(`*${code}`, inside(type), type.optional);
    return { code: type.optional ? `${code}.as_ref()` : code, type: inside(type), mode: "ref", optional: type.optional };
  },
  "PacketWrapper.set/3": (body, node) => {
    const type = ofType(body, node.args[0]!);
    const [to, value] = [packet(body, node).code, given(body, node.args[2]!, type)];
    const code = `${to}.set(${type.code}, ${index(body, node.args[1]!)}, `;
    return nothing(isUsed(value, to) ? `{\nlet value = ${value};\n${code}value)?\n}` : `${code}${value})?`);
  },
  "PacketWrapper.is/2": (body, node) => own(`${packet(body, node).code}.is(${ofType(body, node.args[0]!).code}, ${index(body, node.args[1]!)})`, "boolean"),
  "EntityTrackerBase.user/0": (body, node) => symbol("user", node.t!, context(body, node)),
  "PacketWrapper.user/0": (body, node) => symbol("user", node.t!, context(body, node)),
  "PacketWrapper.cancel/0": "*$0.cancel()",
  "PacketWrapper.isCancelled/0": "$0.is_cancelled()",
  "PacketWrapper.setCancelled/1": "*$0.set_cancelled($1)",
  "PacketWrapper.resetReader/0": "*$0.reset_reader()",
  "PacketWrapper.rewindReader/1": (body, node) => nothing(`${packet(body, node).code}.rewind_reader(${index(body, node.args[0]!)})`),
  "PacketWrapper.passthroughAll/0": "*$0.passthrough_all()?",
  "PacketWrapper.clearInputBuffer/0": "*$0.clear_input()",
  "PacketWrapper.clearPacket/0": (body, node) => nothing(`${body.keptFromPacket(node)}${packet(body, node).code}.clear()`),
  "PacketWrapper.setPacketType/1": "*$0.set_packet_type($1)",
  "PacketWrapper.create/1": (body, node) => create(body, node, null),
  "PacketWrapper.create/2": (body, node) => create(body, node, /UserConnection$/.test(node.sig[1]!) ? null : node.args[1]!),
  "PacketWrapper.create/3": (body, node) => (node.args[1]!.k === "lit" && node.args[1]!.c === undefined ? create(body, node, null) : refuse(node, "a packet that begins with bytes")),
  "PacketWrapper.send/1": send("send"),
  "PacketWrapper.send/2": (body, node, change) => {
    const isPast = node.args[1]!.c;
    return typeof isPast === "boolean" ? (send(isPast ? "send" : "send_through") as Extract<Entry, Function>)(body, node, change) : refuse(node, "a packet whose way isn't known");
  },
  "PacketWrapper.sendFuture/1": send("send"),
  "PacketWrapper.sendAfter/2": (body, node) => {
    const [it, first] = [packet(body, node), asGiven(body, node.args[0]!)];
    const context = body.around.context ?? refuse(node, "a connection while a step is registered");
    if (isOwnPacket(it) && (it.code === "wrapper" || !body.isLastUse(node.of!))) return refuse(node, "sending a packet behind another one that is needed again");
    const follower = isOwnPacket(it) ? `${it.code}.take()` : it.code;
    const to = first.startsWith("&mut ") ? first.slice(5) : first;
    // It can be a later step, which this connection may not have
    const named = node.args[1]!.k === "call" ? null : classLiteral(body, node.args[1]!);
    if (named && !body.around.of.name.startsWith(named.slice(0, named.lastIndexOf(".") + 1))) {
      const step = JSON.stringify(named.slice(named.lastIndexOf(".") + 1));
      return nothing(`{\nlet packet = ${follower};\nlet step = ${context}.route().place_of(${step}).ok_or(java::NULL)?;\n${to}.add_follower(step, packet);\n}`);
    }
    return nothing(it.code.startsWith("{") ? `{\nlet packet = ${follower};\n${to}.add_follower(${context}.step, packet);\n}` : `${to}.add_follower(${context}.step, ${follower})`);
  },
  "PacketWrapper.sendToServer/1": send("send_to_server"),
  "PacketWrapper.scheduleSend/1": send("send_later"),
  "PacketWrapper.scheduleSend/2": (body, node) => (node.args[1]!.c === false ? send("send_through_later") : send("send_later"))(body, node),
  "PacketWrapper.scheduleSendToServer/1": send("send_later"),

  // What a class of handlers does, one after the other
  "PacketHandlers.map/1": (body, node) => {
    const transformer = body.world.transformer(body, node.args[0]!);
    if (transformer) return nothing(transformer);
    const type = ofType(body, node.args[0]!);
    return nothing(`wrapper.passthrough(${type.code})?`);
  },
  "PacketHandlers.map/2": (body, node) => {
    const [type, mapped] = [ofType(body, node.args[0]!), node.args[1]!];
    const transformer = body.world.transformer(body, mapped, node.args[0]!);
    if (transformer) return nothing(transformer);
    if (!body.program.is(mapped.t!, "com.viaversion.viaversion.api.type.Type")) return refuse(node, "a value that something else changes");
    const to = ofType(body, mapped);
    const [read, written] = [unboxed(inside(type)), unboxed(inside(to))];
    if (isNumber(read) && isNumber(written) && read !== written) return nothing(`{\nlet value = wrapper.read(${type.code})?;\nwrapper.write(${to.code}, ${body.number("value", read, written)});\n}`);
    return nothing(`wrapper.passthrough_and_map(${type.code}, ${to.code})?`);
  },
  "PacketHandlers.read/1": (body, node) => nothing(`wrapper.read(${ofType(body, node.args[0]!).code})?`),
  "PacketHandlers.create/2": (body, node) => {
    const type = ofType(body, node.args[0]!);
    return nothing(`wrapper.write(${type.code}, ${given(body, node.args[1]!, type)})`);
  },
  "PacketHandlers.handler/1": (body, node) => {
    const it = node.args[0]!;
    const wrapper: Value = { code: "wrapper", type: "com.viaversion.viaversion.api.protocol.packet.PacketWrapper", mode: "mut" };
    if (it.k === "lambda") return nothing(`{\n${body.inline(it, [wrapper], false)}\n}`);
    if (it.k === "call" || it.k === "id") {
      const own = it.k === "id" ? body.world.partByHand(body, body.variables.get(it)?.node ?? it, it.n!) : null;
      if (own) return handled(body, it, own);
      const field = it.k === "id" ? body.world.fieldHandler(body, it) : null;
      if (it.k === "call" && it.n === "getHandler" && /TagRewriter$/.test(simple(it.o ?? ""))) return nothing(`rewriter::tag::handle_until(RULES, wrapper, ${context(body, node)}, Some(${body.copy(it.args[0])}))?`);
      if (field) return handled(body, it, field);
      const [inner, given] = it.k === "id" ? [body, body.functionOf(it)] : body.world.givenHandler(body, it);
      if (given.k === "lambda") return nothing(`{\n${inner.inline(given, [wrapper], false)}\n}`);
      return handled(body, it, inner.world.handlerOf(inner, given));
    }
    if (it.k === "ref" || it.k === "sel") return handled(body, it, body.world.handlerOf(body, it));
    return nothing(body.world.call(body, { ...it, handled: wrapper }, body.program.method(it.o ?? "", it.n!, it.sig ?? []) ?? refuse(it, `${simple(it.o ?? "?")}.${it.n} as a handler`), null).code);
  },

  // The connection
  "Object2IntMap.containsValue/1": (body, node) => {
    const map = node.of!;
    return isConstants(body, map) ? own(`java::key_of(${constants(body, map)}, ${body.copy(node.args[0]!, "int")}).is_some()`, "boolean") : refuse(node, "whether a map that grows has a value");
  },
  "Objects.requireNonNullElse/2": (body, node) => {
    const [first, other] = (node.args as Node[]).map((it) => body.expression(it));
    const code = body.owned(other!, node.args[1]!, node.t!);
    return own(`${paren(body.optionalOwned(first!, node.args[0]!, node.t!))}${code.includes("?") ? `.unwrap_or(${code})` : `.unwrap_or_else(|| ${code})`}`, node.t!);
  },
  "Objects.requireNonNull/1": (body, node, change) => body.present(body.expression(node.args[0]!, change), node, change),
  "Objects.requireNonNull/2": (body, node, change) => body.present(body.expression(node.args[0]!, change), node, change),
  // What goes wrong there only costs the packet
  "PacketHandlers.handlerSoftFail/1": (body, node, change) => {
    const { code } = (API["PacketHandlers.handler/1"] as Extract<Entry, Function>)(body, node, change);
    return nothing(`{\nlet result = (|| -> Result<(), Error> {\n${code};\nOk(())\n})();\njava::or_cancel(wrapper, result)?\n}`);
  },
  "UserConnection.getEntityTracker/1": tracker,
  "EntityRewriter.tracker/1": tracker,
  // Only what says something by being there
  "UserConnection.put/1": (body, node) => {
    const made = node.args[0]!;
    const of = body.program.classes.get(erased(made.t!));
    if (made.k !== "new" || made.body || !of) return refuse(node, "something that the connection keeps from now on");
    body.world.struct(of, node);
    if (body.world.isPutLater(of) && of.node.kind === "record") {
      const values = [...of.fields].filter(([, it]) => !it.static).map(([name, it], index) => `${variable(name)}: ${body.world.isOptional(of, it) ? body.optionalOwned(body.expression(made.args[index]!), made.args[index]!, it.t!) : body.owned(body.expression(made.args[index]!), made.args[index]!, it.t!)}`);
      return nothing(`{\nlet value = ${body.types(of.name, node).rust} { ${values.join(", ")} };\n*${context(body, node)}.storage::<Option<_>>()? = Some(value)\n}`);
    }
    if (body.world.isPutLater(of) && made.args.length === 0) return nothing(`*${context(body, node)}.storage::<Option<_>>()? = Some(${body.types(of.name, node).rust}::default())`);
    if (of.fields.size > 0) return refuse(node, "something that the connection keeps from now on");
    return nothing(`${context(body, node)}.storage::<${body.types(of.name, node).rust}>()?`);
  },
  "UserConnection.remove/1": (body, node) => {
    const of = classLiteral(body, node.args[0]!);
    const code = `${context(body, node)}.storage::<Option<${body.types(of, node).rust}>>()?`;
    return isStatement(node) ? nothing(`*${code} = None`) : own(`${code}.take()`, of, true);
  },
  "UserConnection.has/1": (body, node) => {
    const of = classLiteral(body, node.args[0]!);
    if (!body.world.isPutLater(body.program.classes.get(erased(of))!)) return refuse(node, "whether the connection has something that it always has");
    return own(`${context(body, node)}.storage::<Option<${body.types(of, node).rust}>>()?.is_some()`, "boolean");
  },
  "UserConnection.storables/1": (body, node) => symbol("stored", node.t!, context(body, node)),
  "UserConnection.get/1": (body, node) => symbol("stored", node.t!, context(body, node), true),
  "UserConnection.getProtocolInfo/0": (body, node) => symbol("info", node.t!, context(body, node)),
  "ProtocolInfo.serverProtocolVersion/0": "$0.route().server()",
  "ProtocolInfo.protocolVersion/0": "$0.route().client()",
  "ProtocolInfo.getUsername/0": "$0.connection.username.clone() -> own?",
  "ProtocolInfo.getUuid/0": "$0.connection.uuid -> own?",
  "ProtocolInfo.setClientState/1": "*$0.connection.client_state = $1",
  "ProtocolInfo.setServerState/1": "*$0.connection.server_state = $1",
  "ProtocolInfo.getClientState/0": "$0.connection.client_state",
  "ProtocolInfo.getServerState/0": "$0.connection.server_state",
  "UserConnection.isClientSide/0": () => own("true", "boolean"),
  "UserConnection.isServerSide/0": () => own("false", "boolean"),

  "UserConnection.disconnect/1": (body, node) => nothing(`${context(body, node)}.disconnect(${body.text(body.expression(node.args[0]!), node.args[0]!)})`),

  // Entities
  "EntityTracker.hasEntity/1": "$0.entity($1).is_some()",
  "EntityTracker.clientEntityId/0": "$0.world().client_entity.ok_or(NULL)?",
  "EntityTracker.hasClientEntityId/0": "$0.world().client_entity.is_some()",
  "EntityTracker.currentWorld/0": "$0.world().name.as_deref() -> ref?",
  "EntityTracker.currentWorldSectionHeight/0": "$0.world().sections",
  "EntityTracker.currentMinY/0": "$0.world().min_y",
  "EntityTracker.currentDimensionId/0": "$0.world().dimension",
  "EntityTracker.biomesSent/0": "$0.world().biomes",
  "EntityTracker.setBiomesSent/1": "*$0.world().biomes = $1",
  "EntityTracker.dimensionData/1": (body, node) => (isText(node.sig[0]) ? own(`rewriter::entity::dimension(${body.expression(node.of!).code}, ${body.text(body.expression(node.args[0]!), node.args[0]!)})`, node.t!, true) : refuse(node, "a dimension by its id")),
  "EntityTracker.setDimensions/1": (body, node) => nothing(`rewriter::entity::set_dimensions(${body.expression(node.of!).code}, ${body.owned(body.expression(node.args[0]!), node.args[0]!)})?`),
  "DimensionData.id/0": "$0.id",
  "new DimensionDataImpl/2": "rewriter::entity::dimension_of($1, $2r)?",
  "EntityTracker.setCurrentWorldSectionHeight/1": "$0.world().sections = $1",
  "EntityTracker.setCurrentMinY/1": "$0.world().min_y = $1",
  "EntityTracker.setCurrentWorld/1": (body, node) => nothing(`${body.expression(node.of!).code}.world().name = Some(${body.owned(body.expression(node.args[0]!), node.args[0]!)})`),
  "EntityTracker.setInstaBuild/1": (body, node) => nothing(`${body.expression(node.of!).code}.world().insta_build = ${body.copy(node.args[0]!)}`),
  "EntityTracker.canInstaBuild/0": "$0.world().insta_build",
  "EntityTracker.entityType/1": "$0.entity($1) -> own?",
  "EntityTracker.addEntity/2": (body, node) => {
    const connection = body.expression(node.of!).code;
    const [id, type] = [body.copy(node.args[0]!), body.copy(node.args[1]!)];
    // What the tracker of the step does before it
    const before = body.world.beforeAdd(body.around.step);
    if (before && isStatement(node)) return nothing(`{\nlet (id, kind) = (${id}, ${type});\n${before}(${connection}, id, kind)?;\n${connection}.add_entity(id, kind)?;\n}`);
    if (before) return refuse(node, "an entity that a step adds in its own way");
    // Whoever wants the entity finds it by its id
    if (isStatement(node)) return nothing(`${connection}.add_entity(${id}, ${type})?`);
    return { code: "", type: node.t!, mode: "symbol", symbol: "tracked", made: { code: `{\n${connection}.add_entity(${id}, ${type})?;\n${id}\n}`, keep: (name) => `${connection}|${name}` } };
  },
  "EntityTracker.removeEntity/1": "rewriter::entity::remove($rules, $0, $1)?",
  "EntityTracker.clearEntities/0": "rewriter::entity::clear_others($0, $rules)?",
  "EntityTracker.setClientEntityId/1": "rewriter::entity::set_client_entity($0, $rules, $1)?",
  "EntityTracker.entity/1": (body, node) => symbol("tracked", node.t!, `${body.expression(node.of!).code}|${body.copy(node.args[0]!)}`, true),
  "TrackedEntity.entityType/0": (body, node) => {
    const [connection, id] = body.expression(node.of!).code.split("|");
    return own(`${connection}.entity(${id}).ok_or(NULL)?`, node.t!);
  },
  "TrackedEntity.get/1": (body, node) => {
    const it = body.expression(node.of!);
    const [connection, id] = it.code.split("|");
    const rust = body.types(classLiteral(body, node.args[0]!), node).rust;
    return { code: it.optional ? `${connection}.note_of::<${rust}>(${id})?` : `${connection}.note::<${rust}>(${id})`, type: node.t!, mode: "mut", optional: true, entity: id! };
  },
  "TrackedEntity.hasSentEntityData/0": (body, node) => {
    const [connection, id] = body.expression(node.of!).code.split("|");
    return own(`${connection}.has_sent(${id})`, "boolean");
  },
  "TrackedEntity.has/1": (body, node) => {
    const [connection, id] = body.expression(node.of!).code.split("|");
    return own(`${connection}.note::<${body.types(classLiteral(body, node.args[0]!), node).rust}>(${id}).is_some()`, "boolean");
  },
  "TrackedEntity.put/1": (body, node) => {
    const [connection, id] = body.expression(node.of!).code.split("|");
    const [given, it] = [node.args[0]!, body.expression(node.args[0]!)];
    // From here on its name stands for the one that the entity has
    const isMoved = it.mode === "place" && !!it.of && body.isMoved(given, { code: `${connection}.note::<${body.types(given.t!, given).rust}>(${id})`, type: given.t!, mode: "mut", optional: true, path: true, entity: id! });
    const note = isMoved && !it.optional ? it.code : body.owned(it, given);
    // Whoever asks the connection which entity it is asks first
    if (id!.startsWith(`${connection}.`)) return nothing(`{\nlet entity = ${id};\n${connection}.set_note(entity, ${note})\n}`);
    return nothing(`${connection}.set_note(${id}, ${note})`);
  },
  "EntityType.isOrHasParent/1": (body, node) => {
    // Before 1.14 each version had types of its own, which don't have to be those that a step knows its entities by
    const old = /^entity_type!\((ENTITY_TYPES_1_(?:[89]|1[0-3])), /.exec(body.expression(node.args[0]!).code)?.[1];
    return body.template(old ? `tables::${old}.is_or_has_parent($0, $1)` : "$rules.entity_types().is_or_has_parent($0, $1)", node, false);
  },
  // Without a type of its own it is what all of them are
  "EntityTypeUtil.getTypeFromId/3": (body, node) => {
    const of = simple(node.args[0]!.o ?? "").match(/^EntityTypes(\d\w*)$/)?.[1] ?? refuse(node, "the types of an unknown version");
    return own(`java::entity_type_of(&tables::ENTITY_TYPES_${of}, ${body.copy(node.args[1]!)})?`, node.t!);
  },
  ...Object.fromEntries(["1_8", "1_9", "1_10", "1_11", "1_12", "1_13"].flatMap((version): [string, Entry][] => {
    const [entities, objects] = [`tables::ENTITY_TYPES_${version}`, `tables::OBJECT_TYPES_${version}`];
    return [
      [`EntityTypes${version}.EntityType.findById/1`, (body, node) => own(`${entities}.by_id(${body.copy(node.args[0]!, "int")})`, node.t!, true)],
      [`EntityTypes${version}.EntityType.getId/0`, `${entities}.id($0)`],
      [`EntityTypes${version}.ObjectType.findById/2`, (body, node) => own(`${objects}.by_id(${body.copy(node.args[0]!, "int")}, ${body.copy(node.args[1]!, "int")})`, node.t!, true)],
      [`EntityTypes${version}.ObjectType.getEntityType/2`, (body, node) => own(`${objects}.by_id(${body.copy(node.args[0]!, "int")}, ${body.copy(node.args[1]!, "int")}).map(crate::data::ObjectType::kind)`, node.t!, true)],
      [`EntityTypes${version}.ObjectType.values/0`, (_, node) => ({ code: `${objects}.iter()`, type: node.t!, mode: "symbol", symbol: "objects" })],
      [`EntityTypes${version}.ObjectType.getId/0`, "$0.id()"],
      [`EntityTypes${version}.ObjectType.getData/0`, "$0.data()"],
      [`EntityTypes${version}.ObjectType.getType/0`, "$0.kind()"],
    ];
  })),
  "EntityType.is/1": "$0 == $1",
  "EntityType.id/0": idOfEntity,
  "EntityType.getId/0": idOfEntity,
  "EntityData.id/0": "$0.index",
  "EntityData.value/0": dataValue,
  "EntityData.getValue/0": dataValue,

  "EntityTracker.registryKeys/1": (body, node) => ({ code: `${body.expression(node.of!).code}.registry(${body.text(body.expression(node.args[0]!), node.args[0]!)})?`, type: node.t!, mode: "symbol", symbol: "names" }),
  "KeyMappings.keyToId/1": (body, node) => {
    const [it, name] = [body.expression(node.of!), body.text(body.expression(node.args[0]!), node.args[0]!)];
    return own(it.symbol === "names" ? `java::place_of(${it.code}, ${name})` : `${paren(body.present(it, node, false).code)}.key_to_id(${name}).unwrap_or(-1)`, "int");
  },

  // Text
  "String.equals/1": (body, node) => {
    const [a, b] = [body.expression(node.of!), body.expression(node.args[0]!)];
    if (!isText(b.type) && b.type !== "null") return refuse(node, `whether text is a ${simple(b.type)}`);
    if (b.optional) return own(`${body.optionalText(b)} == Some(${body.text(a, node.of!)})`, "boolean");
    return own(`${body.text(a, node.of!)} == ${body.text(b, node.args[0]!)}`, "boolean");
  },
  "String.equalsIgnoreCase/1": "java::equals_ignore_case($0s, $1s?)",
  "String.length/0": "java::length($0s)",
  "String.isEmpty/0": "$0.is_empty()",
  "String.startsWith/1": "$0.starts_with($1)",
  "String.endsWith/1": "$0.ends_with($1)",
  "String.contains/1": "$0.contains($1s)",
  "String.substring/1": "java::substring($0s, $1, None)?",
  "String.substring/2": "java::substring($0s, $1, Some($2))?",
  "String.indexOf/1": (body, node) => own(`java::index_of(${body.text(body.expression(node.of!), node.of!)}, ${part_(body, node)})`, "int"),
  "String.indexOf/2": (body, node) => own(`java::index_from(${body.text(body.expression(node.of!), node.of!)}, ${part_(body, node)}, ${body.copy(node.args[1]!)})`, "int"),
  "String.split/1": (body, node) => {
    const all = node.args[0]!.c;
    const by = typeof all === "string" && /^\\[^\w\s]$/.test(all) ? all[1] : all;
    if (typeof by !== "string" || by.length !== 1 || (by === all && ".$|()[{^?*+\\".includes(by))) return refuse(node, "a split by an expression");
    return own(`java::split(${body.text(body.expression(node.of!), node.of!)}, ${string(by)})`, node.t!);
  },
  "String.lastIndexOf/1": (body, node) => own(`java::last_index_of(${body.text(body.expression(node.of!), node.of!)}, ${part_(body, node)})`, "int"),
  "String.replace/2": (body, node) => {
    if (node.sig[0] === "char") {
      const [from, to] = node.args.map((it) => (typeof it.c === "number" ? string(String.fromCharCode(it.c)) : refuse(it, "a character that a variable has")));
      return own(`${body.text(body.expression(node.of!), node.of!)}.replace(${from}, ${to})`, node.t!);
    }
    return own(`${paren(body.text(body.expression(node.of!), node.of!))}.replace(${node.args.map((it) => body.text(body.expression(it), it)).join(", ")})`, node.t!);
  },
  // Bytes that aren't text become a sign for that, in Java too
  "new String/2": (body, node) => {
    const of = node.args[1]!;
    if ((of.k !== "sel" && of.k !== "id") || of.n !== "UTF_8") return refuse(node, "a text of bytes of another kind");
    return own(`String::from_utf8_lossy(&${paren(body.expression(node.args[0]!).code)}).into_owned()`, "java.lang.String");
  },
  "String.getBytes/1": (body, node) => {
    const of = node.args[0]!;
    if ((of.k !== "sel" && of.k !== "id") || of.n !== "UTF_8") return refuse(node, "the bytes of a text of another kind");
    return own(`${paren(body.owned(body.expression(node.of!), node.of!))}.into_bytes()`, node.t!);
  },
  // `Joiner.on('\0').join(all)`
  "Joiner.join/1": (body, node) => {
    const on = node.of!;
    if (on.k !== "call" || on.n !== "on" || typeof on.args[0]!.c !== "number") return refuse(node, "texts that are put together");
    return own(`${paren(body.expression(node.args[0]!).code)}.join(${string(String.fromCharCode(on.args[0]!.c))})`, "java.lang.String");
  },
  "ChatColorUtil.isColorCode/1": "rewriter::colors::is_code($1)",
  "ChatColorUtil.getColorOrdinal/1": "rewriter::colors::ordinal($1)",
  "ChatColorUtil.stripColor/1": "rewriter::colors::strip($1s)",
  ...Object.fromEntries(([["fromLegacy", false], ["fromLegacyPrefix", true]] as const).map(([name, isPrefix]): [string, Entry] => [`ChatUtil.${name}/3`, `rewriter::colors::from_legacy($1s, $2, $3 as usize, ${isPrefix})`])),
  "String.regionMatches/5": (body, node) => {
    const [ignores, from, prefix, at] = node.args as [Node, Node, Node, Node];
    if (ignores.c !== true || from.c !== 0 || at.c !== 0) return refuse(node, "whether parts of two texts are the same");
    return own(`java::equals_ignore_case(&java::substring(${body.text(body.expression(node.of!), node.of!)}, 0, Some(${body.copy(node.args[4]!)}))?, Some(${body.text(body.expression(prefix), prefix)}))`, "boolean");
  },
  "Ints.tryParse/1": (body, node) => own(`java::try_parse(${body.text(body.expression(node.args[0]!), node.args[0]!)})`, "java.lang.Integer", true),
  "String.toLowerCase/0": "java::lower_case($0s)",
  "String.toLowerCase/1": "java::lower_case($0s)",
  "String.toUpperCase/1": "java::upper_case($0s)",
  "String.concat/1": "format!(\"{}{}\", $0s, $1)",
  "String.charAt/1": "java::char_at($0s, $1)?",
  "new StringBuilder/0": "String::new()",
  "new StringBuilder/1": (body, node) => (isText(node.sig![0]!) ? own(body.owned(body.expression(node.args[0]!), node.args[0]!, "java.lang.String"), node.t!) : refuse(node, "a text of a size")),
  "StringBuilder.append/1": (body, node) => {
    const parts: Call[] = [];
    let to: Node = node;
    for (; to.k === "call" && to.n === "append"; to = to.of!) parts.unshift(to as Call);
    if (to.k !== "id") return refuse(node, "a text that is built in the place where it is used");
    const target = paren(body.present(body.expression(to, true), to, true).code);
    return nothing(parts.map((it) => {
      const [given, type] = [it.args[0]!, it.sig[0]!];
      if (type === "char") return `${target}.push(${typeof given.c === "number" ? `'${String.fromCharCode(given.c)}'` : `java::character(${body.copy(given, "char")})`})`;
      if (type === "java.lang.String") return `${target}.push_str(${body.text(body.expression(given), given)})`;
      if (type === "int" || type === "long") return `${target}.push_str(&${body.copy(given, type)}.to_string())`;
      if (type === "java.lang.Object" && unboxed(given.t!) === "char") return `${target}.push(java::character(${body.copy(given, "char")}))`;
      if (type === "java.lang.Object" && simple(given.t!) === "CompoundTag") return `${target}.push_str(&crate::text::tag_text(${body.shared(body.expression(given), given)})?.to_utf8())`;
      return refuse(given, `a ${simple(type)} at the end of a text`);
    }).join(";\n"));
  },
  "StringBuilder.toString/0": "$0.clone()",
  "String.trim/0": "java::trim($0s)",
  "Character.toString/1": "java::character($1).to_string() -> own",
  "Character.isDigit/1": "java::is_digit($1) -> own",
  // Its text, when somebody asks for it
  "Tag.getValue/0": (body, node) => symbol("value of a tag", node.t!, body.shared(body.expression(node.of!), node.of!)),
  "Object.toString/0": (body, node) => {
    const it = body.expression(node.of!);
    if (simple(node.of!.t!) === "Key") return own(`java::namespaced(${paren(body.present(it, node.of!, false).code)}.original())`, node.t!);
    return it.symbol === "value of a tag" ? own(`java::value_text(${it.code})?`, node.t!) : refuse(node, "the text of an object");
  },
  "Short.valueOf/1": "java::parse_short($1s?)?",
  "Integer.parseInt/1": "java::parse_int($1s?)?",
  "System.getProperty/2": (_, node) => own(typeof node.args[1]!.c === "string" ? JSON.stringify(node.args[1]!.c) : refuse(node, "a setting of the program"), node.t!),
  "Set.toArray/1": (body, node) => ({ code: `${paren(body.present(body.expression(node.of!), node, false).code)}.in_order()?.cloned().collect::<Vec<_>>()`, type: node.t!, mode: "own" }),
  // The value of a tag with any kind of number
  "Number.floatValue/0": (body, node, change) => {
    const get = node.of as Node;
    if (get.k !== "call" || get.n !== "getValue" || simple(get.o ?? "") !== "NumberTag") return own(`java::float_of(${numberIn(body, node)})?`, "float");
    return body.expression({ ...get, n: "asFloat", t: "float" } as Node, change);
  },
  "Objects.equals/2": (body, node) => {
    if (!node.args.every((it) => isText(it.t!))) return refuse(node, "whether two objects are equal");
    const [a, b] = node.args.map((it) => {
      const value = body.expression(it);
      if (!value.optional) return `Some(${body.text(value, it)})`;
      return value.mode === "ref" ? value.code : `${paren(value.code)}.as_deref()`;
    });
    return own(`${a} == ${b}`, "boolean");
  },
  "Integer.toString/1": "$1.to_string()",
  "String.valueOf/1": (body, node) => (node.sig![0] === "int" ? own(`${body.copy(node.args[0]!)}.to_string()`, node.t!) : refuse(node, `the text of a ${node.sig![0]}`)),
  "Arrays.copyOf/2": (body, node) => {
    const [list, length] = node.args as [Node, Node];
    const text = (it: Node) => JSON.stringify(it, (key, value) => (key === "loops" || key === "lambdas" ? undefined : value));
    if (length.k !== "sel" || length.n !== "length" || text(length.of) !== text(list)) return refuse(node, "a part of a list");
    const it = body.present(body.expression(list), list, false);
    return own(`${paren(it.code)}${it.static && it.type === "java.lang.String[]" ? ".map(String::from)" : ""}.to_vec()`, node.t!);
  },
  "Arrays.fill/2": (body, node) => nothing(`${paren(body.changeable(body.expression(node.args[0]!, true), node.args[0]!))}.fill(${body.owned(body.expression(node.args[1]!), node.args[1]!, element(node.args[0]!.t!))})`),
  "Float.intBitsToFloat/1": "f32::from_bits($1 as u32)",
  "Float.isNaN/1": "$1.is_nan()",
  "Float.floatToIntBits/1": "java::float_bits($1)",
  "Key.of/1": "java::Key::of($1)?",
  "Key.original/0": "$0.original() -> ref",
  "Key.toString/0": "java::namespaced($0.original())",
  "Key.stripMinecraftNamespace/1": "strip_minecraft_namespace($1) -> ref",
  "Key.stripNamespace/1": "java::strip_namespace($1) -> ref",
  "Key.namespaced/1": "java::namespaced($1)",
  "Key.equals/1": (body, node) => (isText(node.args[0]!.t!) ? own(`java::is_key(Some(${body.expression(node.of!).code}.original()), ${body.text(body.expression(node.args[0]!), node.args[0]!)})?`, "boolean") : refuse(node, "whether two keys are the same")),
  "Key.equals/2": "java::is_key($1?, $2)?",
  "UUID.randomUUID/0": "java::random_uuid($context)",
  "UUIDUtil.randomUUID/0": "java::random_uuid($context)",

  // Numbers
  "Math.sqrt/1": "($1).sqrt()",
  "Math.floor/1": "($1).floor()",
  "Math.ceil/1": "($1).ceil()",
  "Math.max/2": (body, node) => own(`java::max(${body.copy(node.args[0]!, node.sig[0])}, ${body.copy(node.args[1]!, node.sig[1])})`, node.t!),
  "Math.min/2": (body, node) => own(`java::min(${body.copy(node.args[0]!, node.sig[0])}, ${body.copy(node.args[1]!, node.sig[1])})`, node.t!),
  "Math.abs/1": (body, node) => own(`${paren(body.copy(node.args[0]!, node.sig[0]))}.${/float|double/.test(node.t!) ? "abs" : "wrapping_abs"}()`, node.t!),
  "Math.round/1": (body, node) => own(node.sig[0] === "float" ? `java::round_f32(${body.copy(node.args[0]!)})` : `math::round(${body.copy(node.args[0]!)})`, node.t!),
  "Math.sin/1": "java::sin($1)",
  "Math.cos/1": "java::cos($1)",
  "Math.toRadians/1": "java::to_radians($1)",
  "MathUtil.clamp/3": (body, node) => own(`java::clamp(${node.args.map((it, i) => body.copy(it, node.sig[i])).join(", ")})`, node.t!),
  "MathUtil.ceilLog2/1": "ceil_log2($1) as i32",
  "Integer.byteValue/0": "$0 as i8",
  "Number.byteValue/0": (body, node) => own(`java::byte_of(${numberIn(body, node)})?`, node.t!),
  "Short.intValue/0": "i32::from($0)",
  "Byte.intValue/0": "i32::from($0)",
  "Object.equals/1": (body, node) => {
    const [of, to] = [node.of!, node.args[0]!];
    // The type of the data of an entity: an item has the same number in all versions that have ITEM1_8
    if (of.n === "type" && of.of?.n === "dataType" && simple(of.of.o ?? "") === "EntityData" && to.n === "ITEM1_8") return own(`${paren(body.expression(of.of.of!).code)}.kind == 5`, "boolean");
    if (of.k !== "call" || of.n !== "getValue" || simple(of.o ?? "") !== "EntityData" || typeof to.c !== "number") return refuse(node, "whether two objects are the same");
    return own(`java::is_int(&${paren(body.expression(of.of!).code)}.value, ${to.c})?`, "boolean");
  },
  "Short.byteValue/0": "$0 as i8",
  "Byte.shortValue/0": "$0 as i16",
  "Integer.shortValue/0": "$0 as i16",
  "Integer.intValue/0": "$0",
  "Float.intValue/0": "($0 as i32)",
  "Integer.floatValue/0": "$0 as f32",
  "Number.intValue/0": (body, node) => {
    if (node.of!.k === "cast" && simple(node.of!.a.o ?? "") === "EntityData") return own(`java::int_of(${numberIn(body, node)})?`, "int");
    const from = node.of!.k === "id" ? unboxed(body.expression(node.of!).type) : "int";
    return from === "int" || !isNumber(from) ? body.template("$0", node, false) : own(body.number(body.copy(node.of!, from), from, "int"), "int");
  },
  "Double.intValue/0": "($0 as i32)",
  "VelocityUtil.toLegacyVelocity/1": "math::to_legacy_velocity($1)",
  "Via.getConfig/0": (body, node) => symbol("config", node.t!, context(body, node)),
  "ViaVersionConfig.ignore1_20_5To1_21_4ClickItems/0": "!$0.route().settings().reads_1_20_5_click_items",
  "ViaBackwards.getConfig/0": (body, node) => symbol("config", node.t!, context(body, node)),
  "ViaRewind.getConfig/0": (body, node) => symbol("config", node.t!, context(body, node)),
  "ViaVersionConfig.handleInvalidItemCount/0": "$0.route().settings().handle_invalid_item_count",
  "ViaVersionConfig.backupNestedItems/0": "$0.route().settings().backup_nested_items",
  "ViaVersionConfig.isNoDelayShieldBlocking/0": "$0.route().settings().no_delay_shield_blocking",
  "ViaBackwardsConfig.isFix1_13FacePlayer/0": "$0.route().settings().fix_1_13_face_player",
  "ViaBackwardsConfig.handlePingsAsInvAcknowledgements/0": "$0.route().settings().handle_pings_as_inv_acknowledgements",
  "ViaRewindConfig.isReplaceAdventureMode/0": "$0.route().settings().replace_adventure",
  "ViaRewindConfig.isReplaceParticles/0": "$0.route().settings().replace_particles",
  // Milliseconds are all that anybody asks for
  "Instant.now/0": (body, node) => own(`${context(body, node)}.now()`, node.t!),
  "Instant.toEpochMilli/0": "$0",
  "ThreadLocalRandom.current/0": (body, node) => symbol("random", node.t!, context(body, node)),
  "ThreadLocalRandom.nextFloat/0": "$0.random_f32()",
  "ThreadLocalRandom.nextDouble/0": "java::random_f64($0)",
  "ThreadLocalRandom.nextInt/0": "java::random_i32($0)",
  "ThreadLocalRandom.nextInt/1": "java::random_between($0, 0, $1)?",
  "ThreadLocalRandom.nextInt/2": "java::random_between($0, $1, $2)?",
  "ThreadLocalRandom.nextGaussian/0": "java::random_gaussian($0)",
  "ThreadLocalRandom.nextBoolean/0": "(java::random_i32($0) < 0)",
  "ThreadLocalRandom.nextLong/0": "$0.random_i64()",

  // Tags
  "new CompoundTag/0": "Compound::new()",
  "new ListTag/1": (body, node) => node.args[0]!.k === "call" && /^(of|singletonList)$/.test(node.args[0]!.n!) ? own(`List::from_tags(vec![${(node.args[0]!.args as Node[]).map((it) => body.owned(body.expression(it), it, `${NBT}Tag`)).join(", ")}])`, node.t!) : own(`List::of(TagKind::${tagKind(classLiteral(body, node.args[0]!)) ?? refuse(node, "a list of any tags")})`, node.t!),
  "new ListTag/0": "List::default()",
  "new StringTag/1": "NbtText::from($1)",
  ...Object.fromEntries(["Byte", "Short", "Int", "Long", "Float", "Double"].map((it) => [`new ${it}Tag/1`, "$1"])),
  "new ByteTag/1": (body, node) => own(node.sig[0] === "boolean" ? `i8::from(${body.copy(node.args[0]!)})` : body.copy(node.args[0]!, "byte"), node.t!),
  "new IntArrayTag/1": "$1o.into_boxed_slice()",
  "new ByteArrayTag/1": "$1o.into_boxed_slice()",
  "new LongArrayTag/1": "$1o.into_boxed_slice()",
  "CompoundTag.put/2": (body, node) => {
    const pending = body.pending.get(node);
    const [key, given] = [node.args[0]!, pending ?? node.args[1]!];
    const holder = paren(body.present(body.expression(node.of!, true), node, true).code);
    const name = body.text(body.expression(key), key);
    if (body.isShared(given, node.of!)) return refuse(node, "a tag that two places have, of which one changes it");
    const kind = tagKind(given.t!);
    const method: Record<string, string> = { Compound: "compound_mut", List: "list_mut", String: "text_tag_mut", IntArray: "int_array_mut", ByteArray: "byte_array_mut" };
    const it = body.expression(given);
    const path: Value | null = kind && method[kind] ? { code: `${holder}.${method[kind]}(${name}).ok_or(NULL)?`, type: given.t!, mode: "mut", path: true } : null;
    const isMoved = !pending && path && body.isSteadyKey(key) && it.mode === "place" && it.of && body.isMoved(given, path);
    const value = isMoved ? body.convert(it.optional ? `${it.code}.ok_or(NULL)?` : it.code, it.type, `${NBT}Tag`, given) : body.owned(it, given, `${NBT}Tag`);
    // The value can be a copy of what the tag has
    const root = /^\w+(\.\w+(?![\w(]))*/.exec(holder.replace(/^[(&*\s]*(mut )?/, ""))?.[0];
    if (root && (body.isPartOf(given, root) || new RegExp(`(^|[^\\w.])${root.replaceAll(".", "\\.")}\\b`).test(value))) return nothing(`{\nlet given = ${value};\n${holder}.put(${name}, given);\n}`);
    return nothing(`${holder}.put(${name}, ${value})`);
  },
  "CompoundTag.putString/2": (body, node) => {
    const value = body.expression(node.args[1]!);
    const text = value.mode === "own" && !value.literal && !value.optional ? value.code : body.text(value, node.args[1]!);
    const [holder, name] = [paren(body.present(body.expression(node.of!, true), node, true).code), body.text(body.expression(node.args[0]!), node.args[0]!)];
    // The text can be one that the tag has
    if (text.includes(`${holder}.text_tag_mut(`)) return nothing(`{\nlet given = Tag::String(${/^[&*]/.test(text) ? `(${text})` : text}.into());\n${holder}.put(${name}, given);\n}`);
    return nothing(`${holder}.put(${name}, Tag::String(${/^[&*]/.test(text) ? `(${text})` : text}.into()))`);
  },
  ...Object.fromEntries(["Byte", "Short", "Int", "Long", "Float", "Double"].map((it) => [`CompoundTag.put${it}/2`, putNumber(it)])),
  "CompoundTag.putBoolean/2": "*$0.put($1, Tag::Byte(i8::from($2)))",
  "CompoundTag.remove/1": (body, node) => {
    const removed = body.template("*$0.remove($1) -> own?", node, true);
    const before = isStatement(node) ? body.detached(node) : "";
    return before ? nothing(`${before}${removed.code}`) : removed;
  },
  "ListTag.equals/1": (body, node) => own(`java::equals(Some(${body.shared(body.expression(node.of!), node)}), Some(${body.shared(body.expression(node.args[0]!), node)}))`, "boolean"),
  // Java casts it where it is kept, and fails there too
  "CompoundTag.removeUnchecked/1": (body, node) => {
    const kind = simple(node.t!).slice(0, -3);
    const code = `${paren(body.changeable(body.expression(node.of!, true), node.of!))}.remove(${body.text(body.expression(node.args[0]!), node.args[0]!)})`;
    if (kind === "") return own(code, node.t!, true);
    return own(`${code}.map(java::${snake(kind)}_from).transpose()?`, node.t!, true);
  },
  "CompoundTag.get/1": "$0.get~($1) -> ~?",
  "CompoundTag.contains/1": "$0.contains($1)",
  "CompoundTag.clear/0": (body, node) => nothing(`${`*${body.changeable(body.expression(node.of!, true), node.of!)}`.replace(/^\*&mut /, "")} = Compound::new()`),
  "CompoundTag.putAll/1": (body, node) => nothing(`java::put_all(${body.changeable(body.expression(node.of!, true), node.of!)}, ${body.shared(body.expression(node.args[0]!), node.args[0]!)})`),
  "CompoundTag.isEmpty/0": "$0.is_empty()",
  "CompoundTag.size/0": "$0.len() as i32",
  "CompoundTag.copy/0": "$0.clone()",
  "ListTag.copy/0": "$0.clone()",
  "StringTag.copy/0": "$0.clone()",
  "CompoundTag.getCompoundTag/1": "$0.compound~($1) -> ~?",
  "CompoundTag.getString/1": "$0.text($1) -> own?",
  "CompoundTag.getString/2": (body, node, change) =>
    node.args[1]!.k === "lit" && node.args[1]!.c === undefined
      ? body.expression({ ...node, args: [node.args[0]!], sig: [node.sig![0]!] } as Node, change)
      : body.template("$0.text_or($1, $2)", node, change),
  "CompoundTag.getStringTag/1": "$0.text_tag~($1) -> ~?",
  "CompoundTag.getNumberTag/1": "$0.number_tag($1) -> ref?",
  "CompoundTag.getIntTag/1": "$0.int_tag($1) -> own?",
  "CompoundTag.getByteTag/1": "$0.byte_tag($1) -> own?",
  "CompoundTag.getFloatTag/1": "$0.float_tag($1) -> own?",
  "CompoundTag.getIntArrayTag/1": "$0.int_array~($1) -> ~?",
  "CompoundTag.getByteArrayTag/1": "$0.byte_array~($1) -> ~?",
  "CompoundTag.getListTag/1": "$0.list~($1) -> ~?",
  "CompoundTag.getListTag/2": (body, node, change) => {
    const kind = tagKind(classLiteral(body, node.args[1]!)) ?? refuse(node, "a list of any tags");
    const code = `${paren(body.present(body.expression(node.of!, change), node, change).code)}.list_of${change ? "_mut" : ""}(${body.text(body.expression(node.args[0]!), node.args[0]!)}, TagKind::${kind})`;
    return { code, type: node.t!, mode: change ? "mut" : "ref", optional: true };
  },
  ...Object.fromEntries(["Byte", "Short", "Int", "Long", "Float", "Double"].flatMap((it): [string, string][] => [
    [`CompoundTag.get${it}/1`, `$0.${it.toLowerCase()}($1)`],
    [`CompoundTag.get${it}/2`, `$0.${it.toLowerCase()}_or($1, $2)`],
    [`${it}Tag.as${it}/0`, "$0"],
    [`NumberTag.as${it}/0`, `java::tag_to_${it.toLowerCase()}($0r)`],
  ])),
  "CompoundTag.getBoolean/1": "$0.boolean($1)",
  "CompoundTag.getBoolean/2": "$0.boolean_or($1, $2)",
  "NumberTag.asBoolean/0": (body, node) => {
    const it = body.expression(node.of!);
    return own(body.kind(it.type, node) === "copy" ? `${body.copy(node.of!)} != 0` : `java::tag_to_byte(${body.shared(it, node)}) != 0`, "boolean");
  },
  "StringTag.getValue/0": (body, node) => {
    const it = body.present(body.expression(node.of!), node, false);
    // It has to outlast what the tag has now
    const isChanged = node.of!.k === "id" && body.isMutated(node.of!);
    return own(`${paren(it.code)}.to_utf8()${isChanged ? ".into_owned()" : ""}`, node.t!);
  },
  "StringTag.setValue/1": (body, node) => nothing(`*${paren(body.changeable(body.expression(node.of!, true), node))} = (${body.text(body.expression(node.args[0]!), node.args[0]!)}).into()`),
  "IntArrayTag.getValue/0": "$0.to_vec()",
  "IntArrayTag.length/0": "($0.len() as i32)",
  "IntArrayTag.get/1": "(*java::at(&$0, $1)?)",
  "ByteArrayTag.get/1": "(*java::at(&$0, $1)? as i8)",
  "ArrayUtil.add/2": (body, node) => {
    const [all, one] = node.args as [Node, Node];
    if (node.args.length !== 2 || one.t!.endsWith("[]")) return refuse(node, "more than one thing at the end of an array");
    return own(`java::with(${body.owned(body.expression(all), all)}, ${body.owned(body.expression(one), one)})`, all.t!);
  },
  "ByteArrayTag.getValue/0": "$0.to_vec()",
  "ListTag.remove/1": (body, node) => own(`java::remove_at(${body.changeable(body.expression(node.of!, true), node.of!)}, ${body.copy(node.args[0]!, "int")})?`, node.t!),
  "ListTag.size/0": "$0.tags().len() as i32",
  "ListTag.isEmpty/0": "$0.tags().is_empty()",
  "ListTag.add/1": (body, node) => {
    const given = node.args[0]!;
    const list = body.changeable(body.expression(node.of!, true), node.of!);
    const it = body.expression(given);
    const kind = tagKind(given.t!)?.replace(/([a-z])([A-Z])/g, "$1_$2").toLowerCase();
    const path: Value = { code: `java::${kind}_tag_mut(java::last_mut(${list})?)?`, type: given.t!, mode: "mut", path: true };
    const isMoved = it.mode === "place" && it.of && body.kind(given.t!, given) === "object" && kind && body.isMoved(given, path);
    const value = isMoved ? body.convert(it.code, it.type, `${NBT}Tag`, given) : body.owned(it, given, `${NBT}Tag`);
    return nothing(`java::add(${list}, ${value})?`);
  },
  "ListTag.get/1": (body, node, change) => {
    const list = body.expression(node.of!, change);
    const code = `java::tag_at${change ? "_mut" : ""}(${change ? body.changeable(list, node.of!) : body.shared(list, node.of!)}, ${body.copy(node.args[0]!)})?`;
    return tagOf(code, element(node.of!.t!), false, change);
  },
  "Tag.copy/0": "$0.clone()",
  "TagUtil.getNamespacedCompoundTag/2": (body, node) => ({ code: `rewriter::nbt::find_compound(${body.changeable(body.expression(node.args[0]!, true), node.args[0]!)}, ${body.text(body.expression(node.args[1]!), node.args[1]!)})`, type: node.t!, mode: "mut", optional: true }),
  "TagUtil.getNamespacedCompoundTagList/2": (body, node) => ({ code: `rewriter::nbt::find_compounds(${body.changeable(body.expression(node.args[0]!, true), node.args[0]!)}, ${body.text(body.expression(node.args[1]!), node.args[1]!)})`, type: node.t!, mode: "mut", optional: true }),
  "TagUtil.getRegistryEntries/2": (body, node) => ({ code: `rewriter::nbt::entries(${body.changeable(body.expression(node.args[0]!, true), node.args[0]!)}, ${body.text(body.expression(node.args[1]!), node.args[1]!)})`, type: node.t!, mode: "mut", optional: true }),
  "TagUtil.removeNamespaced/2": "rewriter::nbt::remove($1m, $2)",
  "TagUtil.containsNamespaced/2": "rewriter::nbt::contains($1, $2)",

  // Particles
  "new Particle/1": "Particle::new($1)",
  // `enchantments::hide_unknown` is for the only one that asks for it
  "StructuredEnchantmentRewriter.setRewriteIds/1": (_, node) => (node.args[0]!.c === false ? nothing("") : refuse(node, "enchantments with new ids")),
  "Particle.id/0": "$0.id",
  "Particle.setId/1": "*$0.id = $1",
  "Particle.add/2": (body, node) => withArgument(body, node, argument(body, node.args[0]!, node.args[1]!), (it) => `add(${it})`),
  "Particle.add/3": (body, node) => withArgument(body, node, argument(body, node.args[1]!, node.args[2]!), (it) => `insert(${body.copy(node.args[0]!)}, ${it})?`),
  "Particle.set/3": (body, node) => nothing(`*${paren(body.present(body.expression(node.of!, true), node, true).code)}.argument(${body.copy(node.args[0]!)})? = ${argument(body, node.args[1]!, node.args[2]!)}`),
  "Particle.removeArgument/1": "*$0.remove($1)? -> own",
  "Particle.getArgument/1": "*$0.argument($1)? -> mut",
  "Particle.getArguments/0": (body, node, change) => ({ code: `${paren(body.present(body.expression(node.of!, change), node, change).code)}.arguments`, type: node.t!, mode: "place" }),
  "Particle.copy/0": "$0.clone()",
  "ParticleMappings.isBlockParticle/1": "rewriter::particle::is_of(RULES, $1, &rewriter::particle::BLOCKS)",
  "ParticleMappings.isItemParticle/1": `rewriter::particle::is_of(RULES, $1, &["item"])`,
  "RecipeRewriter.handleIngredient/1": (body, node) => nothing(`rewriter::recipes::ingredients(RULES, ${asGiven(body, node.args[0]!)}, ${context(body, node)}, 1)?`),
  "RecipeRewriter.handleResult/1": (body, node) => nothing(`rewriter::item_packets::item(RULES, ${asGiven(body, node.args[0]!)}, ${context(body, node)}, false)?`),
  "RecipeRewriter.rewrite/2": changedItem("client"),
  "RecipeRewriter.handleRecipeType/2": (body, node) => {
    const kind = simple(erased(node.of!.t!));
    const type = body.expression(node.args[1]!);
    const name = simple(node.sig![1]!) === "Key" ? `${paren(body.present(type, node.args[1]!, false).code)}.original()` : body.text(type, node.args[1]!);
    if (!["RecipeRewriter1_20_3", "RecipeRewriter1_20_5"].includes(kind)) return nothing(`${body.world.recipes(body, node)}(${asGiven(body, node.args[0]!)}, context, ${name})?`);
    return nothing(`rewriter::recipes::recipe(RULES, ${asGiven(body, node.args[0]!)}, context, ${name}, ${kind === "RecipeRewriter1_20_5"})?`);
  },
  // Its owner says what happens, as the platform does in Java
  "TransferProvider.connectToServer/3": "context.transfer($2, $3)",
  "new Particle.ParticleData/2": (body, node) => own(argument(body, node.args[0]!, node.args[1]!), node.t!),
  "Particle.ParticleData.write/1": (body, node) => (body.program.is(node.args[0]!.t!, `${VIA}api.protocol.packet.PacketWrapper`) ? nothing(`rewriter::particle::put(RULES, ${asGiven(body, node.args[0]!)}, ${body.shared(body.expression(node.of!), node.of!)})?`) : refuse(node, "an argument of a particle in a buffer")),
  "Particle.ParticleData.setValue/1": (body, node) => {
    const type = unboxed(node.args[0]!.t!);
    if (/Item$/.test(simple(type))) return nothing(`*${paren(body.changeable(body.expression(node.of!, true), node.of!))}.item_mut()? = ${body.owned(body.expression(node.args[0]!), node.args[0]!)}`);
    if (type !== "int" && type !== "float") return refuse(node, `the argument of a particle as a ${simple(type)}`);
    return nothing(`*${paren(body.changeable(body.expression(node.of!, true), node.of!))}.${type}_mut()? = ${body.copy(node.args[0]!)}`);
  },
  "Particle.ParticleData.getValue/0": (body, node) => {
    const type = unboxed(node.t!);
    const data = paren(body.present(body.expression(node.of!, true), node, true).code);
    if (type === "int" || type === "float") return own(`${data}.${type}()?`, type);
    if (isText(type)) return own(`${data}.text()?.to_owned()`, type);
    return simple(type) === "Item" ? { code: `${data}.item_mut()?`, type, mode: "mut" } : refuse(node, `the argument of a particle as a ${simple(type)}`);
  },

  // What the owner of a connection does
  "Via.getManager/0": (_, node) => symbol("via", node.t!),
  "ViaManager.getProviders/0": (_, node) => symbol("via", node.t!),
  "ViaProviders.get/1": (_, node) => symbol("provider", node.t!),
  // One that is written by hand is called where it is needed
  "ViaProviders.register/2": (body, node) => {
    const type = simple(node.args[1]!.t ?? "");
    return body.world.isByHand(body.around.step, type) ? nothing("") : refuse(node, `the provider ${type}`);
  },
  // Their names stand in `getStringId`, which is written by hand
  "PaintingNames1_13.init/0": () => nothing(""),
  "EntityRewriterBase.hasData/1": "RULES.entity_replacements().iter().any(|it| it.of == $1)",
  "EnchantmentRewriter.getRomanNumber/1": "rewriter::old_enchantments::roman_number(i32::from($1))",
  "Character.toUpperCase/1": "java::upper_unit($1)",
  "Integer.toHexString/1": 'format!("{:x}", $1)',
  ...Object.fromEntries([["applyInbound", "ReadFromServer"], ["applyOutbound", "WriteToServer"]].map(([name, output]): [string, Entry] => [`ConnectionOptionsProvider.${name}/3`, (body, node) =>
    nothing(`{\nlet options = Options { bits: ${body.copy(node.args[1]!, "byte")}, compression_threshold: ${body.copy(node.args[2]!, "int")} };\n${context(body, node)}.output(Output::${output}(options))\n}`)])),

  "StructuredEnchantmentRewriter.handleToServer/1": "rewriter::enchantments::to_server(RULES, $1m)?",
  "UUID.equals/1": "($0 == $1)",
  "new BitSetType/1": (body, node) => (node.args[0]!.c === 20 ? symbol("type", node.t!, "ACKNOWLEDGED_BIT_SET") : refuse(node, "a type of a set of bits")),
  "CipherUtil.encryptNonce/2": "crate::rsa::encrypt_nonce($context, $1r, $2r)?",
  "UUID.getMostSignificantBits/0": "($0 >> 64) as i64",
  "UUID.getLeastSignificantBits/0": "$0 as i64",
  "UUID.toString/0": "java::uuid($0)",
  "UUIDUtil.parseUUID/1": "java::uuid_of($1s) -> own?",
  "UUID.fromString/1": (body, node) => own(node.args[0]!.c === undefined ? `java::parse_uuid(${body.text(body.expression(node.args[0]!), node.args[0]!)})?` : `java::uuid_of(${string(node.args[0]!.c as string)}).ok_or(NULL)?`, node.t!),
  "UUIDUtil.toIntArray/1": "java::uuid_to_ints($1)",
  "UUIDUtil.fromIntArray/1": "java::uuid_of_ints(&$1)",
  "UUID.nameUUIDFromBytes/1": (body, node) => {
    const text = node.args[0]!;
    if (text.k !== "call" || text.n !== "getBytes" || !isText(text.of?.t)) return refuse(node, "a UUID of bytes that aren't a text");
    return own(`java::uuid_of_name(${body.text(body.expression(text.of!), text.of!)})`, node.t!);
  },

  // Lists, sets and maps
  ...Object.fromEntries(["Map", "HashMap", "Object2ObjectMap", "Object2ObjectOpenHashMap", "Int2IntMap", "Int2IntFunction", "Int2ObjectMap", "Int2ObjectFunction", "Object2IntMap", "Object2IntFunction"].flatMap(mapEntries)),
  ...Object.fromEntries(["Set", "HashSet", "IntSet", "IntCollection", "LongSet", "LongCollection"].flatMap(setEntries)),
  ...Object.fromEntries(mapEntries("Int2ObjectLinkedOpenHashMap")),
  "new Object2ObjectArrayMap/0": "java::Map::in_line()",
  "new Int2ObjectLinkedOpenHashMap/0": "java::Map::in_line()",
  "Int2ObjectLinkedOpenHashMap.removeFirst/0": (body, node) => own(`${filled(body, node, true)}.remove_first()?`, entry(node.of!.t!)![1]),
  "IntCollection.removeIf/1": removeIf,
  "Collection.removeIf/1": removeIf,
  // The first entry with this value
  "Collection.remove/1": (body, node) => {
    const of = node.of!;
    if (of.k !== "call" || of.n !== "values" || !isText(entry(of.of!.t!)?.[1] ?? "")) return refuse(node, "Collection.remove/1");
    const map = body.changeable(body.expression(of.of!, true), of.of!);
    const value = body.text(body.expression(node.args[0]!), node.args[0]!);
    return own(`java::remove_value(${map}, ${value})?`, "boolean");
  },
  "Collections.addAll/2": (body, node) => {
    const type = element(node.args[0]!.t!);
    return nothing(`for it in ${body.shared(body.expression(node.args[1]!), node.args[1]!)} {\n${paren(body.changeable(body.expression(node.args[0]!, true), node.args[0]!))}.${isSet(node.args[0]!.t!) ? "add" : "push"}(${body.kind(type, node) === "copy" ? "*it" : "it.clone()"})${isSet(node.args[0]!.t!) ? "?" : ""};\n}`);
  },
  // Only what is known before it runs
  "new StructuredItem/3": (body, node) => {
    const container = node.args[2]!;
    if (container.k !== "new" || container.args.length > 0) return refuse(node, "an item of components");
    return own(`Item::new(${body.copy(node.args[0]!)}, ${body.copy(node.args[1]!, "int")})`, node.t!);
  },
  "Stream.anyMatch/1": (body, node) => {
    const of = node.of as Node;
    if (of.k !== "call" || of.n !== "stream" || simple(of.o ?? "") !== "Arrays" || of.args.length !== 1) return refuse(node, "a stream of this kind");
    const list = body.expression(of.args[0]!);
    const type = element(of.args[0]!.t!);
    return own(`java::any(${paren(list.code)}.iter(), |value| ${body.function(node.args[0]!, [{ code: "value", type, mode: "ref" }], "boolean")})?`, "boolean");
  },
  "Stream.toList/0": (body, node) => body.stream(node),
  "Stream.toArray/1": (body, node) => {
    const values = known(body, node.of!);
    if (!values) {
      const all = body.collected(node.of!, element(node.t!));
      return { ...all, type: node.t! };
    }
    return { code: `&[${values.map((it) => JSON.stringify(it)).join(", ")}]`, type: node.t!, mode: "ref", static: true };
  },
  "List.indexOf/1": (body, node) => {
    const values = known(body, { ...node, k: "call", n: "stream", o: "java.util.Arrays", args: [node.of!] } as Node) ?? refuse(node, "the place in a list that isn't known here");
    return own(`java::place_in(&[${values.map((it) => JSON.stringify(it)).join(", ")}], ${body.text(body.expression(node.args[0]!), node.args[0]!)})`, "int");
  },
  "EnumSet.noneOf/1": "java::Set::without_order()",
  "Enum.values/0": (body, node) => {
    const of = body.program.classes.get(element(node.t!));
    if (of?.node.kind !== "enum") return refuse(node, "all constants");
    const rust = body.types(of.name, node).rust;
    return { code: `&[${[...of.fields.values()].filter((it) => it.s === "enum_constant").map((it) => `${rust}::${it.n}`).join(", ")}]`, type: node.t!, mode: "ref" };
  },
  "Optional.of/1": (body, node) => own(`Some(${body.owned(body.expression(node.args[0]!), node.args[0]!, element(node.t!))})`, node.t!),
  "Optional.ofNullable/1": (body, node) => own(body.optionalOwned(body.expression(node.args[0]!), node.args[0]!, element(node.t!)), node.t!),
  "Optional.empty/0": "None",
  "Optional.isPresent/0": "$0.is_some()",
  "Optional.isEmpty/0": "$0.is_none()",
  "Optional.get/0": (body, node) => {
    const it = body.expression(node.of!);
    const kind = body.kind(node.t!, node);
    return kind === "copy" ? own(`${paren(it.code)}.ok_or(NULL)?`, node.t!) : { code: `${paren(it.code)}.as_${kind === "text" ? "deref" : "ref"}().ok_or(NULL)?`, type: node.t!, mode: "ref" };
  },
  "Enum.name/0": (body, node) => {
    const of = body.program.classes.get(erased(node.of!.t!));
    if (of?.node.kind !== "enum") return refuse(node, "the name of a constant");
    const rust = body.types(of.name, node).rust;
    const cases = [...of.fields.values()].filter((it) => it.s === "enum_constant").map((it) => `${rust}::${it.n} => ${JSON.stringify(it.n)}`);
    return { code: `(match ${body.copy(node.of!)} { ${cases.join(", ")} })`, type: "java.lang.String", mode: "ref" };
  },
  "HashedStructuredItem.empty/0": "HashedItem::default()",
  "Collection.toArray/1": (body, node) => (/^(Array)?List$/.test(simple(node.of!.t!)) ? { ...body.expression(node.of!), type: node.t! } : refuse(node, "an array of something else than a list")),
  "List.toArray/1": (body, node) => ({ ...body.expression(node.of!), type: node.t! }),
  "new ArrayList/0": "Vec::new()",
  "new ArrayList/1": (_, node) => (node.sig[0] === "int" ? own("Vec::new()", node.t!) : refuse(node, "a copy of a collection")),
  "new HashMap/0": "java::Map::default()",
  "new ConcurrentLinkedQueue/0": "java::Queue::default()",
  "Queue.add/1": (body, node) => nothing(`${paren(body.present(body.expression(node.of!, true), node, true).code)}.add(${body.owned(body.expression(node.args[0]!), node.args[0]!, element(node.of!.t!))})?`),
  "Queue.poll/0": (body, node) => own(`${paren(body.present(body.expression(node.of!, true), node, true).code)}.poll()`, node.t!, true),
  "Queue.peek/0": (body, node) => ({ code: `${paren(body.present(body.expression(node.of!), node, false).code)}.peek()`, type: node.t!, mode: "ref", optional: true }),
  "Queue.isEmpty/0": "$0.is_empty()",
  "Collection.isEmpty/0": "$0.is_empty()",
  "System.currentTimeMillis/0": (body, node) => own(`${context(body, node)}.now()`, "long"),
  "new HashMap/1": (body, node) => (node.sig[0] === "int" ? own(node.args[0]!.k === "lit" ? `java::Map::of_size(${node.args[0]!.c})` : `java::Map::with_room(${body.copy(node.args[0]!, "int")})?`, node.t!) : refuse(node, "a copy of a map")),
  "new HashSet/1": (_, node) => (node.sig[0] === "int" ? own("java::Set::default()", node.t!) : refuse(node, "a copy of a set")),
  "new LinkedHashMap/0": "java::Map::in_line()",
  "new LinkedHashSet/0": "java::Set::in_line()",
  "new HashSet/0": "java::Set::default()",
  "Set.of/0": "java::Set::default()",
  "new IntOpenHashSet/0": "java::Set::in_line()",
  "new LongOpenHashSet/0": "java::Set::in_line()",
  "new IntLinkedOpenHashSet/1": (body, node) => (node.sig[0] === "int" ? own("java::Set::in_line()", node.t!) : own(`java::Set::of_line(${body.expression(node.args[0]!).code}.iter().copied())?`, node.t!)),
  // The order of the library depends on what was removed, so it is the one in which they came, decision 16
  "new Int2IntOpenHashMap/0": "java::Map::in_line()",
  "new Int2IntArrayMap/0": "java::Map::in_line()",
  "new Int2ObjectArrayMap/0": "java::Map::in_line()",
  "new Object2IntOpenHashMap/0": "java::Map::without_order()",
  "new Int2ObjectOpenHashMap/0": "java::Map::in_line()",
  "List.remove/1": (body, node) => (node.sig[0] === "int" ? own(`java::remove_from(&mut ${paren(body.present(body.expression(node.of!, true), node, true).code)}, ${body.copy(node.args[0]!, "int")})?`, element(node.of!.t!)) : !isText(element(node.of!.t!)) ? refuse(node, "to remove something from a list") : own(`java::remove_first_of(${body.changeable(body.expression(node.of!, true), node.of!)}, ${body.text(body.expression(node.args[0]!), node.args[0]!)})`, "boolean")),
  "List.add/2": (body, node) => nothing(`java::insert_at(&mut ${paren(body.present(body.expression(node.of!, true), node, true).code)}, ${body.copy(node.args[0]!, "int")}, ${body.owned(body.expression(node.args[1]!), node.args[1]!, element(node.of!.t!))})?`),
  "List.get/1": (body, node) => {
    const [list, type] = [body.present(body.expression(node.of!), node, false), element(node.of!.t!)];
    return { code: `java::at(&${paren(list.code)}, ${body.copy(node.args[0]!, "int")})?`, type, mode: "ref" };
  },
  "List.add/1": (body, node) => nothing(`${paren(body.present(body.expression(node.of!, true), node, true).code)}.push(${body.owned(body.expression(node.args[0]!), node.args[0]!, element(node.of!.t!))})`),
  ...Object.fromEntries(["List", "ArrayList", "IntList", "IntArrayList"].flatMap((of): [string, Entry][] => [
    [`${of}.size/0`, "$0.len() as i32"], [`${of}.isEmpty/0`, "$0.is_empty()"], [`${of}.clear/0`, "*$0.clear()"], [`${of}.contains/1`, contains],
  ])),
  "new IntArrayList/0": "Vec::<i32>::new()",
  "new IntArrayList/1": (body, node) =>
    node.sig[0] === "int" ? own("Vec::<i32>::new()", node.t!) : node.sig[0] === "int[]" ? own(body.owned(body.expression(node.args[0]!), node.args[0]!), node.t!) : (refuse(node, "a copy of a collection")),
  ...Object.fromEntries(["IntList", "IntArrayList", "AbstractIntList"].flatMap((of): [string, Entry][] => [
    [`${of}.add/1`, "*$0.push($1)"], [`${of}.getInt/1`, (body: Body, node: Call) => own(`*java::at(&${paren(body.present(body.expression(node.of!), node, false).code)}, ${body.copy(node.args[0]!, "int")})?`, "int")], [`${of}.toIntArray/0`, "$0.clone()"],
  ])),
  "IntCollection.toIntArray/0": (body, node) => own(`${paren(body.present(body.expression(node.of!), node, false).code)}${isSet(node.of!.t!) ? ".in_order()?.copied().collect::<Vec<i32>>()" : ".clone()"}`, node.t!),
  "Array.clone/0": "$0.clone()",

  // Items
  "Item.isEmpty/1": (body, node) => {
    const it = body.expression(node.args[0]!);
    return it.optional ? refuse(node, "an item that can be missing") : own(`${paren(it.code)}.is_empty()`, "boolean");
  },
  "ItemBase.isEmpty/0": "$0.is_empty()",
  "Item.data/0": "i32::from($0.data)",
  "Item.setData/1": "*$0.data = $1 as i16",
  "Item.isNothing/0": "$0.is_hole()",
  "ItemBase.identifier/0": "$0.id",
  "ItemBase.amount/0": "$0.amount",
  "ItemBase.setIdentifier/1": "*$0.set_id($1)?",
  "ItemBase.setAmount/1": (body, node) => nothing(`${paren(body.changeable(body.expression(node.of!, true), node))}.amount = ${body.copy(node.args[0]!, "int")}`),
  // Before 1.20.5
  "Item.tag/0": (body, node, change) => ({ code: `${paren(body.present(body.expression(node.of!, change), node, change).code)}.tag`, type: node.t!, mode: "place", optional: true }),
  "List.clear/0": (body, node) => {
    const it = body.expression(node.of!, true);
    return nothing(it.symbol === "part of a list" ? `java::remove_part(${it.code})?` : `${paren(body.changeable(it, node.of!)).replace(/^\(&mut ([\w.]+)\)$/, "$1")}.clear()`);
  },
  "Item.setTag/1": (body, node) => nothing(`${paren(body.changeable(body.expression(node.of!, true), node.of!)).replace(/^\(&mut \*?(.*)\)$/, "$1")}.tag = ${body.optionalOwned(body.expression(node.args[0]!), node.args[0]!, node.sig[0]!)}`),
  "Item.copy/0": "$0.clone()",
  "Item.dataContainer/0": (body, node, change) => {
    const it = body.present(body.expression(node.of!, change), node, change);
    return { code: `${paren(it.code)}.components`, type: node.t!, mode: "place" };
  },
  "StructuredItem.empty/0": "Item::default()",
  "new DataItem/4": (body, node) => body.template(`Item { id: $1, amount: i32::from($2), data: $3, ${node.args[3]!.k === "lit" ? "" : "tag: $4o?, "}..Item::default() }`, node, false),
  "new DataItem/3": (body, node) => body.template(`Item { id: $1, amount: i32::from($2), ${node.args[2]!.k === "lit" ? "" : "tag: $3o?, "}..Item::default() }`, node, false),
  "new StructuredItem/2": "Item::new($1, $2)",
  "new URI/1": "java::Uri::parse($1)?",
  "URI.getScheme/0": (body, node) => ({ code: `${paren(body.expression(node.of!).code)}.scheme.as_deref()`, type: "java.lang.String", mode: "ref", optional: true }),
  "StructuredDataKey.identifier/0": (body, node) => ({ code: `${paren(component(body, node.of!).code)}.name`, type: "java.lang.String", mode: "ref" }),
  "StructuredDataContainer.get/1": getComponent,
  "StructuredDataContainer.set/2": setComponent,
  "StructuredDataContainer.setIdLookup/2": (body, node) => nothing(`${paren(body.changeable(body.expression(node.of!, true), node.of!).replace(/^&mut /, ""))}.set_lookup(rewriter::item::lookup(${body.expression(node.args[0]!).code}, ${body.copy(node.args[1]!)}))`),
  "new ChunkPosition/2": "ChunkPosition::new($1, $2)",
  "ChunkPosition.chunkX/0": "$0.x()",
  "ChunkPosition.chunkZ/0": "$0.z()",
  "StructuredDataContainer.getNonEmptyData/1": (body, node) => {
    const key = component(body, node.args[0]!);
    const field = body.world.field(body, node, "component", key.code, key);
    if (field.optional) return refuse(node, "a component whose value can be nothing");
    return own(`${paren(body.present(body.expression(node.of!), node, false).code)}.valued(&${key.code}, ${field.code})?`, node.t!, true);
  },
  "new BlockPredicate/3": (body, node) => {
    const [blocks, matchers, tag] = (node.args as Node[]).map((it) => body.optionalOwned(body.expression(it), it, it.t === "null" ? "null" : it.t!));
    return own(`BlockPredicate::new(${blocks}, ${matchers}, ${tag})?`, node.t!);
  },
  "BlockPredicate.holderSet/0": "$0.blocks()? -> own?",
  "BlockPredicate.propertyMatchers/0": "$0.matchers()? -> own?",
  "BlockPredicate.tag/0": "$0.tag()? -> own?",
  "new StatePropertyMatcher/2": (body, node) => own(`item::adventure::StatePropertyMatcher { name: ${body.owned(body.expression(node.args[0]!), node.args[0]!)}, matcher: ${body.owned(body.expression(node.args[1]!), node.args[1]!)} }`, node.t!),
  "StatePropertyMatcher.name/0": (body, node, change) => fieldOf(body, node, "name", change, false),
  "StatePropertyMatcher.matcher/0": (body, node, change) => fieldOf(body, node, "matcher", change, false),
  "new RangedMatcher/2": (body, node) => own(`item::adventure::RangedMatcher { min_value: ${body.optionalOwned(body.expression(node.args[0]!), node.args[0]!, "java.lang.String")}, max_value: ${body.optionalOwned(body.expression(node.args[1]!), node.args[1]!, "java.lang.String")} }`, node.t!),
  "RangedMatcher.minValue/0": (body, node, change) => fieldOf(body, node, "min_value", change, true),
  "RangedMatcher.maxValue/0": (body, node, change) => fieldOf(body, node, "max_value", change, true),
  "AdventureModePredicate.showInTooltip/0": "$0.show_in_tooltip",
  "AdventureModePredicate.predicates/0": (body, node) => ({ code: `${paren(body.expression(node.of!).code)}.predicates`, type: node.t!, mode: "place" }),
  "new AdventureModePredicate/2": (body, node) => own(`AdventureModePredicate { predicates: ${body.owned(body.expression(node.args[0]!), node.args[0]!)}, show_in_tooltip: ${body.copy(node.args[1]!, "boolean")} }`, node.t!),
  "StructuredData.value/0": (body, node) => ({ code: `${paren(body.present(body.expression(node.of!), node, false).code)}.value`, type: node.t!, mode: "place" }),
  "StructuredData.id/0": "$0.id",
  "IdHolder.id/0": "$0.id",
  "StructuredDataContainer.set/1": (body, node) => nothing(`${paren(body.present(body.expression(node.of!, true), node, true).code)}.put_value(&${component(body, node.args[0]!).code}, EMPTY, &())?`),
  "StructuredDataContainer.has/1": (body, node) => own(`${paren(body.present(body.expression(node.of!), node, false).code)}.has(&${component(body, node.args[0]!).code})`, "boolean"),
  "StructuredDataContainer.hasValue/1": (body, node) => own(`${paren(body.present(body.expression(node.of!), node, false).code)}.get(&${component(body, node.args[0]!).code}).is_some()`, "boolean"),
  "StructuredDataContainer.hasEmpty/1": (body, node) => own(`${paren(body.present(body.expression(node.of!), node, false).code)}.is_removed(&${component(body, node.args[0]!).code})`, "boolean"),
  "StructuredDataContainer.setEmpty/1": (body, node) => nothing(`${paren(body.present(body.expression(node.of!, true), node, true).code)}.set_removed(&${component(body, node.args[0]!).code})`),
  "StructuredDataContainer.remove/1": (body, node) => isList(node.args[0]!.t ?? "")
    ? nothing(`for it in ${paren(body.expression(node.args[0]!).code)}.iter() {\n${paren(body.present(body.expression(node.of!, true), node, true).code)}.remove(it);\n}`)
    : nothing(`${paren(body.present(body.expression(node.of!, true), node, true).code)}.remove(&${component(body, node.args[0]!).code})`),
  "StructuredDataContainer.replaceKey/2": (body, node) => {
    const [from, to] = [component(body, node.args[0]!), component(body, node.args[1]!)];
    const items = paren(body.present(body.expression(node.of!, true), node, true).code);
    if (body.world.isSameType(from.code, to.code)) return nothing(`${items}.replace_key(&${from.code}, &${to.code})?`);
    const [before, after] = [from, to].map((it) => body.world.field(body, node, "component", it.code, it).code);
    return nothing(`${items}.replace_value((&${from.code}, ${before}), (&${to.code}, ${after}), |it| Ok(Some(it)))?`);
  },
  "StructuredDataContainer.replace/2": (body, node) => {
    const [key, change] = [component(body, node.args[0]!), node.args[1]!];
    const type = componentValue(key);
    const items = paren(body.present(body.expression(node.of!, true), node, true).code);
    const field = body.world.field(body, node, "component", key.code, key).code;
    const inner = body.function(change, [{ code: "value", type, mode: "place" }], type, true);
    // The function can change the others
    return nothing(`if let Some(value) = ${items}.value(&${key.code}, ${field})? {
let new = (|| -> Result<Option<${body.types(type, node).rust}>, Error> { ${inner} })()?;
match new {
Some(new) => ${items}.put_value(&${key.code}, ${field}, &new)?,
None => drop(${items}.remove(&${key.code})),
}
}`);
  },
  "StructuredDataContainer.replace/3": (body, node) => {
    const [from, to, change] = [component(body, node.args[0]!), component(body, node.args[1]!), node.args[2]!];
    const own = body.world.partByHand(body, node, from.code);
    if (own) return nothing(`${own}(${body.changeable(body.expression(node.of!, true), node.of!)})?`);
    const [before, after] = [from, to].map((it) => body.world.field(body, node, "component", it.code, it)) as [Value, Value];
    const items = paren(body.present(body.expression(node.of!, true), node, true).code);
    const value: Value = { code: "value", type: componentValue(from), mode: "place", optional: before.optional };
    // `null` takes the component away
    const name = after.optional ? "replace_optional" : "replace_value";
    const inner = body.function(change, [value], componentValue(to), true);
    return nothing(`${items}.${name}((&${from.code}, ${before.code}), (&${to.code}, ${after.code}), |${body.changes(change) ? "mut " : ""}value| ${inner})?`);
  },

  // Functions, buffers and constants
  // The names of enums are only for hashes, so what a name stands for has to be known now
  "EnumType.idFromName/1": (body, node) => {
    const [of, name] = [node.of!, node.args[0]!];
    const names = (body.program.classes.get(erased(of.o ?? ""))?.fields.get(of.n ?? "")?.init?.args ?? []) as Node[];
    const id = names.flatMap((it) => (it.k === "array" ? (it.values as Node[]) : [it])).findIndex((it) => it.c === name.c);
    return typeof name.c === "string" && id !== -1 ? { ...own(String(id), "int"), literal: true } : refuse(node, "a name of an enum that isn't known here");
  },
  "Function.identity/0": (body, node) => ({ code: "", type: node.t!, mode: "symbol", symbol: "function", function: identity(typeArguments(node.t!)[0] ?? "java.lang.Object") }),
  "new UUID/2": "java::uuid_of_halves($1, $2)",
  "PacketHandler.handle/1": (body, node) => {
    const it = body.expression(node.args[0]!);
    // One that is made outside of the handler
    const outer = node.of!.k === "id" ? body.world.declared.get(node.of!) : undefined;
    const of = outer?.init?.k === "call" ? (outer.init as Node) : node.of!;
    if (of.k === "call") {
      const [inner, given] = body.world.givenHandler(body, of);
      if (given.k === "lambda") return nothing(`{\n${inner.inline(given, [{ code: "wrapper", type: it.type, mode: "mut" }], false)}\n}`);
      if (given.k !== "ref") return refuse(node, "a handler that is called at once");
      return inner.expression({ ...given, k: "call", t: "void", args: [{ k: "given", l: node.l, t: it.type, value: it }] });
    }
    const wrapper = it.mode === "mut" ? it.code : `&mut ${it.code}`;
    return nothing(`${body.world.handler(body, node.of!, "")}(${wrapper}, ${context(body, node)})?`);
  },
  "Type.read/1": (body, node) => {
    const type = ofType(body, node.of!);
    return own(`${type.code.replace(/^&/, "")}.read(${body.expression(node.args[0]!).code})?`, inside(type), type.optional);
  },
  "Type.write/2": (body, node) => {
    const type = ofType(body, node.of!);
    const [to, value] = [body.expression(node.args[0]!).code, node.args[1]!];
    if (type.optional) return nothing(`${type.code.replace(/^&/, "")}.write(${to}, &${body.optionalOwned(body.expression(value), value, inside(type))})?`);
    const it = body.expression(value);
    // The type wants the place where a text is, not the text
    const code = isText(it.type) || body.kind(it.type, value) === "copy" ? `&${paren(body.owned(it, value, inside(type)))}` : body.shared(it, value);
    return nothing(`${type.code.replace(/^&/, "")}.write(${to}, ${code})?`);
  },
  ...Object.fromEntries(["Boolean", "Byte", "Short", "Int", "Long", "Float", "Double", "UnsignedByte"].flatMap((it): [string, Entry][] => {
    const type = it.replace(/([a-z])([A-Z])/g, "$1_$2").toUpperCase();
    return [[`ByteBuf.read${it}/0`, buffer(type, false)], ...(it === "UnsignedByte" ? [] : [[`ByteBuf.write${it}/1`, buffer(type, true)] as [string, Entry]])];
  })),
  "Limit.max/2": "java::limit($1, $2)?",
  "Map.Entry.getKey/0": (body, node) => {
    const it = body.expression(node.of!);
    if (it.symbol === "entry") return own(`${it.code}_key.to_utf8()`, "java.lang.String");
    const type = typeArguments(it.type)[0]!;
    return { code: `${it.code}_key${isText(type) && !it.static ? ".as_str()" : ""}`, type, mode: "ref" };
  },
  "Map.Entry.getValue/0": entryValue,
  "Int2IntMap.Entry.getIntKey/0": (body, node) => own(`*${body.expression(node.of!).code}_key`, "int"),
  "Int2IntMap.Entry.getIntValue/0": (body, node) => own(`*${body.expression(node.of!).code}_value`, "int"),
  "Map.Entry.setValue/1": (body, node) => nothing(`*${body.expression(node.of!).code}_value = ${body.owned(body.expression(node.args[0]!), node.args[0]!, `${NBT}Tag`)}`),
  "Preconditions.checkArgument/1": "java::check($1)?",
  "Preconditions.checkArgument/2": "java::check($1)?",
  "Preconditions.checkArgument/3": "java::check($1)?",
  "Preconditions.checkNotNull/1": (body, node, change) => body.present(body.expression(node.args[0]!, change), node, change),
  "Preconditions.checkNotNull/2": (body, node, change) => body.present(body.expression(node.args[0]!, change), node, change),
  "Preconditions.checkNotNull/3": (body, node, change) => body.present(body.expression(node.args[0]!, change), node, change),
  "new BitSet/1": "Vec::<u8>::new()",
  "new BitSet/0": "Vec::<u8>::new()",
  "BitSet.set/1": (body, node) => nothing(`java::set_bit(${body.changeable(body.expression(node.of!, true), node.of!)}, ${body.copy(node.args[0]!, "int")})?`),
  "BitSet.set/2": (body, node) => nothing(`(${body.copy(node.args[0]!, "int")}..${body.copy(node.args[1]!, "int")}).try_for_each(|bit| java::set_bit(${body.changeable(body.expression(node.of!, true), node.of!)}, bit))?`),
  "BitSet.get/1": "java::has_bit($0r, $1)",
  "BitSet.valueOf/1": "java::bits_of($1)",
  "BitSet.toLongArray/0": "java::longs_of($0r)",
  "BlockEntity.tag/0": (body, node, change) => ({ code: `${paren(body.present(body.expression(node.of!, change), node, change).code)}.tag`, type: node.t!, mode: "place", optional: true }),
  "BlockEntity.typeId/0": "$0.of_type",
  "BlockChangeRecord.getBlockId/0": "$0.block",
  "BlockChangeRecord.setBlockId/1": "*$0.block = $1",
  "BlockChangeRecord.getSectionX/0": "i32::from($0.x)",
  "BlockChangeRecord.getSectionY/0": "(i32::from($0.y) & 15)",
  "BlockChangeRecord.getSectionZ/0": "i32::from($0.z)",
  // Until 1.16.1. Later ones only know where they are in their section.
  "BlockChangeRecord.getY/0": "i32::from($0.y)",
  "Filterable.raw/0": (body, node, change) => fieldOf(body, node, "raw", change, simple(node.of!.t!) === "FilterableComponent"),
  "Filterable.filtered/0": (body, node, change) => fieldOf(body, node, "filtered", change, true),
  "new FilterableString/2": (body, node) => own(`filterable::FilterableString { raw: ${body.owned(body.expression(node.args[0]!), node.args[0]!)}, filtered: ${body.optionalOwned(body.expression(node.args[1]!), node.args[1]!, "java.lang.String")} }`, node.t!),
  "new FilterableComponent/2": (body, node) => own(`filterable::FilterableComponent { raw: ${body.optionalOwned(body.expression(node.args[0]!), node.args[0]!, `${NBT}Tag`)}, filtered: ${body.optionalOwned(body.expression(node.args[1]!), node.args[1]!, `${NBT}Tag`)} }`, node.t!),
  "HolderSet.hasTagKey/0": "matches!($0, HolderSet::Tag(_))",
  "HolderSet.hasIds/0": "matches!($0, HolderSet::Ids(_))",
  "HolderSet.tagKey/0": "java::tag_key($0r)?",
  "HolderSet.ids/0": "java::set_ids($0r)? -> ref",
  "HolderSet.of/1": (body, node) => own(isText(node.sig[0]) ? `HolderSet::Tag(${body.owned(body.expression(node.args[0]!), node.args[0]!)})` : `HolderSet::Ids(${body.owned(body.expression(node.args[0]!), node.args[0]!)})`, node.t!),

  // Small things
  "new AttributeModifiers1_21.Display/1": "java::Display { id: $1, text: None }",
  "new AttributeModifiers1_21.OverrideText/1": "java::Display { id: 2, text: Some($1o) }",
  "AttributeModifiers1_21.Display.id/0": "$0.id",
  "AttributeModifiers1_21.Display.write/1": (body, node) => nothing(`${paren(body.expression(node.of!).code)}.write(${body.expression(node.args[0]!).code})?`),
  "AttributeModifiers1_21.OverrideText.component/0": (body, node) => ({ code: `${paren(body.expression(node.of!).code)}.text.as_ref().ok_or(NULL)?`, type: node.t!, mode: "ref" }),
  "EitherHolder.hasHolder/0": "matches!($0, java::Either::Left(_))",
  "EitherHolder.hasKey/0": "matches!($0, java::Either::Right(_))",
  "EitherHolder.holder/0": (body, node) => ({ code: `${paren(body.present(body.expression(node.of!), node, false).code)}.left()?${isText(node.t!) ? ".as_str()" : ""}`, type: node.t!, mode: "ref" }),
  "EitherHolder.key/0": (body, node) => ({ code: `${paren(body.present(body.expression(node.of!), node, false).code)}.right()?${isText(node.t!) ? ".as_str()" : ""}`, type: node.t!, mode: "ref" }),
  "EitherHolderType.read/2": (body, node) => own(`java::EitherOf(Of(${ofType(body, node.args[1]!).code}), Of(STRING)).read(${body.expression(node.args[0]!).code})?`, node.t!),
  "EitherHolderType.write/3": (body, node) => nothing(`java::EitherOf(Of(${ofType(body, node.args[2]!).code}), Of(STRING)).write(${body.expression(node.args[0]!).code}, ${body.shared(body.expression(node.args[1]!), node.args[1]!)})?`),
  "EitherHolder.of/1": (body, node) => own(`java::Either::${isText(node.sig[0]) ? "Right" : "Left"}(${body.owned(body.expression(node.args[0]!), node.args[0]!)})`, node.t!),
  "Holder.isDirect/0": "matches!($0, Holder::Direct(_))",
  "Holder.hasId/0": "matches!($0, Holder::Id(_))",
  "Holder.id/0": "java::holder_id($0r)?",
  "Holder.value/0": (body, node, change) => change ? { code: `java::holder_value_mut(${body.changeable(body.expression(node.of!, true), node)})?`, type: node.t!, mode: "mut" } : ({ code: `java::holder_value(${body.shared(body.expression(node.of!), node)})?`, type: node.t!, mode: "ref" }),
  "Holder.of/1": (body, node) => {
    if (node.sig[0] === "int") return own(node.args[0]!.c === 0 ? "Holder::Id(0)" : `java::holder_of(${body.copy(node.args[0]!)})?`, node.t!);
    return own(`Holder::Direct(${body.owned(body.expression(node.args[0]!), node.args[0]!, typeArguments(node.t!)[0]!)})`, node.t!);
  },
  "ResolvableInt.of/1": (body, node) => own(`java::Either::${isText(node.sig[0]) ? "Right" : "Left"}(${body.owned(body.expression(node.args[0]!), node.args[0]!, isText(node.sig[0]) ? node.sig[0] : "int")})`, node.t!),
  "ResolvableFloat.of/1": (body, node) => own(`java::Either::${isText(node.sig[0]) ? "Right" : "Left"}(${body.owned(body.expression(node.args[0]!), node.args[0]!, isText(node.sig[0]) ? node.sig[0] : "float")})`, node.t!),
  "TranslatableMappings.translatablesFor/1": (body, node) => {
    const of = body.expression(node.args[0]!);
    return of.symbol === "protocol" || of.symbol === "this" ? { code: "", type: node.t!, mode: "symbol", symbol: "translations" } : refuse(node, "the translations of another version");
  },
  "Either.left/1": (body, node) => own(`java::Either::Left(${body.owned(body.expression(node.args[0]!), node.args[0]!, typeArguments(node.t!)[0]!)})`, node.t!),
  "Either.right/1": (body, node) => own(`java::Either::Right(${body.owned(body.expression(node.args[0]!), node.args[0]!, typeArguments(node.t!)[1]!)})`, node.t!),
  "Either.isLeft/0": "matches!($0, java::Either::Left(_))",
  "Either.isRight/0": "matches!($0, java::Either::Right(_))",
  "Either.left/0": (body, node) => ({ code: `${paren(body.present(body.expression(node.of!), node, false).code)}.left()?${isText(node.t!) ? ".as_str()" : ""}`, type: node.t!, mode: "ref" }),
  "Either.right/0": (body, node) => ({ code: `${paren(body.present(body.expression(node.of!), node, false).code)}.right()?${isText(node.t!) ? ".as_str()" : ""}`, type: node.t!, mode: "ref" }),
  "GlobalBlockPosition.dimension/0": "$0.dimension -> place",
  "GlobalBlockPosition.x/0": "$0.position.x",
  "GlobalBlockPosition.y/0": "$0.position.y",
  "GlobalBlockPosition.z/0": "$0.position.z",
  "new GlobalBlockPosition/4": "GlobalBlockPosition { dimension: $1o, position: BlockPosition { x: $2, y: $3, z: $4 } }",
  ...Object.fromEntries(["x", "y", "z"].map((it): [string, Entry] => [`BlockPosition.${it}/0`, (body, node) => {
    const of = body.expression(node.of!);
    return own(`${paren(body.present(of, node, false).code)}${simple(of.type) === "GlobalBlockPosition" ? ".position" : ""}.${it}`, "int");
  }])),
  "EntityPositionHandler.cacheEntityPosition/3": "*rewriter::position::cache_from($1, $context, $2, $3)?",
  "EntityPositionHandler.cacheEntityPosition/6": (body, node) => positioned(body, node, null, node.args.slice(1)),
  "EntityPositionHandler.cacheEntityPosition/7": (body, node) => positioned(body, node, node.args[1]!, node.args.slice(2)),
  "EntityPositionStorage.x/0": "$0.x",
  "EntityPositionStorage.y/0": "$0.y",
  "EntityPositionStorage.z/0": "$0.z",
  "new EntityPositionStorage1_14/0": "rewriter::position::Position::default()",
  "new BlockPosition/3": "BlockPosition { x: $1, y: $2, z: $3 }",
  "Vector3d.x/0": "$0.x",
  "Vector3d.y/0": "$0.y",
  "Vector3d.z/0": "$0.z",
  "new Vector3d/3": "Vector { x: $1, y: $2, z: $3 }",
  "SoundEvent.identifier/0": "$0.identifier -> place",
  "SoundEvent.fixedRange/0": "$0.fixed_range -> own?",
  "new SoundEvent/2": "SoundEvent { identifier: $1o, fixed_range: $2o? }",
  "RegistryEntry.key/0": "$0.key -> place",
  "RegistryEntry.tag/0": (body, node, change) => ({ code: `${paren(body.present(body.expression(node.of!, change), node, change).code)}.tag`, type: node.t!, mode: "place", optional: true }),
  "SerializerVersion.toComponent/1": (body, node) => {
    const [of, given, from] = [paren(body.present(body.expression(node.of!), node, false).code), node.args[0]!, node.sig![0]!];
    const tag = simple(from) === "Tag" ? body.expression(given) : null;
    if (tag?.optional) return own(`java::component_of(${of}, ${body.argument(given, from, true, false)})?`, node.t!, true);
    if (tag && simple(given.t!) !== "Tag") return own(`${of}.read_tag(&${body.owned(tag, given, `${NBT}Tag`)})?`, node.t!);
    if (tag) return own(`${of}.read_tag(${body.shared(body.present(body.expression(given), given, false), given)})?`, node.t!);
    if (simple(from) === "JsonElement") return { code: `${of}.read_json(${body.argument(given, from, false, false)})?`, type: node.t!, mode: "own", optional: true };
    if (!isText(from)) return refuse(given, "a text from JSON");
    return { code: `${of}.read_text(&NbtText::from(${body.text(body.expression(given), given)}))?`, type: node.t!, mode: "own", optional: true };
  },
  "Pair.of/2": (body, node) => own(`(${typeArguments(node.t!).map((it, index) => body.owned(body.expression(node.args[index]!), node.args[index]!, it)).join(", ")})`, node.t!),
  "Pair.first/0": (body, node) => { const it = { code: `${paren(body.present(body.expression(node.of!), node, false).code)}.0`, type: node.t!, mode: "place" as const }; return body.kind(node.t!, node) === "copy" ? own(it.code, node.t!) : it; },
  "Pair.second/0": (body, node) => { const it = { code: `${paren(body.present(body.expression(node.of!), node, false).code)}.1`, type: node.t!, mode: "place" as const }; return body.kind(node.t!, node) === "copy" ? own(it.code, node.t!) : it; },
  "Pair.key/0": (body, node) => { const it = { code: `${paren(body.present(body.expression(node.of!), node, false).code)}.0`, type: node.t!, mode: "place" as const }; return body.kind(node.t!, node) === "copy" ? own(it.code, node.t!) : it; },
  "Pair.value/0": (body, node) => { const it = { code: `${paren(body.present(body.expression(node.of!), node, false).code)}.1`, type: node.t!, mode: "place" as const }; return body.kind(node.t!, node) === "copy" ? own(it.code, node.t!) : it; },
  "Pair.left/0": (body, node) => { const it = { code: `${paren(body.present(body.expression(node.of!), node, false).code)}.0`, type: node.t!, mode: "place" as const }; return body.kind(node.t!, node) === "copy" ? own(it.code, node.t!) : it; },
  "Pair.right/0": (body, node) => { const it = { code: `${paren(body.present(body.expression(node.of!), node, false).code)}.1`, type: node.t!, mode: "place" as const }; return body.kind(node.t!, node) === "copy" ? own(it.code, node.t!) : it; },
  "TextComponent.asUnformattedString/0": "$0.plain_text(None)?.to_utf8().into_owned()",
  "SerializerVersion.toTag/1": (body, node) => own(isText(node.sig![0]!) ? body.template("$0.read_snbt(&NbtText::from($1s))?", node, false).code : body.template("$0.to_tag($1r)?", node, false).code, node.t!),
  // We keep no log
  "Throwable.printStackTrace/0": () => nothing(""),
  "SerializerVersion.toJson/1": "$0.to_json($1r)?",
  "SerializerVersion.toString/1": (body, node) => {
    if (!body.expression(node.args[0]!).optional) return body.template("$0.to_text($1r)?.to_utf8().into_owned()", node, false);
    return own(`java::text_of(${paren(body.present(body.expression(node.of!), node, false).code)}, ${body.argument(node.args[0]!, node.sig![0]!, true, false)})?`, node.t!);
  },
  "ComponentRewriter.processText/2": processText,
  "ComponentRewriterBase.processText/2": processText,
  "Mappings.isFullIdentity/1": (body, node) => own(`rewriter::keeps_everything(${body.expression(node.args[0]!).code})`, "boolean"),
  "Mappings.isIntIdIdentity/1": (body, node) => own(`rewriter::keeps_ids(${body.expression(node.args[0]!).code})`, "boolean"),
  "ComponentUtil.plainToJson/1": (body, node) => own(`text::convert::plain_to_json(${body.text(body.expression(node.args[0]!), node.args[0]!)})`, node.t!.replace("JsonObject", "JsonElement")),
  "ComponentUtil.legacyToJson/1": (body, node) => own(`text::convert::legacy_to_json(&NbtText::from(${body.text(body.expression(node.args[0]!), node.args[0]!)}))?`, node.t!),
  "ComponentUtil.legacyToJsonString/1": (body, node) => own(`text::convert::legacy_to_json_text(&NbtText::from(${body.text(body.expression(node.args[0]!), node.args[0]!)}), false)?.to_utf8().into_owned()`, node.t!),
  "ComponentUtil.legacyToJsonString/2": (body, node) => own(`text::convert::legacy_to_json_text(&NbtText::from(${body.text(body.expression(node.args[0]!), node.args[0]!)}), ${body.copy(node.args[1]!)})?.to_utf8().into_owned()`, node.t!),
  "ChatUtil.jsonToLegacy/1": (body, node) => own(isText(node.sig![0]!)
    ? `rewriter::legacy_texts::json_text_to_text(${context(body, node)}, ${body.text(body.expression(node.args[0]!), node.args[0]!)})?.to_utf8().into_owned()`
    : `rewriter::legacy_texts::json_to_text(${context(body, node)}, ${body.changeable(body.expression(node.args[0]!, true), node.args[0]!)})?.to_utf8().into_owned()`, node.t!),
  "ComponentUtil.jsonToLegacy/1": (body, node) => (isText(node.sig![0]!) ? own(`text::convert::json_text_to_legacy(&NbtText::from(${body.text(body.expression(node.args[0]!), node.args[0]!)}))?.to_utf8().into_owned()`, node.t!) : own(`text::convert::json_to_legacy(${body.shared(body.expression(node.args[0]!), node.args[0]!)})?.to_utf8().into_owned()`, node.t!)),
  "ComponentUtil.emptyJsonComponent/0": (_, node) => own("text::convert::empty_json()", node.t!.replace("JsonObject", "JsonElement")),
  "Base64.getEncoder/0": (_, node) => symbol("base64", node.t!),
  "Base64.getDecoder/0": (_, node) => symbol("base64", node.t!),
  "Base64.Encoder.encodeToString/1": "java::to_base64($1)",
  "Base64.Decoder.decode/1": (body, node) => {
    const text = node.args[0]!;
    if (text.k !== "call" || text.n !== "getBytes" || !isText(text.of?.t)) return refuse(node, "Base64 that isn't a text");
    return own(`java::from_base64(${body.text(body.expression(text.of!), text.of!)})?`, node.t!);
  },
  "ComponentUtil.tagToJson/1": (body, node) => {
    const tag = body.expression(node.args[0]!);
    if (tag.optional) return own(`${body.argument(node.args[0]!, node.sig![0]!, true, false)}.map(text::convert::tag_to_json).transpose()?`, node.t!, true);
    return own(`text::convert::tag_to_json(${simple(tag.type) === "Tag" ? body.shared(tag, node.args[0]!) : `&${body.owned(tag, node.args[0]!, `${NBT}Tag`)}`})?`, node.t!);
  },
  "ComponentUtil.jsonToTag/1": (body, node) => {
    const json = body.expression(node.args[0]!);
    if (json.optional) return own(`${body.argument(node.args[0]!, node.sig![0]!, true, false)}.map(text::convert::json_to_tag).transpose()?.flatten()`, node.t!, true);
    return own(`text::convert::json_to_tag(${body.shared(json, node.args[0]!)})?`, node.t!, true);
  },
  "ComponentUtil.convertJson/3": (body, node) => {
    const json = body.expression(node.args[0]!);
    if (json.optional) return refuse(node, "JSON that can be nothing");
    const [from, to] = [body.copy(node.args[1]!), body.copy(node.args[2]!)];
    return own(isText(node.sig![0]!) ? `text::convert::convert_json_text(&NbtText::from(${body.text(json, node.args[0]!)}), ${from}, ${to})?` : `text::convert::convert_json(${body.shared(json, node.args[0]!)}, ${from}, ${to})?`, node.t!);
  },
  "ComponentUtil.convertJsonOrEmpty/3": (body, node) =>
    own(`text::convert::convert_json_or_empty(&NbtText::from(${body.text(body.expression(node.args[0]!), node.args[0]!)}), ${body.copy(node.args[1]!)}, ${body.copy(node.args[2]!)})?`, node.t!),
  // `STRING_TO_JSON.write(wrapper, line)`
  "ValueTransformer.write/2": (body, node) => {
    const it = (node.of && body.world.transforms(body, node.of, 1)) ?? refuse(node, "a transformer that isn't known");
    const wrapper = body.expression(node.args[0]!, true).code;
    return nothing(`{\nlet value = ${body.owned(body.expression(node.args[1]!), node.args[1]!)};\nlet value = ${it.call(wrapper, "value")};\n${wrapper}.write(${it.types[0]!.code}, value);\n}`);
  },
  "ValueTransformer.transform/2": (body, node) => {
    const it = (node.of && body.world.transforms(body, node.of, 1)) ?? refuse(node, "a transformer that isn't known");
    return own(it.call(body.changeable(body.expression(node.args[0]!, true), node.args[0]!), body.owned(body.expression(node.args[1]!), node.args[1]!)), it.type);
  },
  "new JsonPrimitive/1": (body, node) => (isText(node.sig[0]!) ? own(`Json::Text((${body.text(body.expression(node.args[0]!), node.args[0]!)}).into())`, node.t!) : refuse(node, "JSON that isn't a text")),
  "new JsonObject/0": "Json::Object(crate::json::Object::default())",
  "JsonObject.addProperty/2": (body, node) => {
    if (!isText(node.sig![1]!)) return refuse(node, "a property that isn't a text");
    const [name, value] = node.args.map((it, index) => {
      const text = body.expression(it);
      return index === 1 && text.mode === "own" && !text.optional ? text.code : body.text(text, it);
    }) as [string, string];
    return nothing(`java::json_object_mut(${body.changeable(body.expression(node.of!, true), node.of!)})?.put(${name}, Json::Text(${value}.into()))`);
  },
"JsonElement.isJsonArray/0": "matches!($0r, Json::Array(_))",
  "JsonElement.isJsonPrimitive/0": "$0r.is_primitive()",
  "JsonElement.isJsonNull/0": "matches!($0r, Json::Null)",
  "JsonElement.isJsonObject/0": "matches!($0r, Json::Object(_))",
  "JsonElement.getAsJsonObject/0": (body, node) => ({ code: body.shared(body.expression(node.of!), node.of!), type: node.t!, mode: "ref" }),
  "JsonObject.has/1": (body, node) => own(`rewriter::text::as_object(${body.shared(body.expression(node.of!), node.of!)})?.get(${body.text(body.expression(node.args[0]!), node.args[0]!)}).is_some()`, "boolean"),
  "JsonPrimitive.getAsString/0": (body, node) => {
    const from = node.of as Node;
    if (from.k !== "call" || from.n !== "getAsJsonPrimitive" || from.args.length !== 1) return refuse(node, "a part of JSON");
    const key = body.text(body.expression(from.args[0]), from.args[0]);
    return own(`java::json_text(rewriter::text::as_object(${body.shared(body.expression(from.of), from.of)})?, ${key})?`, node.t!);
  },
  "JsonElement.toString/0": "$0.to_text().to_utf8().into_owned()",
  "ComponentUtil.tagToJsonString/1": (body, node) => {
    const tag = body.expression(node.args[0]!);
    // Java gives null for null, and nobody can write that
    const given = simple(tag.type) === "Tag" ? body.shared(tag, node.args[0]!) : `&${body.owned(tag, node.args[0]!, `${NBT}Tag`)}`;
    return own(`crate::text::convert::tag_to_json_text(${given})?.to_utf8().into_owned()`, node.t!);
  },
  "ComponentUtil.jsonStringToTag/3": (body, node) => own(`crate::text::convert::json_text_to_tag(&NbtText::from(${body.text(body.expression(node.args[0]!), node.args[0]!)}), ${body.copy(node.args[1]!)}, ${body.copy(node.args[2]!)})?`, node.t!),
  "SerializerVersion.toSNBT/1": "$0.to_snbt($1r)?.to_utf8().into_owned()",
  "ProtocolVersion.betweenInclusive/2": "$0 >= $1 && $0 <= $2",
  "ProtocolVersion.olderThan/1": "$0 < $1",
  "ProtocolVersion.olderThanOrEqualTo/1": "$0 <= $1",
  "ProtocolVersion.newerThan/1": "$0 > $1",
  "ProtocolVersion.newerThanOrEqualTo/1": "$0 >= $1",
  "ProtocolVersion.equalTo/1": "$0 == $1",
  "ProtocolVersion.equals/1": "$0 == $1",
  "BlockPosition.equals/1": "$0 == $1",
};

/** Constants of classes that aren't translated */
export const CONSTANTS: Record<string, (name: string, body: Body, node: Node) => Value | null> = {
  Protocol1_20_3To1_20_5: (name, body, node) => (name === "strictErrorHandling" ? own(`!${context(body, node)}.route().settings().lenient_1_20_5_errors`, "boolean") : null),
  ProtocolVersion: (name, _, node) => (/^v\d/.test(name) ? own(`ProtocolVersion::${name.toUpperCase()}`, node.t!) : null),
  SerializerVersion: (name, _, node) => (/^V\d/.test(name) ? own(`SerializerVersion::${name}`, node.t!) : null),
  ByteTag: (name, _, node) => (name === "ZERO" ? own("0", node.t!) : null),
  RegistryType: (name, _, node) => own(`rewriter::tag::RegistryType::${name.toLowerCase().replace(/(?:^|_)(.)/g, (_, it: string) => it.toUpperCase())}`, node.t!),
  State: (name, _, node) => own(`State::${name[0]}${name.slice(1).toLowerCase()}`, node.t!),
};
