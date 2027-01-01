/** Puts the files of a step together: what it tells the shared parts, and everything that is reached from there */

import { replaced } from "./api.ts";
import { asStatement, Body, refuse, Refused, type Value } from "./body.ts";
import { string, snake } from "./names.ts";
import { type Class, erased, type Method, type Node, parts, simple, walk } from "./tree.ts";
import { type Step, type Vivianite, stepOf, WRAPPER } from "./world.ts";

const VIA = "com.viaversion.viaversion.";
const USER = `${VIA}api.connection.UserConnection`;
const ITEM = `${VIA}api.minecraft.item.Item`;
const COMPONENTS = `${VIA}api.minecraft.data.StructuredDataContainer`;
const COMPOUND = "com.viaversion.nbt.tag.CompoundTag";

const NBT = "com.viaversion.nbt.tag.";
const ENTRIES = `${VIA}api.minecraft.RegistryEntry[]`;

/**
 * What ViaVersion has corrected after the version that is pinned, where players can't join without it. `ViaHost.fix` tells the running
 * Java the same. Gone with the next pin.
 */
const EARLY: Readonly<Record<string, readonly string[]>> = {
  // ViaBackwards d337f816 (#1399): clients of 1.17 to 1.18.1 leave a server of 26.4 without this tag
  Protocol26_4To26_3: ['renamed (rewriter::tag::RegistryType::Entity, "immune_to_freezing", "freeze_immune_entity_types")'],
};

const user: Value = { code: "context", type: USER, mode: "symbol", symbol: "user" };
const changing = (code: string, type: string): Value => ({ code, type, mode: "mut" });

/** A method that a step overrides, and the function of `Rewriters` that stands for it */
interface Hook {
  getter: string;
  method: string;
  /** Without `&self` */
  rust: string;
  given: Value[];
  /** What it gives back in Rust, if it is something */
  gives?: string;
}

const items = [changing("item", ITEM), { code: "item.components", type: COMPONENTS, mode: "place" as const }];

const registryName: Value = { code: "name", type: "java.lang.String", mode: "ref" };

const CONTEXT = "context: &mut Context<'_>";

const HOOKS: Hook[] = [
  { getter: "getEntityRewriter", method: "handleEntityData", rust: "handle_entity(&self, _: Rules, context: &mut Context<'_>, entity: i32, all: &mut Vec<EntityData>)", given: [{ code: "entity", type: "int", mode: "place" }, changing("all", `java.util.List<${VIA}api.minecraft.entitydata.EntityData>`), user] },
  { getter: "getItemRewriter", method: "handleItemDataComponentsToClient", rust: "item_to_client(&self, _: Rules, context: &mut Context<'_>, item: &mut Item)", given: [user, ...items] },
  { getter: "getItemRewriter", method: "handleItemDataComponentsToServer", rust: "item_to_server(&self, _: Rules, context: &mut Context<'_>, item: &mut Item)", given: [user, ...items] },
  { getter: "getItemRewriter", method: "backupInconvertibleData", rust: "back_up_item(&self, _: Rules, context: &mut Context<'_>, item: &mut Item, backup: &mut Compound)", given: [user, ...items, changing("backup", COMPOUND)] },
  { getter: "getItemRewriter", method: "restoreBackupData", rust: "restore_item(&self, item: &mut Item, custom: &mut Compound)", given: [...items, changing("custom", COMPOUND)] },
  { getter: "getItemRewriter", method: "handleHashedItem", rust: "handle_hashed_item(&self, context: &mut Context<'_>, item: &mut HashedItem)", given: [user, changing("item", `${VIA}api.minecraft.item.HashedItem`)] },
  { getter: "getComponentRewriter", method: "handleShowItem", rust: `handle_show_item(&self, _: Rules, ${CONTEXT}, item: &mut Compound, mut components: Option<&mut Compound>)`, given: [user, changing("item", COMPOUND), { ...changing("components", COMPOUND), optional: true }] },
  { getter: "getComponentRewriter", method: "handleWrittenBookContents", rust: `handle_book(&self, _: Rules, ${CONTEXT}, components: &mut Compound)`, given: [user, changing("components", COMPOUND)] },
  { getter: "getComponentRewriter", method: "processCompoundTag", rust: `handle_text(&self, _: Rules, ${CONTEXT}, text: &mut Compound)`, given: [user, changing("text", COMPOUND)] },
  { getter: "getComponentRewriter", method: "handleTranslate", rust: `handle_translate(&self, _: Rules, ${CONTEXT}, key: &mut NbtText)`, given: [user, { code: "", type: COMPOUND, mode: "symbol", symbol: "the text around a key" }, changing("key", `${NBT}StringTag`)] },
  { getter: "getComponentRewriter", method: "mappedTranslationKey", rust: "mapped_translation(&self, key: &str)", given: [{ code: "key", type: "java.lang.String", mode: "ref" }], gives: "Option<String>" },
  { getter: "getComponentRewriter", method: "handleHoverEvent", rust: `handle_hover_event(&self, _: Rules, ${CONTEXT}, event: &mut Compound)`, given: [user, changing("event", COMPOUND)] },
  { getter: "getComponentRewriter", method: "handleClickEvent", rust: `handle_click_event(&self, _: Rules, ${CONTEXT}, event: &mut Compound)`, given: [user, changing("event", COMPOUND)] },
  { getter: "getRecipeRewriter", method: "handleTag", rust: "recipe_tag(&self, _: Rules, wrapper: &mut Wrapper<'_>)", given: [changing("wrapper", WRAPPER)] },
  { getter: "getParticleRewriter", method: "rewriteParticle", rust: "rewrite_particle(&self, _: Rules, context: &mut Context<'_>, particle: &mut Particle)", given: [user, changing("particle", `${VIA}api.minecraft.Particle`)] },
  { getter: "getBlockRewriter", method: "handleBlockEntity", rust: "handle_block_entity(&self, context: &mut Context<'_>, entity: &mut BlockEntity)", given: [user, changing("entity", `${VIA}api.minecraft.blockentity.BlockEntity`)] },
  { getter: "getTagRewriter", method: "handle", rust: "handle_tags(&self, _: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, of: rewriter::tag::RegistryType)", given: [changing("wrapper", WRAPPER), { code: "of", type: `${VIA}api.minecraft.RegistryType`, mode: "place" }] },
  { getter: "getTagRewriter", method: "handleGeneric", rust: "handle_all_tags(&self, _: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>)", given: [changing("wrapper", WRAPPER)] },
  { getter: "getRegistryDataRewriter", method: "updateDialogBody", rust: "handle_dialog_body(&self, context: &mut Context<'_>, tag: &mut Compound)", given: [user, changing("tag", COMPOUND)] },
  { getter: "getRegistryDataRewriter", method: "handle", rust: "handle_registry(&self, _: Rules, context: &mut Context<'_>, name: &str, mut entries: Vec<RegistryEntry>)", given: [user, registryName, { code: "entries", type: ENTRIES, mode: "place" }], gives: "Vec<RegistryEntry>" },
  { getter: "getRegistryDataRewriter", method: "trackDimensionAndBiomes", rust: "track_dimensions(&self, context: &mut Context<'_>, name: &str, entries: &[RegistryEntry])", given: [user, registryName, { code: "entries", type: ENTRIES, mode: "ref" }] },
  { getter: "getRegistryDataRewriter", method: "updateEnchantments", rust: "enchantments(&self, _: Rules, context: &mut Context<'_>, entries: &mut Vec<RegistryEntry>)", given: [user, changing("entries", ENTRIES)] },
  { getter: "getRegistryDataRewriter", method: "updateEnchantmentTerm", rust: "enchantment_term(&self, _: Rules, term: &mut Compound)", given: [changing("term", COMPOUND)] },
  { getter: "getRegistryDataRewriter", method: "updateBlockStateProvider", rust: "block_state_provider(&self, _: Rules, mut provider: Option<&mut Compound>)", given: [{ ...changing("provider", COMPOUND), optional: true }], gives: "bool" },
  { getter: "getRegistryDataRewriter", method: "updateBlockState", rust: "block_state(&self, _: Rules, state: &mut Tag)", given: [changing("state", `${NBT}Tag`)], gives: "bool" },
  { getter: "getRegistryDataRewriter", method: "updateType", rust: "registry_type(&self, tag: &mut Compound, key: &str, registry: Option<&'static Mapped>)", given: [changing("tag", COMPOUND), { code: "key", type: "java.lang.String", mode: "ref" }, { code: "registry", type: `${VIA}api.data.FullMappings`, mode: "symbol", symbol: "mappings" }] },
  { getter: "getRegistryDataRewriter", method: "handleParticleData", rust: "registry_particle(&self, _: Rules, particle: &mut Compound)", given: [changing("particle", COMPOUND)] },
];

/** Where the shared code asks a step in another way than Java, so that it has to be written by hand */
const BY_HAND: { getter: string; method: string; of?: string; rust: string; given: string | null }[] = [
  { getter: "getRecipeRewriter", method: "handleSlotDisplay", rust: "slot_display(&self, wrapper: &mut Wrapper<'_>, name: &str) -> Result<bool, Error>", given: "wrapper, name" },
  { getter: "getRecipeRewriter", method: "handleSmithingTrimSlotDisplay", rust: "recipes(&self) -> rewriter::recipe::Format", given: "" },
  { getter: "getComponentRewriter", method: "processText", rust: "own_json(&self, object: &mut crate::json::Object) -> Result<(), Error>", given: "object" },
  { getter: "getComponentRewriter", method: "processJsonObject", rust: "own_json(&self, object: &mut crate::json::Object) -> Result<(), Error>", given: "object" },
  { getter: "getComponentRewriter", method: "handleHoverEvent", of: "JsonObject", rust: `own_json_hover_event(&self, ${CONTEXT}, event: &mut crate::json::Object) -> Result<(), Error>`, given: "context, event" },
  { getter: "getItemRewriter", method: "storeOriginalHashedItemIfNeeded", rust: "stores_all_hashes(&self) -> bool", given: "" },
  { getter: "getItemRewriter", method: "handleItemToClient", rust: "own_item_to_client(&self) -> Option<rewriter::item::ItemToClient>", given: null },
  { getter: "getItemRewriter", method: "handleItemToServer", rust: "own_item_to_server(&self) -> Option<rewriter::item::ItemToServer>", given: null },
  { getter: "getItemRewriter", method: "isFirstServerbound", rust: "is_first_serverbound(&self) -> bool", given: "" },
];

/** What a step does around what all do with an item */
const OWN_ITEMS: { hook: Hook; rust: string; parameters: string }[] = [
  { hook: { getter: "getItemRewriter", method: "handleItemToClient", rust: "own(context: &mut Context<'_>)", given: [user, changing("item", ITEM)] }, rust: "own_item_to_client(&self) -> Option<rewriter::item::ItemToClient>", parameters: "context, item, _" },
  { hook: { getter: "getItemRewriter", method: "handleItemToServer", rust: "own(context: &mut Context<'_>)", given: [user, changing("item", ITEM)] }, rust: "own_item_to_server(&self) -> Option<rewriter::item::ItemToServer>", parameters: "context, item" },
];

/** Chunks have another shape here, so a step changes them by hand */
const CHUNK = "handle_chunk(&self, context: &mut Context<'_>, chunk: &mut Chunk)";

/** Classes that only stand for how a version shows recipes, which the shared code has */
const RECIPES: Record<string, string> = { RecipeDisplayRewriter: "V1_21_2", RecipeDisplayRewriter1_21_5: "V1_21_5", RecipeDisplayRewriter26_3: "V26_3" };

/** The same for all that has to do with recipes. A class that a step makes from one of them is translated or refused. */
const SHARED_RECIPES = new Set([...Object.keys(RECIPES), "RecipeRewriter", "RecipeRewriter1_19_3", "RecipeRewriter1_19_4", "RecipeRewriter1_20_3", "RecipeRewriter1_20_5"]);

/** Tasks for what waits for a time that is a setting: without one nothing waits */
/** Milliseconds */
const TICK = 50;
/** What `ViaManagerImpl` does in each tick with something that a step keeps */
const WATCHERS: Record<string, { task: string; setting: string }> = { MovementTracker: { task: "IdlePacketTask", setting: "isSimulatePlayerTick" } };
const DELAYED_TASKS: Record<string, string> = { TabCompleteTask: "get1_13TabCompleteDelay" };

/** Classes that read a file once, which tools/data does */
const READ_FILES = new Set(["ConnectionData", "RecipeData", "BlockIdData", "BlockConnectionStorage"]);

/** What is looked at here without being translated. How the data are read is in tools/data. */
const READ = /^(loadMappings|loadBiMappings|loadBackwardsItemMappings|getLogger|registerPackets|registerRewrites|get\w*Rewriter|getMappingData|createPacketTypesProvider|types|mappedTypes|createStorables|init|typeFromId|equals|hashCode|toString|inputSerializerVersion|outputSerializerVersion)$/;

const HEADER = "//! Generated by `bun run transpile generate` in tools/transpiler from the Java of the pinned upstreams. Do not edit.";

export interface Refusal {
  file: string;
  line: number;
  shape: string;
  statements: number;
}

export interface Item {
  module: string;
  name: string;
  code: string;
  /** Where it stands in Java, so that it stands there in Rust too */
  line: number;
  file: string | null;
}

export interface StepFiles {
  step: Step;
  title: string;
  /** The code of the module of the step itself */
  root: string;
  refusals: Refusal[];
  /** How many statements of Java were translated, without those that are refused */
  statements: number;
  byHand: number;
}

const only = (method: Method | null | undefined): Node | null => {
  const all = method?.node.body?.all as Node[] | undefined;
  return all?.length === 1 && all[0]!.k === "return" ? (all[0]!.a as Node) : null;
};

/** Loops through names that stand there, written as what they do for each of them */
const unrolled = (statements: Node[]): Node[] => {
  const lists = new Map<string, Node[]>();
  const replaced = (node: unknown, name: string, by: Node): unknown => {
    if (Array.isArray(node)) return node.map((it) => replaced(it, name, by));
    if (node === null || typeof node !== "object") return node;
    const it = node as Node;
    return it.k === "id" && it.n === name ? by : Object.fromEntries(Object.entries(it).map(([key, value]) => [key, replaced(value, name, by)]));
  };
  return statements.flatMap((it) => {
    if (it.k === "var" && it.init?.k === "call" && it.init.n === "of" && (it.init.args as Node[]).every((one) => typeof one.c === "string")) {
      lists.set(it.n!, it.init.args);
      return [];
    }
    const names = it.k === "each" && it.in.k === "id" ? lists.get(it.in.n) : undefined;
    return names ? names.flatMap((name) => replaced(it.body.k === "block" ? it.body.all : [it.body], it.var.n, name) as Node[]) : [it];
  });
};

/** A constant for a map or a set of the class. Whoever asks for it gets it with these or is refused. */
const isConstantPut = (one: Node) =>
  one.k === "do" && one.a.k === "call" && ["put", "add"].includes(one.a.n!) && one.a.of?.k === "id" && one.a.of.s === "field" && (one.a.args as Node[]).every((given) => given.c !== undefined);

export class StepWriter {
  readonly refusals: Refusal[] = [];
  private readonly body: Body;

  constructor(private readonly world: Vivianite, private readonly step: Step) {
    const target = { label: null, used: false, type: "void", optional: false, inPlace: null };
    this.body = new Body(world, { of: step.protocol, step, dynamic: step.protocol.name, self: null, context: "context", target });
  }

  /** The method of the protocol that a step has itself */
  private own(name: string, count = 0, of = this.step.protocol.name): Method | null {
    for (const it of this.world.program.family(of)) {
      const found = it.methods.find((one) => one.name === name && one.sig.length === count && one.node.body);
      if (found) return /\.(AbstractProtocol|Protocol)$/.test(it.name) ? null : found;
    }
    return null;
  }

  /** `Class.method/n` of the step for code that is written by hand, which refers to it by its path */
  need(title: string) {
    if (!title.includes("/")) return this.world.needStatic(title);
    const [, of, name, count] = /^([\w.]+)\.(\w+)\/(\d+)$/.exec(title)!;
    if (name === "converters") {
      const found = [...this.world.program.classes.values()].find((it) => stepOf(it.file) === this.step.java && it.simple === of);
      return this.world.converters(found!, this.step);
    }
    // Or of another step, if only one has a class of this name
    const all = [...this.world.program.classes.values()].filter((it) => it.simple === of);
    const own = all.filter((it) => stepOf(it.file) === this.step.java);
    const found = (own.length > 0 || all.length > 1 ? own : all).flatMap((it) => it.methods).find((it) => it.name === name && it.sig.length === Number(count) && it.node.body);
    if (!found) throw new Error(`${this.step.name} has no ${title}`);
    const it = this.world.write(found, this.step, found.of.name);
    if (it.refused) throw new Error(`${title} is needed, but ${it.refused.shape} in line ${it.refused.at.l} of ${it.refused.of.simple}`);
  }

  private note(error: Refused, of: Class, statements = 1): string {
    of = error.of ?? of;
    const file = of.file.split("/").at(-1)!;
    this.refusals.push({ file, line: error.at.l, shape: error.shape, statements });
    return `${file}:${error.at.l} ${error.shape}`;
  }

  private attempt<T>(action: () => T, of: Class = this.step.protocol): T | null {
    try {
      return action();
    } catch (error) {
      if (!(error instanceof Refused)) throw error;
      this.problems.push(this.note(error, of));
      return null;
    }
  }

  /** What makes the whole step unfinished */
  private readonly problems: string[] = [];

  /** The class of a rewriter of the step, `null` if it has none */
  private rewriter(getter: string): Value | null {
    const method = this.own(getter);
    if (!method || !method.node.body) return null;
    const given = only(method);
    if (given?.k === "lit" && given.c === undefined) return null;
    return this.body.expression({ k: "call", l: method.node.l, n: getter, sig: [], args: [], o: this.step.protocol.name, t: method.node.t!, of: { k: "id", l: method.node.l, n: "this", t: this.step.protocol.name } });
  }

  /** Who changes texts. The shared code only asks the one that the protocol tells it about. */
  private texts(): Value | null {
    const told = this.rewriter("getComponentRewriter");
    if (told || this.own("getComponentRewriter")) return told;
    const { program } = this.world;
    const isForTexts = (it: Node | undefined): boolean => it?.k === "new" && [...program.family(erased(it.o ?? it.t!))].some((of) => of.simple === "ComponentRewriterBase");
    const { fields, methods } = this.step.protocol;
    const kept = [...fields.values()].filter((it) => !this.world.fieldByHand(this.step.protocol, it.n!)).map((it) => it.init as Node | undefined).filter(isForTexts);
    // One that is only made to register packets
    const made = () => methods.flatMap((it) => (it.node.body ? [...walk(it.node.body)] : [])).filter((it) => isForTexts(it) && ((it.args as Node[])[0]?.n === "this" || stepOf(program.classes.get(erased(it.o ?? it.t!))?.file ?? "")));
    const own = kept.length > 0 ? kept : made();
    return own.length === 1 ? { code: "RULES", type: erased(own[0]!.o ?? own[0]!.t!), mode: "symbol", symbol: "rewriter" } : null;
  }

  /** The modules of the packets: from and to for the client, from and to for the server */
  private packetSets(): string[][] {
    const { protocol } = this.step;
    const constructor = protocol.methods.find((it) => it.name === "<init>" && it.node.body);
    const above = constructor?.node.body.all.find((it: Node) => it.k === "do" && it.a.k === "call" && (it.a.n === "super" || it.a.n === "<init>"))?.a as Node | undefined;
    const provider = only(this.own("createPacketTypesProvider"));
    const module = (it: Node): string => {
      const name = simple(it.of?.o ?? it.of?.t ?? "");
      return this.world.known.packets.get(name) ?? refuse(it, `the packets ${name}`);
    };
    const sets = provider?.args?.length === 4
      ? (provider.args as Node[]).map((it) => (it.args as Node[]).slice(1).flatMap((one) => (one.k === "array" ? (one.values as Node[]) : [one])).map(module))
      : (above?.args as Node[] | undefined)?.map((it) => (it.n === "class" ? [module(it)] : []));
    // A base protocol and a few steps have no packets that change
    const [from, to, server, client] = sets?.length === 4 ? sets : [[], [], [], []];
    // Java finds these by their state. They are the same in all versions.
    const login = (to: string) => (from!.length > 0 ? [`${to}_login`] : []);
    return [[...from!, ...login("clientbound")], [...to!, ...login("clientbound")], [...client!, ...login("serverbound")], [...server!, ...login("serverbound")]];
  }

  private packets(): string {
    const [from, to, client, server] = this.packetSets().map((all) => all.map((it) => `packets::${it}::ALL`).join(", "));
    return `static PACKETS: PacketSets = PacketSets {
clientbound_from: &[${from}],
clientbound_to: &[${to}],
serverbound_from: &[${client}],
serverbound_to: &[${server}],
};`;
  }

  /** What all steps between these versions register */
  private shared(): string {
    const sets = this.attempt(() => this.packetSets());
    if (!sets) return "";
    const body = new Body(this.world, { ...this.body.around, isRegistering: true, context: null });
    const lines = this.attempt(() => this.world.shared.write(this.step.protocol, body, {
      rewriter: (getter) => this.rewriter(getter),
      packet: (name, state, direction) => {
        const module = (direction === "Clientbound" ? sets[0]! : sets[2]!).find((it) => {
          const set = this.world.known.sets.get(it)!;
          return set.state === state && set.names.has(name);
        });
        return module ? `packets::${module}::${name}` : null;
      },
      note: (error, of) => this.note(error, of),
      hasData: this.world.hasData(this.step),
    })) ?? [];
    return lines.length === 0 ? "" : `let result = (|| -> Result<(), Error> {\n${lines.join("\n")}\nOk(())\n})();\nif let Err(error) = result {\nregistry.refuse(&error.to_string());\n}\n`;
  }

  private hook(it: Hook): string | null {
    const rewriter = this.attempt(() => (it.getter === "getComponentRewriter" ? this.texts() : this.rewriter(it.getter)));
    if (!rewriter) return null;
    const known = this.world.program.classes.get(erased(rewriter.type));
    if (!known) return null;
    const found = [...this.world.program.family(known.name)].flatMap((one) => one.methods).find((one) => one.name === it.method && one.sig.length === it.given.length && one.sig.every((type, index) => !/\.JsonObject$/.test(type) && it.given[index]) && one.node.body);
    // What all have is what the trait does anyway
    if (!found || found.of.simple in RECIPES || (!stepOf(found.of.file) && found.of.simple !== "BlockRewriter1_21_5")) return null;
    const args = it.given.map((value): Node => ({ k: "given", l: found.node.l, t: value.type, value }));
    const call: Node = { k: "call", l: found.node.l, n: found.name, sig: found.sig, args, o: known.name, t: found.node.t!, of: { k: "given", l: found.node.l, t: rewriter.type, value: rewriter } };
    if (!it.gives) asStatement(call);
    try {
      // A function by hand gets what it gives back
      const code = this.body.expression(call).code.replace(/^(crate::by_hand::.*)&entries\b/, it.gives ? "$1entries" : "$&");
      const hasContext = it.rust.includes("context:");
      if (!hasContext && /\bcontext\b/.test(code)) refuse(found.node, "a connection that the shared code doesn't give");
      if (it.gives) return `fn ${it.rust} -> Result<${it.gives}, Error> {\n${code.endsWith("?") ? code.slice(0, -1) : `Ok(${code})`}\n}`;
      return `fn ${it.rust} -> Result<(), Error> {\n${code}${/\}$/.test(code) ? "" : ";"}\nOk(())\n}`;
    } catch (error) {
      if (!(error instanceof Refused)) throw error;
      return `fn ${it.rust.replace(/(mut )?\b\w+: /g, "_: ")} -> Result<${it.gives ?? "()"}, Error> {\nErr(ErrorKind::NotPorted(${string(this.note(error, found.of))}).into())\n}`;
    }
  }

  private ownItem(it: (typeof OWN_ITEMS)[number]): string | null {
    const rewriter = this.attempt(() => this.rewriter(it.hook.getter));
    const method = rewriter && this.world.program.method(erased(rewriter.type), it.hook.method, it.hook.given.map((one) => one!.type));
    if (!method || !stepOf(method.of.file) || this.world.known.byHand.has(`${this.step.name} ${method.of.simple}.${method.name}/2`)) return null;
    const code = this.hook(it.hook);
    return code && `fn ${it.rust} {\nSome(|${it.parameters}| ${code.slice(code.indexOf("{"))})\n}`;
  }

  /** What the tracker of a step does by itself, which is written by hand */
  private tracker(): string[] {
    const { program, known, usedByHand } = this.world;
    const init = this.step.protocol.methods.find((it) => it.name === "init" && it.node.body);
    const calls = init ? [...walk(init.node.body)].filter((it) => it.k === "call" && /^(add|set)EntityTracker$/.test(it.n!)) : [];
    return calls.flatMap((call) => {
      // Without one it is the tracker that all have
      const made = (call.args as Node[])[call.n === "addEntityTracker" ? 1 : 0];
      const of = made?.k === "new" ? program.classes.get(erased(made.o ?? made.t!)) : null;
      if (!of || !stepOf(of.file)) return [];
      return of.methods.flatMap((it) => {
        const above = it.node.overrides as string[] | undefined;
        if (!it.node.body || !above?.length) return [];
        const own = known.byHand.get(`${this.step.name} ${of.simple}.${it.name}/${it.sig.length}`);
        if (own && it.name === "removeEntity") {
          usedByHand.set(own, it.node.body);
          return [`fn before_remove(&self) -> Option<rewriter::entity::BeforeRemove> {\nSome(${own.path}::${own.name})\n}`];
        }
        // Whoever calls it calls this one before
        if (own && it.name === "addEntity") {
          usedByHand.set(own, it.node.body);
          return [];
        }
        if (own && it.name === "setClientEntityId") {
          usedByHand.set(own, it.node.body);
          return [`fn before_client_entity(&self) -> Option<rewriter::entity::BeforeRemove> {\nSome(${own.path}::${own.name})\n}`];
        }
        if (own && /^clear(Entities)?$/.test(it.name)) {
          usedByHand.set(own, it.node.body);
          return it.name === "clear" ? [] : [`fn after_clear(&self) -> Option<rewriter::entity::AfterClear> {\nSome(${own.path}::${own.name})\n}`];
        }
        this.problems.push(this.note(new Refused(it.node, `an own EntityTracker.${it.name}/${it.sig.length}`), of));
        return [];
      });
    });
  }

  private chunk(): string | null {
    const rewriter = this.attempt(() => this.rewriter("getBlockRewriter"));
    const found = rewriter && this.world.program.method(rewriter.type, "handleChunk1_18", [WRAPPER]);
    if (!found || !stepOf(found.of.file)) return null;
    const own = this.world.known.byHand.get(`${this.step.name} ${found.of.simple}.handleChunk1_18/1`);
    if (!own) return `fn ${CHUNK} -> Result<(), Error> {\nErr(ErrorKind::NotPorted(${string(this.note(new Refused(found.node, "a chunk"), found.of))}).into())\n}`;
    this.world.usedByHand.set(own, found.node.body);
    return `fn ${CHUNK} -> Result<(), Error> {\n${own.path}::${own.name}(context, chunk)\n}`;
  }

  /** All that a step has told while it registered its packets */
  private configured(): string[] {
    const { step, world } = this;
    const all = world.configured.filter((it) => it.step === step);
    const of = (kind: string) => all.filter((it) => it.kind === kind);
    const parts: string[] = [];
    const refused = (it: (typeof all)[number]) => it.refused && `Err(ErrorKind::NotPorted(${string(`${it.refused.of.file.split("/").at(-1)}:${it.refused.at.l} ${it.refused.shape}`)}).into())`;
    const filters = of("filter");
    if (filters.length > 0) {
      const lines = filters.map((it, index) => {
        const call = refused(it) ? `return ${refused(it)};` : `${it.name}(event)?;`;
        const conditions = [...(index > 0 ? ["!event.is_cancelled"] : []), ...(it.key ? [it.key] : [])];
        return conditions.length > 0 ? `if ${conditions.join(" && ")} {\n${call}\n}` : call;
      });
      parts.push(`fn handle_entity_data(&self, event: &mut Event<'_, '_>) -> Result<(), Error> {\n${lines.join("\n")}\nOk(())\n}`);
    }
    const strip = (key: string) => key.replace(/^(minecraft)?:/, "");
    const entries = of("registry entry");
    if (entries.length > 0) {
      const byName = new Map(entries.map((it) => [strip(it.key), it]));
      const lines = [...byName].map(([key, it]) => `${string(key)} => ${refused(it) || `${it.name}(key, java::compound_tag_mut(tag)?)`},`);
      parts.push(`fn handle_registry_entry(&self, registry: &str, key: &str, tag: &mut Tag) -> Result<(), Error> {\nmatch registry {\n${lines.join("\n")}\n_ => Ok(()),\n}\n}`);
    }
    const tags = [...of("tags").map((it) => it.key), ...(EARLY[simple(step.protocol.name)] ?? [])];
    if (tags.length > 0) {
      const list = (name: string, all = tags) => `&[${all.filter((it) => it.startsWith(`${name} `)).map((it) => it.slice(name.length + 1)).join(", ")}]`;
      parts.push(`fn tags(&self) -> &'static rewriter::tag::Changes {
static IT: rewriter::tag::Changes = rewriter::tag::Changes {
removed_registries: ${list("removed_registries")},
renamed: ${list("renamed")},
removed: ${list("removed")},
added: [${list("added", tags.slice(0, this.tagsBefore))}, ${list("added", tags.slice(this.tagsBefore))}],
};
&IT\n}`);
    }
    const removed = of("removed registry");
    if (removed.length > 0) parts.push(`fn removed_registries(&self) -> &'static [&'static str] {\n&[${removed.map((it) => string(strip(it.key))).join(", ")}]\n}`);
    const added = of("entries");
    for (const it of added) if (it.refused) this.problems.push(`${it.refused.of.file.split("/").at(-1)}:${it.refused.at.l} ${it.refused.shape}`);
    const gone = of("removed effects").flatMap((it) => it.key.split(","));
    if (gone.length > 0) parts.push(`fn removed_enchantment_effects(&self) -> &'static [&'static str] {\n&[${gone.map(string).join(", ")}]\n}`);
    const old = of("old enchantment").map((it) => it.key);
    if (old.length > 0) parts.push(`fn old_enchantments(&self) -> rewriter::old_enchantments::Unknown {\nrewriter::old_enchantments::Unknown { names: &[${old.map((it) => it.slice(it.indexOf(" ") + 1)).join(", ")}], is_json: ${old[0]!.split(" ")[0]} }\n}`);
    const legacy = of("legacy enchantment").map((it) => it.key);
    if (legacy.length > 0) parts.push(`fn legacy_enchantments(&self) -> rewriter::legacy_enchantments::Unknown {\nrewriter::legacy_enchantments::Unknown { names: &[${legacy.map((it) => it.slice(it.indexOf(" ") + 1)).join(", ")}], without_level: &[${of("legacy hidden levels").map((it) => it.key).join(", ")}], keeps_glowing: ${legacy[0]!.split(" ")[0]} }\n}`);
    const sounds = of("legacy sound").map((it) => it.key);
    if (sounds.length > 0) parts.push(`fn legacy_sounds(&self) -> &'static [rewriter::legacy_sounds::Sound] {\n&[\n${sounds.join(",\n")}\n]\n}`);
    const objects = of("object replacement").map((it) => it.key);
    if (objects.length > 0) parts.push(`fn object_replacements(&self) -> &'static [(crate::data::ObjectType, rewriter::legacy_items::Object)] {\nconst ALL: &[(crate::data::ObjectType, rewriter::legacy_items::Object)] = &[\n${objects.join(",\n")}\n];\nALL\n}`);
    for (const it of of("legacy block entity")) {
      if (it.refused) refused(it);
      else parts.push(`fn legacy_block_entity(&self) -> Option<(i32, rewriter::legacy_items::BlockEntityHandler)> {\nSome((${it.key}, ${it.name}))\n}`);
    }
    const effects = of("effect");
    if (effects.length > 0) {
      const lines = effects.map((it) => `${string(it.key)} => ${refused(it) || `${it.name}(effect).map(|_| true)`},`);
      parts.push(`fn enchantment_effect(&self, kind: &str, effect: &mut Compound) -> Result<bool, Error> {\nmatch kind {\n${lines.join("\n")}\n_ => Ok(false),\n}\n}`);
    }
    const known = added.filter((it) => !it.refused);
    const registries = Map.groupBy(known, (it) => strip(it.key));
    const lines = [...registries].map(([key, all]) => `(${string(key)}, &[${all.map((it) => it.name).join(", ")}])`);
    if (known.length > 0) parts.push(`fn added_entries(&self) -> &'static [(&'static str, &'static [rewriter::NewEntries])] {\n&[${lines.join(", ")}]\n}`);
    return parts;
  }

  /** `None` if the step has nothing that the shared parts want to know */
  private rules(): string | null {
    const { step, world } = this;
    const { protocol } = step;
    const getters = ["getEntityRewriter", "getItemRewriter", "getBlockRewriter", "getComponentRewriter", "getParticleRewriter", "getTagRewriter", "getRegistryDataRewriter", "getRecipeRewriter"];
    if (!this.own("getMappingData") && getters.every((it) => !this.own(it)) && !world.configured.some((it) => it.step === step)) return null;
    const parts: string[] = [`fn is_backwards(&self) -> bool {\n${step.isBackwards}\n}`];
    const items = this.own("getItemRewriter") ? this.attempt(() => this.rewriter("getItemRewriter"))?.type : undefined;
    const isLegacy = !!items && world.program.family(erased(items)).some((it) => it.simple === "LegacyBlockItemRewriter");
    if (this.legacyItems) parts.push(`fn legacy_items(&self) -> Option<&'static crate::data::LegacyItems> {\nSome(&tables::${this.legacyItems})\n}`);
    if (step.isBackwards && items && (isLegacy || !world.program.family(erased(items)).some((it) => /^Backwards(Structured)?ItemRewriter(Base)?$/.test(it.simple)))) parts.push("fn backs_up_items(&self) -> bool {\nfalse\n}");
    if (step.table) parts.push(`fn data(&self) -> &'static StepData {\n&tables::${step.table}\n}`);

    const entities = this.attempt(() => this.rewriter("getEntityRewriter"));
    if (entities) {
      const method = world.program.method(entities.type, "typeFromId", ["int"]);
      const name = /^EntityTypes(\d\w*?)(?:\.EntityType)?$/.exec(simple(only(method)?.o ?? ""))?.[1];
      const table = `ENTITY_TYPES_${name?.toUpperCase()}`;
      if (name && world.known.tables.has(table) && only(method)!.args.length === 1) parts.push(`fn entity_types(&self) -> &'static EntityTypes {\n&tables::${table}\n}`);
      else this.problems.push(this.note(new Refused(method?.node ?? protocol.node, "the types of entities"), method?.of ?? protocol));
      parts.push(...this.replacements(entities));
    }
    const newId = entities && world.program.method(entities.type, "newEntityId", ["int"]);
    if (newId && newId.of.simple !== "EntityRewriter") this.attempt(() => {
      const written = world.write(newId, step, entities.type);
      if (written.refused) return void refuse(newId.node, written.refused.shape);
      parts.push(`fn new_entity_id(&self, id: i32) -> i32 {\n${written.module}::${written.name}(id).unwrap_or(id)\n}`);
    }, newId.of);
    // Recipes have items also where nobody rewrites them
    const isOfItems = !!this.own("getItemRewriter") || protocol.methods.some((it) => it.name === "registerPackets" && [...walk(it.node.body)].some((one) => one.k === "new" && simple(one.o ?? one.t!) === "RecipeRewriter"));
    const [before, after] = ["types", "mappedTypes"].map((it, index) => {
      const given = only(this.own(it));
      // Before 1.20.5 only the rewriters say what they read and write, and that is what these versions have
      const own = isOfItems && `TYPES_${world.lastTypes(/^v(\w+)to(\w+)$/.exec(step.java)![index + 1]!)}`;
      if (!given) return own && world.known.versions.has(own) ? own : null;
      const name = `TYPES_${given.k === "new" ? /^Types(1_\w+)$/.exec(simple(given.o ?? given.t!))?.[1] : given.n?.replace(/^V/, "")}`;
      if (world.known.versions.has(name)) return name;
      this.problems.push(this.note(new Refused(given, `the types of ${given.n}`), protocol));
      return null;
    });
    if (isOfItems && !(before && after)) this.problems.push(this.note(new Refused(protocol.node, "items of an unknown version"), protocol));
    if (before && after) parts.push(`fn version_types(&self) -> Option<(&'static VersionTypes, &'static VersionTypes)> {\nSome((&${before}, &${after}))\n}`);
    const init = protocol.methods.find((it) => it.name === "init" && it.node.body);
    if (init && [...walk(init.node.body)].some((it) => (it.k === "call" && it.n === "addItemHasher") || (it.k === "new" && simple(it.o ?? it.t!) === "ItemHasherBase"))) parts.push("fn hashes_items(&self) -> bool {\ntrue\n}");
    if (this.own("getItemRewriter")) {
      parts.push(`fn backup_name(&self) -> &'static str {\n${string(`${{ ViaVersion: "VV", ViaBackwards: "VB", ViaRewind: "VR" }[protocol.file.split("/")[0]!]}|${protocol.simple}`)}\n}`);
      const items = this.attempt(() => this.rewriter("getItemRewriter"));
      if (items && [...world.program.family(items.type)].some((it) => it.simple === "BackwardsFullStructuredItemRewriter")) parts.push("fn keeps_hashes(&self) -> bool {\ntrue\n}");
      if (items && this.doesNothing(items.type, "handleRewritables")) parts.push("fn rewrites_components(&self) -> bool {\nfalse\n}");
      if (step.versions) parts.push(`fn server_version(&self) -> &'static str {\n${string(step.versions[0])}\n}`);
    }
    const recipes = this.attempt(() => this.rewriter("getRecipeRewriter"));
    const format = recipes && [...world.program.family(recipes.type)].map((it) => RECIPES[it.simple]).find((it) => it);
    const hasOwnFormat = [...world.known.byHand.keys()].some((it) => it.startsWith(`${step.name} `) && it.endsWith(".handleSmithingTrimSlotDisplay/1"));
    if (format && !hasOwnFormat) parts.push(`fn recipes(&self) -> rewriter::recipe::Format {\nrewriter::recipe::Format::${format}\n}`);
    const texts = this.attempt(() => this.texts());
    if (texts && [...world.program.family(texts.type)].some((it) => it.simple === "JsonNBTComponentRewriter")) {
      const version = (name: string): string => {
        const method = [...world.program.family(texts!.type)].flatMap((it) => it.methods).find((it) => it.name === name && it.node.body)!;
        const given = method.node.body.all.at(-1)?.a as Node | undefined;
        if (given?.k === "call" && given.n === "inputSerializerVersion") return version(given.n);
        if (given?.k === "sel" && /^V\d/.test(given.n!)) return `Some(SerializerVersion::${given.n})`;
        return given?.k === "lit" ? "None" : (this.problems.push(this.note(new Refused(method.node, "a version of texts"), method.of)), "None");
      };
      parts.push(`fn old_texts(&self) -> Option<rewriter::text::OldTexts> {\nSome(rewriter::text::OldTexts { input: ${version("inputSerializerVersion")}, output: ${version("outputSerializerVersion")} })\n}`);
    }
    if (!this.own("getRegistryDataRewriter")) parts.push("fn has_registries(&self) -> bool {\nfalse\n}");
    if (texts && !world.readsTags(texts.type, this.step)) parts.push("fn has_json_texts(&self) -> bool {\ntrue\n}");
    if (!this.own("getComponentRewriter")) parts.push("fn has_texts(&self) -> bool {\nfalse\n}");
    if (texts && [...world.program.family(texts.type)].some((it) => it.name.startsWith("com.viaversion.viabackwards.api.rewriters.text."))) {
      const version = protocol.simple.replace("Protocol", "").split("To")[0];
      const table = `TRANSLATIONS_${version}`;
      const isOwn = [...world.program.family(texts.type)].filter((it) => stepOf(it.file)).every((it) => it.methods.filter((one) => one.name === "<init>").every((one) => ![...walk(one.node.body)].some((node) => node.k === "call" && node.n === "super" && node.args.some((given: Node) => typeof given.c === "string"))));
      if (world.known.tables.has(table) && isOwn) parts.push(`fn translations(&self) -> Option<&'static TextMap> {\nSome(&tables::${table})\n}`);
      else this.problems.push(this.note(new Refused(protocol.node, "the translations of another version"), protocol));
    }
    for (const it of BY_HAND) {
      const found = this.attempt(() => (it.of ? this.texts() : this.rewriter(it.getter)));
      const method = found && [...world.program.family(found.type)].flatMap((of) => of.methods).find((one) => one.name === it.method && one.node.body && (!it.of || simple(one.sig.at(-1)!) === it.of));
      const own = method && stepOf(method.of.file) ? world.known.byHand.get(`${step.name} ${method.of.simple}.${it.method}/${method.sig.length}`) : undefined;
      if (own) world.usedByHand.set(own, method!.node.body);
      if (own) parts.push(`fn ${it.rust} {\n${it.given === null ? `Some(${own.path}::${own.name})` : `${own.path}::${own.name}(${it.given})`}\n}`);
    }
    const states = [...world.known.byHand].find(([title]) => title.startsWith(`${step.name} `) && title.endsWith(".getNewBlockStateId/1"))?.[1];
    const checks = world.program.classes.get(erased(this.own("getMappingData")?.node.t ?? ""))?.methods.find((it) => it.name === "checkValidity" && it.sig.length === 3);
    if (checks && stepOf(checks.of.file)) this.attempt(() => {
      const given = only(checks);
      if (given?.k !== "id" || given.n !== checks.node.params[1]?.n) return void refuse(checks.node, "what stands for an id that is missing");
      parts.push("fn keeps_missing_ids(&self) -> bool {\ntrue\n}");
    }, checks.of);
    if (states) parts.push(`fn new_state(&self, id: i32) -> i32 {\n${states.path}::${states.name}(id)\n}`);
    for (const it of OWN_ITEMS) {
      const code = this.ownItem(it);
      if (code) parts.push(code);
    }
    const json = texts && [...world.program.family(texts.type)].map((it) => world.known.byHand.get(`${this.step.name} ${it.simple}.handleTranslate/2`)).find((it) => it);
    if (json) parts.push(`fn handle_translate_json(&self, _: Rules, object: &mut crate::json::Object, key: &str) -> Result<(), Error> {\n${json.path}::${json.name}(object, key)\n}`);
    for (const it of HOOKS) {
      const code = this.hook(it);
      if (code) parts.push(code);
    }
    parts.push(...this.tracker());
    const chunk = this.chunk();
    if (chunk) parts.push(chunk);
    parts.push(...this.configured());
    return `struct Own;\n\npub(crate) const RULES: Rules = &Own;\n\nimpl Rewriters for Own {\n${parts.join("\n\n")}\n}`;
  }

  /** All classes of the step itself that it makes objects of */
  private made(): Set<string> {
    const { program } = this.world;
    const made = new Set([this.step.protocol.name]);
    const byHand = new Set(this.world.usedByHand.values());
    const generated = function* (node: Node): Generator<Node> {
      if (byHand.has(node)) return;
      yield node;
      for (const part of parts(node)) yield* generated(part);
    };
    for (const of of program.classes.values()) {
      if (stepOf(of.file) !== this.step.java || of.file.split("/").at(-2) === "packet") continue;
      const bodies = [...of.methods.map((it) => it.node.body), ...[...of.fields.values()].map((it) => it.init)].filter((it) => it);
      for (const it of bodies.flatMap((one) => [...generated(one)])) if (it.k === "new") made.add(erased(it.body?.n ?? it.o ?? it.t!));
    }
    return made;
  }

  private isRewriter(of: Class): boolean {
    return [`${VIA}api.rewriter.Rewriter`, `${VIA}api.rewriter.RegistryDataRewriter`].some((one) => this.world.program.is(of.name, one));
  }

  /** The constructors of all objects that the step makes, with the class that is made */
  private *constructed(): Generator<[string, Class, Method]> {
    const { world } = this;
    const isOfCommands = (of: Class) => [...world.program.family(of.name)].some((it) => it.simple === "CommandRewriter");
    for (const name of this.made()) for (const of of world.program.family(name)) {
      if (!stepOf(of.file) || SHARED_RECIPES.has(of.simple) || world.life(of) !== "one" || isOfCommands(of) || world.program.is(of.name, `${VIA}api.platform.providers.Provider`)) continue;
      const it = of.methods.find((one) => one.name === "<init>" && one.node.body);
      if (it) yield [name, of, it];
    }
  }

  /** Other classes do nothing when they are made. This is known when everything is written, as some are only made by what is by hand. */
  private lost() {
    for (const [, of, it] of this.constructed()) if (!this.isRewriter(of) && of.name !== this.step.protocol.name) {
      const isConverter = (one: Node) => one.k === "do" && one.a.k === "call" && /^register(Empty)?$/.test(one.a.n!) && simple(one.a.args[0]?.t ?? "").startsWith("StructuredDataKey");
      const lost = (it.node.body.all as Node[]).find((one) => !isConverter(one) && !isConstantPut(one) && (one.k !== "do" || (one.a.k === "call" && !/^(super|this|<init>)$/.test(one.a.n!))));
      if (lost) this.problems.push(this.note(new Refused(lost, `what a ${of.simple} does when it is made`), of));
    }
  }

  /** The table of the blocks and items that a client before 1.12.2 doesn't know */
  private legacyItems: string | null = null;

  /** What rewriters do when they are made, besides keeping what they are given */
  private constructors(): string[] {
    const { world, step } = this;
    const lines: string[] = [];
    for (const [name, of, it] of this.constructed()) {
      if (!this.isRewriter(of)) continue;
      const statements = unrolled(it.node.body.all);
      const body = new Body(world, { of, step, dynamic: name, self: null, context: null, isRegistering: true, target: { label: null, used: false, type: "void", optional: false, inPlace: null } });
      body.prepare({ ...it.node.body, all: statements }, it.node.params).forEach((one, index) => {
        const type = it.sig[index]!;
        if (world.program.is(type, `${VIA}api.protocol.Protocol`)) body.parameter(one, { code: "RULES", type: step.protocol.name, mode: "symbol", symbol: "protocol" });
      });
      for (const one of statements) {
        const call = one.k === "do" && one.a.k === "call" ? one.a : null;
        if (call && (call.n === "super" || call.n === "<init>" || call.n === "this")) {
          // `LegacyBlockItemRewriter`: the name of a table
          const [title, ...more] = (call.args as Node[]).filter((given) => typeof given.c === "string").map((given) => `LEGACY_ITEMS_${String(given.c).replaceAll(".", "_")}`);
          if (title && more.length === 0 && world.program.family(of.name).some((it) => it.simple === "LegacyBlockItemRewriter") && world.known.tables.has(title)) {
            this.legacyItems = title;
            continue;
          }
          // The types of a version are in its table
          if ((call.args as Node[]).some((given) => given.k === "lambda" || typeof given.c === "string")) this.problems.push(this.note(new Refused(one, "what a rewriter gives the class above it"), of));
          continue;
        }
        if (one.k === "do" && one.a.k === "assign" && (one.a.b.k === "id" || one.a.b.n === "nbtTagName")) continue;
        if (isConstantPut(one)) continue;
        const code = this.attempt(() => body.statements([one]), of);
        if (code?.trim()) lines.push(code);
      }
    }
    return [...this.told(), ...lines];
  }

  /** What methods of the protocol tell the rewriters that they make: `registryDataRewriter = registryDataRewriter()` */
  private told(): string[] {
    const { world, step } = this;
    const lines: string[] = [];
    for (const { init } of step.protocol.fields.values()) {
      if (init?.k !== "call" || init.static || init.o !== step.protocol.name) continue;
      const method = world.program.method(init.o!, init.n!, init.sig!);
      const all = (method?.node.body?.all ?? []) as Node[];
      const given = all.at(-1)?.k === "return" ? (all.at(-1)!.a as Node) : null;
      const own = all.find((it) => it.k === "var" && given?.k === "id" && it.n === given.n);
      if (!method || own?.init?.k !== "new") continue;
      const body = new Body(world, { of: step.protocol, step, dynamic: step.protocol.name, self: null, context: null, isRegistering: true, target: { label: null, used: false, type: "void", optional: false, inPlace: null } });
      const [rewriter] = body.prepare({ ...method.node.body, all: all.filter((it) => it !== own) }, [own]);
      body.parameter(rewriter!, { code: "RULES", type: erased(own.init.o || own.t!), mode: "symbol", symbol: "rewriter" });
      const code = this.attempt(() => body.statements(all.filter((it) => it !== own && it !== all.at(-1))), step.protocol);
      if (code?.trim()) lines.push(code);
    }
    return lines;
  }

  /** How many things a step has said about tags before its data were there */
  private tagsBefore = 0;

  /** What a protocol does after its data are there, besides telling the types their ids */
  private loaded(): string {
    const method = this.step.protocol.methods.find((it) => it.name === "onMappingDataLoaded" && it.sig.length === 0 && it.node.body);
    const count = () => this.world.configured.filter((it) => it.step === this.step && it.kind === "tags").length;
    this.tagsBefore = count();
    if (!method || this.isOnlyTypes(method)) return "";
    this.loading = method;
    const body = new Body(this.world, { ...this.body.around, isRegistering: true, context: null });
    body.prepare(method.node.body, []);
    const lines: string[] = [];
    for (const it of method.node.body.all as Node[]) {
      if (this.isType(it)) {
        if (it.a.n === "onMappingDataLoaded") this.tagsBefore = count();
        continue;
      }
      // Kept in a static field: whoever reads it is refused, as it gets its value later
      if (it.k === "do" && it.a.k === "assign" && !it.a.op && it.a.a.static && it.a.a.s === "field") continue;
      // Our tables have it already
      if (it.k === "do" && it.a.k === "call" && it.a.n === "init" && READ_FILES.has(simple(it.a.o ?? ""))) continue;
      const code = this.attempt(() => body.statements([it]), method.of);
      if (code?.trim()) lines.push(code);
    }
    return lines.length === 0 ? "" : `let result = (|| -> Result<(), Error> {\n${lines.join("\n")}\nOk(())\n})();\nif let Err(error) = result {\nregistry.refuse(&error.to_string());\n}`;
  }

  /** `init`: what a step does once for each connection. What it keeps there is made when somebody asks for it. */
  private started(): string {
    const { world, step } = this;
    const init = step.protocol.methods.find((it) => it.name === "init" && it.node.body);
    if (!init) return "";
    const user = init.node.params[0].n as string;
    const lines: string[] = [];
    const isStored = (it: Node): boolean => {
      // `if (!user.has(Some.class)) user.put(new Some())`
      const asked = it.k === "if" && !it.else && it.if.k === "un" && it.if.op === "!" ? (it.if.a as Node) : null;
      if (asked) return asked.k === "call" && asked.n === "has" && ((it.then.k === "block" ? it.then.all : [it.then]) as Node[]).every(isStored);
      // `if (settings) { X x = new X(); storables.setX(x); user.put(x); }`
      if (it.k === "if" && !it.else) return ((it.then.k === "block" ? it.then.all : [it.then]) as Node[]).every((one) => (one.k === "var" && one.init?.k === "new") || isStored(one));
      if (it.k !== "do" || it.a.k !== "call") return false;
      const call = it.a as Node;
      if (/^(addEntityTracker|addItemHasher|setItemHasher|setEntityTracker|setClientWorld)$/.test(call.n!)) return true;
      // What is kept in another shape, by hand
      const setter = /^set([A-Z]\w*)$/.exec(call.n!)?.[1];
      if (setter && /^(new|id)$/.test(call.args[0]?.k ?? "")) {
        const field = `.${snake(setter)}`;
        const storables = world.program.classes.get(erased(call.of?.t ?? ""));
        if (storables && ![...world.written.values()].some((one) => one.step === step && one.method.of !== storables && one.code?.includes(field))) return true;
      }
      if (call.n !== "put" || call.of?.k !== "id" || call.of.n !== user) return false;
      const given = call.args[0] as Node;
      const of = world.program.classes.get(erased(given.t ?? given.o!));
      if (!of || world.life(of) !== "stored") return refuse(it, "what is kept for a connection");
      if (given.k === "new" && !(given.args as Node[]).every((one) => one.k === "id" && one.n === user)) return refuse(it, "something that is kept with more than its connection");
      // `ViaManagerImpl.init` starts it for all connections, if there can be a server that old
      const watcher = WATCHERS[of.simple];
      if (watcher) {
        const { task, setting } = watcher;
        if (world.settingOf("ViaVersionConfig", setting) !== true) return refuse(it, `${task}, which isn't on`);
        const own = world.known.byHand.get(`${step.name} ${task}.run/0`) ?? refuse(it, `what ${task} does in each tick`);
        const run = [...world.program.classes.values()].find((one) => one.simple === task)?.methods.find((one) => one.name === "run");
        world.usedByHand.set(own, (run ?? refuse(it, `${task}, which isn't there`)).node.body);
        lines.push(`context.start_ticks(crate::connection::Of::${step.protocol.file.split("/")[0]!.slice(3)}, ${own.path}::${own.name}, 1);`);
      }
      // Java looks for it in each tick
      for (const task of world.program.classes.values()) {
        const above = task.node.super as string | undefined;
        if (!above?.includes("StorableObjectTask<") || !above.includes(`${of.name}>`)) continue;
        const delay = DELAYED_TASKS[task.simple];
        if (delay !== undefined && world.settingOf("ViaVersionConfig", delay) === 0) continue;
        const own = world.known.byHand.get(`${step.name} ${task.simple}.run/2`) ?? refuse(it, `what ${task.simple} does in each tick`);
        world.usedByHand.set(own, task.methods.find((one) => one.name === "run" && one.sig.length === 2)!.node.body);
        lines.push(`context.start_ticks(crate::connection::Of::${step.protocol.file.split("/")[0]!.slice(3)}, ${own.path}::${own.name}, 1);`);
      }
      return true;
    };
    // `getScheduler().scheduleRepeating(new SomeTask(), 0, 50, TimeUnit.MILLISECONDS)`, for all connections at once
    const providers = step.protocol.methods.find((it) => it.name === "register" && simple(it.sig[0] ?? "") === "ViaProviders" && it.node.body);
    if (providers) this.attempt(() => {
      for (const it of walk(providers.node.body)) {
        if (it.k !== "call" || it.n !== "scheduleRepeating") continue;
        const [made, delay, period, unit] = it.args as Node[];
        const task = made?.k === "new" ? world.program.classes.get(erased(made.o ?? made.t!)) : undefined;
        if (!task || made!.args.length > 0 || Number(delay?.c) !== 0 || Number(period?.c) % TICK !== 0 || unit?.n !== "MILLISECONDS") return refuse(it, "something that runs again and again");
        const own = world.known.byHand.get(`${step.name} ${task.simple}.run/0`) ?? refuse(it, `what ${task.simple} does in each tick`);
        world.usedByHand.set(own, task.methods.find((one) => one.name === "run" && one.sig.length === 0)!.node.body);
        lines.push(`context.start_ticks(crate::connection::Of::${step.protocol.file.split("/")[0]!.slice(3)}, ${own.path}::${own.name}, ${Number(period!.c) / TICK});`);
      }
    }, providers.of);
    const found = this.attempt(() => {
      const all = (init.node.body.all as Node[]).filter((it) => !isStored(it));
      const isAsked = (it: Node) => it.k !== "var" || all.some((other) => other !== it && [...walk(other)].some((one) => one.k === "id" && one.n === it.n));
      const body = { ...init.node.body, all: all.filter(isAsked) };
      if (body.all.length === 0) return true;
      const written = world.write({ ...init, node: { ...init.node, body } }, step, step.protocol.name);
      if (written.refused) throw Object.assign(new Refused(written.refused.at, written.refused.shape), { of: written.refused.of });
      lines.push(`${written.module}::${written.name}(context)?;`);
      return true;
    }, init.of);
    return found && lines.length > 0 ? `registry.start = Some(|context| {\n${lines.join("\n")}\nOk(())\n});` : "";
  }

  private loading: Method | null = null;

  /** `mapEntityTypeWithData`: what stands for entities that the client doesn't know. Our tables have the ids. */
  private replacements(entities: Value): string[] {
    const { world } = this;
    const family = [...world.program.family(entities.type)];
    const of = family[0]!;
    const method = of.methods.find((it) => it.name === "onMappingDataLoaded" && it.node.body);
    // The oldest steps say it before their data are there, where they say what they change
    const first = (it: Node | undefined): Node | undefined => (it?.k === "call" && it.n !== "mapEntityTypeWithData" ? first(it.of) : it);
    const early = ((of.methods.find((it) => it.name === "registerRewrites" && it.node.body)?.node.body.all ?? []) as Node[]).filter((it) => it.k === "do" && first(it.a)?.n === "mapEntityTypeWithData");
    // What an entity has besides is translated like what stands anywhere else
    const spawning = ((method?.node.body.all ?? []) as Node[]).filter((it) => it.k === "do" && it.a.k === "call" && it.a.n === "spawnEntityData");
    if (method && spawning.length > 0) this.attempt(() => {
      const body = new Body(world, { ...this.body.around, of, dynamic: of.name });
      body.prepare(method.node.body, method.node.params);
      body.statements((method.node.body.all as Node[]).filter((it) => it.k === "var" && it.init?.k === "lambda"));
      for (const it of spawning) body.expression(it.a);
    }, of);
    const told = world.configured.filter((it) => it.step === this.step && it.kind === "replacement");
    const spawns = (it: { code: string; name: string } | undefined) => (it && it.code !== "" ? `Some(${it.name})` : "None");
    for (const it of told) if (it.refused) this.problems.push(`${it.refused.of.file.split("/").at(-1)}:${it.refused.at.l} ${it.refused.shape}`);
    const isNamed = (it: Node): boolean => it.k === "call" && (/^(tag|json|plain)Name$/.test(it.n!) || (!!it.of && isNamed(it.of)));
    const named = new Set([...spawning, ...early].filter((it) => isNamed(it.a)).map((it) => { let one = it.a as Node; while (one.n !== "mapEntityTypeWithData" && one.of) one = one.of; return one.args[0].n as string; }));
    const lines = told.filter((it) => ![...named].some((one) => it.key.split(", by: ")[0]!.includes(`"${one}"`))).map((it) => `rewriter::entity_data::Replacement { of: ${it.key}, name: None, spawn: ${spawns(it)} },`);
    const isTold = !!method && family.some((it) => it.simple === "EntityRewriterBase") && !this.isOnlyTypes(method);
    if (!isTold && lines.length === 0 && early.length === 0) return [];
    this.isReplacing = isTold ? method : null;
    let hasName = false;
    for (const it of [...(isTold ? (method.node.body.all as Node[]) : []), ...early]) this.attempt(() => {
      const chain: Node[] = [];
      for (let one: Node | undefined = it.k === "do" ? it.a : undefined; one; one = one.of) if (one.k === "call") chain.unshift(one);
      const spawn = chain.at(-1)?.n === "spawnEntityData" && chain.length > 2 ? chain.pop() : null;
      const [first, second, ...rest] = chain;
      // Something that is used below
      if (it.k === "var" && it.init?.k === "lambda") return;
      if (first?.n === "onMappingDataLoaded" && !second) return;
      if (second?.n === "spawnEntityData" && rest.length === 0) return;
      if (first?.n !== "mapEntityTypeWithData" || rest.length > 0 || (second && !/^(tag|json|plain)Name$/.test(second.n!))) return void refuse(it, "what stands for an entity");
      const name = first.args[0].n as string;
      const words = name.toLowerCase().split("_").map((one) => one[0]!.toUpperCase() + one.slice(1)).join(" ");
      const type = replaced(this.body, first);
      if (second) hasName = true;
      lines.push(`rewriter::entity_data::Replacement { of: ${type}, name: ${second ? `Some(rewriter::entity_data::Name::${{ tagName: "Tag", jsonName: "Json", plainName: "Plain" }[second.n!]}(${second.n === "tagName" ? `${string(`vb.entity.${name.toLowerCase()}`)}, ` : ""}${string(words)}))` : "None"}, spawn: ${spawn ? spawns(told.find((it) => it.key === type)) : "None"} },`);
    }, of);
    if (lines.length === 0) return [];
    const parts = [`fn entity_replacements(&self) -> &'static [rewriter::entity_data::Replacement] {\n&[\n${lines.join("\n")}\n]\n}`];
    if (hasName) this.attempt(() => {
      const constructor = of.methods.find((it) => it.name === "<init>")!.node;
      const above = (constructor.body.all as Node[]).find((it) => it.k === "do" && it.a.k === "call" && it.a.n === "super")?.a ?? refuse(constructor, "the types of names");
      // Up to 1.19 all have those of 1.14
      const isOld = above.args.length === 1;
      const from = isOld ? family.find((it) => /^(VR|Legacy)?EntityRewriter$/.test(it.simple))! : of;
      const inside = isOld ? from.methods.find((it) => it.name === "<init>" && it.sig.length === 1)!.node : constructor;
      const given = isOld ? (inside.body.all[0].a as Node) : above;
      if (given.args.length !== 3) return void refuse(above, "the types of names");
      if (isOld) {
        const [name, isShown] = (given.args as Node[]).slice(1).map((it) => (/^EntityDataTypes1_(8|9|12)$/.test(simple(it.o ?? "")) ? this.body.expression(it).code : undefined) ?? world.program.classes.get(erased(it.o ?? ""))?.fields.get(it.n!)?.init?.args?.[0]?.c ?? refuse(above, "the types of names"));
        parts.push(`fn entity_name_types(&self) -> (i32, i32) {\n(${name}, ${isShown})\n}`);
        return;
      }
      const body = new Body(world, { ...this.body.around, of, dynamic: of.name });
      body.prepare(constructor.body, constructor.params);
      if (this.world.known.settings.get("always-show-original-mob-name") !== "true") return void refuse(above, "names that are not shown");
      parts.push(`fn entity_name_types(&self) -> (i32, i32) {\n(${body.expression(given.args[1]).code}, ${body.expression(given.args[2]).code})\n}`);
    }, of);
    return parts;
  }

  /** What tells the replacements of entities is not a method that nobody asks for */
  private isReplacing: Method | null = null;

  /** `Protocol.transform` by hand */
  private transform: string | null = null;

  /** Methods that Java calls through a class above, and nothing here does: of the protocol, and of all classes that the step makes objects of */
  private unasked() {
    const { program } = this.world;
    const reached = new Set([...this.world.written.values()].map((it) => it.method));
    const made = this.made();
    const seen = new Set<Method>();
    // A rewriter of another step that this one only asks something isn't one that the protocol has
    const own = new Set(["getEntityRewriter", "getItemRewriter", "getBlockRewriter", "getComponentRewriter", "getTagRewriter", "getParticleRewriter", "getRegistryDataRewriter", "getRecipeRewriter"]
      .flatMap((it) => [...program.family(erased(this.attempt(() => (it === "getComponentRewriter" ? this.texts() : this.rewriter(it)))?.type ?? ""))].map((of) => of.name)));
    for (const name of made) if (!program.is(name, `${VIA}api.platform.providers.Provider`)) for (const of of program.family(name)) {
      if (!stepOf(of.file) || this.world.life(of) !== "one" || SHARED_RECIPES.has(of.simple) || program.is(of.name, `${VIA}api.type.types.version.VersionedTypesHolder`)) continue;
      if (stepOf(of.file) !== this.step.java && !own.has(of.name)) continue;
      for (const it of of.methods) {
        const above = it.node.overrides as string[] | undefined;
        // `return Outer.this.mappedItemType()` or one of its own: the shared code takes those of the rewriter of items anyway, and the other
        // steps read a recipe with those that stand there
        if (of.outer && /^(mapped)?[iI]tem(Array)?Type$/.test(it.name) && program.is(of.name, `${VIA}rewriter.RecipeRewriter`) && it.node.body?.all.length === 1 && it.node.body.all[0].a?.n === it.name) continue;
        if (/^item(Array)?Type$/.test(it.name) && program.is(of.name, `${VIA}rewriter.RecipeRewriter`) && this.isItemTypeOfRewriter(only(it))) continue;
        if (seen.has(it) || !it.node.body || !above?.some((one) => /via(version|backwards|rewind)\./.test(one)) || reached.has(it) || READ.test(it.name)) continue;
        // Another one below it is called in its place
        if (program.method(name, it.name, it.sig) !== it) continue;
        seen.add(it);
        const own = this.world.known.byHand.get(`${this.step.name} ${of.simple}.${it.name}/${it.sig.length}`);
        if (own) {
          this.world.usedByHand.set(own, it.node.body);
          if (it.name === "transform" && of === this.step.protocol) this.transform = `${own.path}::${own.name}`;
          continue;
        }
        // Whoever asks for what it reads is translated or refused
        if (it.name === "objectTypeFromId" || it.name === "loadExtras" || program.above(of)?.simple === "PacketHandlers") continue;
        if (it.name === "register" && simple(it.sig[0] ?? "") === "ViaProviders") continue;
        // Our tables always have what there is
        if (it.name === "hasMappingDataToLoad" && it.node.body.all.length === 1 && it.node.body.all[0].k === "return" && it.node.body.all[0].a?.c === true) continue;
        // The same for whoever gives it a value, or that is by hand
        if (it.name === "transform" && [...program.family(of.name)].some((one) => one.simple === "ValueTransformer")) continue;
        if (it === this.isReplacing || it === this.loading || (it.name === "onMappingDataLoaded" && this.isOnlyTypes(it))) continue;
        if (it.node.body.all.length === 0) {
          // The rules say it, `rewrites_components`
          if (/^handleRewritablesTo(Client|Server)$/.test(it.name)) continue;
          // There was nothing to do above either
          const before = program.above(of);
          if (!(before && program.method(before.name, it.name, it.sig))?.node.body?.all.length) continue;
        }
        this.problems.push(this.note(new Refused(it.node, `an own ${simple(above.at(-1)!)}.${it.name}/${it.sig.length}`), of));
      }
    }
  }

  /** Whether it is the one that the rewriter of items was made with */
  private isItemTypeOfRewriter(it: Node | null | undefined): boolean {
    const items = this.world.program.classes.get(erased(this.attempt(() => this.rewriter("getItemRewriter"))?.type ?? ""));
    const given = items && [...walk(items.methods.find((one) => one.name === "<init>")?.node.body)].find((one) => one.k === "call" && one.n === "super");
    return !!it && !!given && (given.args as Node[]).some((one) => one.n!.replace("SHORT_", "") === it.n);
  }

  /** Whether a class has both ways of it, so that neither does anything */
  private doesNothing(type: string, name: string): boolean {
    const both = [...this.world.program.family(type)].map((of) => of.methods.filter((it) => it.name.startsWith(`${name}To`) && it.node.body)).find((it) => it.length > 0) ?? [];
    return both.length === 2 && both.every((it) => it.node.body.all.length === 0);
  }

  /** Whether it only tells the types their ids, which our tables have */
  private isOnlyTypes(method: Method): boolean {
    return (method.node.body.all as Node[]).every((it) => this.isType(it));
  }

  private isType(it: Node): boolean {
      if (it.k !== "do" || it.a.k !== "call") return false;
      if (it.a.n === "onMappingDataLoaded" || it.a.n === "initialize" || /^fill\d/.test(it.a.n!)) return true;
      return [...walk(it.a)].some((one) => one.k === "call" && /^(f|rawF)iller$/.test(one.n!));
  }

  write(): { root: string; problems: string[] } {
    const { world, step } = this;
    const { protocol } = step;
    const packets = this.attempt(() => this.packets()) ?? "static PACKETS: PacketSets = PacketSets { clientbound_from: &[], clientbound_to: &[], serverbound_from: &[], serverbound_to: &[] };";
    // Java makes its fields before it registers anything
    const constructed = this.constructors();
    // First what is registered, as it says a part of the rules
    const shared = this.shared();
    const register = this.own("registerPackets");
    let start = "";
    if (register) {
      const written = world.write(register, step, protocol.name);
      if (written.refused) this.problems.push(this.note(Object.assign(new Refused(written.refused.at, written.refused.shape), { of: written.refused.of }), protocol, written.statements));
      else start = `if let Err(error) = ${written.module}::${written.name}(registry) {\nregistry.refuse(&error.to_string());\n}`;
    } else {
      const it = this.attempt(() => {
        this.body.around.isRegistering = true;
        this.body.around.context = null;
        const { code } = this.body.expression({ k: "call", l: protocol.node.l, n: "registerPackets", sig: [], args: [], o: protocol.name, t: "void", of: { k: "id", l: protocol.node.l, n: "super", t: protocol.name } });
        this.body.around.context = "context";
        return code;
      });
      if (it) start = `let result = (|| -> Result<(), Error> {\n${it};\nOk(())\n})();\nif let Err(error) = result {\nregistry.refuse(&error.to_string());\n}`;
    }
    start += this.loaded();
    start += this.started();
    this.lost();
    if (constructed.length > 0) start = `let result = (|| -> Result<(), Error> {\n${constructed.join("\n")}\nOk(())\n})();\nif let Err(error) = result {\nregistry.refuse(&error.to_string());\n}\n${start}`;
    const rules = this.rules();
    this.unasked();
    if (this.transform) start = `registry.transform = Some(${this.transform});\n${start}`;
    const functions = world.configured.filter((it) => it.step === step && !it.refused && it.code !== "").map((it) => it.code);
    const refused = this.problems.map((it) => `registry.refuse(${string(it)});`);
    const root = [
      packets,
      `pub(crate) struct ${protocol.simple};`,
      `impl Protocol for ${protocol.simple} {
fn name(&self) -> &'static str {
${string(protocol.simple)}
}

fn packets(&self) -> &'static PacketSets {
&PACKETS
}
${rules === null ? "" : "\n#[allow(private_interfaces)]\nfn rewriters(&self) -> Option<Rules> {\nSome(RULES)\n}\n"}
#[allow(private_interfaces)]
fn register(&self, registry: &mut Registry) {
${[...refused, shared, start].filter((it) => it !== "").join("\n")}
}
}`,
      ...(rules === null ? [] : [rules]),
      ...functions,
    ].join("\n\n");
    return { root, problems: this.problems };
  }
}

export { HEADER };
