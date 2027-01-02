/**
 * Translates what stands inside of methods.
 *
 * The rule of all of it: what isn't known for sure is refused with its place, never guessed and never left out.
 */

import type { Step } from "./world.ts";
import { API, CONSTANTS, isUsed, type Call } from "./api.ts";
import { paren, snake, string, variable } from "./names.ts";
import { leaves } from "./prune.ts";
import { REGISTRATIONS } from "./registrations.ts";
import { type Class, erased, type Method, type Node, parts, type Program, simple, walk } from "./tree.ts";
import { element, entry, isArray, isFew, isList, isNumber, isSet, isText, type Kind, type Types, unboxed } from "./types.ts";

export class Refused extends Error {
  /** The class where it stands, if it isn't the one that is translated */
  of: Class | null = null;

  constructor(readonly at: Node, readonly shape: string) {
    super(shape);
  }
}

export const refuse = (at: Node, shape: string): never => {
  throw new Refused(at, shape);
};

/**
 * How an expression has its value: `own` for something new, `place` for a variable or a field of our own, `ref` and `mut` for a
 * reference. `symbol` has no value in Rust.
 */
export type Mode = "own" | "place" | "ref" | "mut" | "symbol";

export interface Value {
  code: string;
  /** Its type in Java */
  type: string;
  mode: Mode;
  /** Whether it is an `Option` */
  optional?: boolean;
  /** The variable that it is, if it is nothing else */
  of?: Variable;
  /** What a symbol is */
  symbol?: string;
  /** A number without a type yet */
  literal?: boolean;
  /** An array that all share, whose texts are only borrowed */
  static?: boolean;
  /** The code is the way to it, and each use goes it again */
  path?: boolean;
  /** The id of the entity that has it */
  entity?: string;
  /** A reference to something that exists only as long as its statement */
  temporary?: boolean;
  /** What the constants of a symbol are */
  fields?: Map<string, () => Value>;
  /** What a type of values is in Rust, for one that never changes */
  rust?: string;
  /** The lambda or the name of a method that a symbol `function` is */
  function?: Node;
  /** The same without `null`, for where it is needed at once */
  sure?: Value;
  /** What makes something that a symbol only stands for: a variable has to keep it, and a statement does nothing but that */
  /** Where something that is kept for a connection is, if that can be `null` */
  place?: string;
  made?: { code: string; keep: (name: string) => string };
}

export interface Variable {
  name: string;
  node: Node;
  uses: Node[];
  assigned: Node[];
  /** Whether what it holds is changed somewhere */
  mutated: boolean;
  /** Whether more is changed than which tags it has */
  isDeep?: boolean;
  /** Where something in it is changed by itself, not by what was taken from it */
  inside?: Set<Node>;
  /** Where it is changed, or something that was taken from it */
  changes?: Set<Node>;
  /** Whether `removeCustomTag` takes it out of its item somewhere. Java still has it then, with nothing but its marker. */
  isTakenOut?: boolean;
  /** How many lambdas and loops are around it */
  lambdas: number;
  loops: Node[];
  rust: string;
}

/** Where a `return` goes to */
interface Target {
  /** For handlers inside of others */
  label: string | null;
  used: boolean;
  type: string;
  optional: boolean;
  /** Returns nothing, although Java returns what it was given */
  inPlace: string | null;
  /** Returns a part of what it was given, see [World.partOf] */
  isPart?: boolean;
  /** Inside of a `try` that something comes after */
  isTried?: boolean;
}

/** What surrounds the code */
export interface Around {
  /** The class whose method this is */
  of: Class;
  /** How `this` is written if it is an object */
  self: Value | null;
  /** The step that this is written for, if it is for only one */
  step: Step | null;
  /** The class that `this` really has, which can be below `of` */
  dynamic: string;
  /** How the connection is written, `null` while a step is registered */
  context: string | null;
  /** Whether this tells a step what it does with packets */
  isRegistering?: boolean;
  target: Target;
}

/** What the rest of the generator knows and does */
export interface World {
  /** What the tracker of a step does before it adds an entity */
  beforeAdd(step: Step | null): string | null;
  /** Whether a method can give `null` */
  optionalResult(method: Method): boolean;
  /** The name of the pairs of a map of constants in the order in which Java gives them */
  inOrder(field: Node, at: Node): string;
  isEasyToCompare(of: Class): boolean;
  readonly program: Program;
  readonly types: Types;
  readsTags(rewriter: string, step: Step | null): boolean;
  isPutLater(of: Class): boolean;
  recipes(body: Body, node: Node): string;
  readonly keptTypes: Map<Step, { ids: string[]; of: string }>;
  /** The Rust function of a method, which is translated too. `null` if it has no source. */
  call(body: Body, node: Node, method: Method, receiver: Value | null, change?: boolean): Value;
  construct(body: Body, node: Node): Value;
  /** A static field, or one of a class of which there is only one */
  field(body: Body, node: Node, owner: string, name: string, receiver: Value | null): Value;
  /** What a type of a version is, like that of its items */
  versionType(node: Node, name: string, receiver: Value): Value;
  /** What handles a packet, as a function or a closure */
  handler(body: Body, node: Node, packet: Node | string): string;
  /** The function that is a handler, or the closure */
  handlerOf(body: Body, node: Node): string;
  /** Notes a statement that has no translation, and gives its place and why */
  refused(body: Body, node: Node, error: Refused): string;
  /** What a class does with the arguments of commands, as a constant */
  commands(body: Body, node: Node, of: string): string;
  /** What the constructors of a class of commands have registered */
  parsers(body: Body, node: Node, of: string): string;
  isOptional(of: Class, field: Node): boolean;
  /** Whether a step has another answer to `getNewBlockStateId` than its data */
  hasOwnStates(step: Step, of?: string): boolean;
  dispatch(node: Node, dynamic: string): Method | null;
  /** Something that a step is told while it registers its packets */
  /** Whether each connection has one from the beginning on */
  whenKept(value: Value, step: Step | null): string | null;
  isPutBy(type: string, holder: string, method: string): boolean;
  partOf(method: Method): number | null;
  mutatesDeeply(method: Method, parameter: number): boolean;
  /** Makes the type of a class, if there is none yet */
  struct(of: Class, at: Node): void;
  configure(body: Body, node: Node, kind: "filter" | "registry entry" | "entries" | "removed registry" | "tags" | "effect" | "removed effects" | "replacement" | "old enchantment" | "legacy enchantment" | "legacy hidden levels" | "legacy block entity" | "legacy sound" | "object replacement", key: string, code: (name: string) => string): Value;
  dynamic(value: Value, body: Body): string | null;
  /** Whether two components are written in the same way */
  isSameType(a: string, b: string): boolean;
  /** What a person has written for a part of the method that is translated */
  partByHand(body: Body, node: Node, part: string): string | null;
  hasPart(body: Body, part: string): boolean;
  fillsByHand(of: Class, node: Node): boolean;
  isByHand(step: Step | null, of: string): boolean;
  /** Whether a method tells its step something about registries, besides everything else that it does */
  configures(method: Method): boolean;
  /** Whether a step has data that change ids */
  hasData(step: Step): boolean;
  /** Whether there is a table with this name for how a version writes its things */
  hasVersion(name: string): boolean;
  life(of: Class): string;
  mutates(method: Method, parameter: number): boolean;
  hasNullItems(step: Step, direction: "client" | "server"): boolean;
  isOfStep(of: Class, step: Step): boolean;
  givesBack(node: Node): boolean;
  /** Whether a method gives a part of what it is given, which its translation has copied */
  losesChanges(node: Node): boolean;
  leavesNotes(tracker: string, note: string): boolean;
  localConstants(body: Body, variable: Node): Value | null;
  /** What a method that only makes a handler gives, and the place where it stands */
  givenHandler(body: Body, node: Node): [Body, Node];
  fieldHandler(body: Body, node: Node): string | null;
  transformer(body: Body, node: Node, read?: Node): string | null;
  transforms(body: Body, node: Node, count: number): { types: Value[]; type: string; call: (wrapper: string, value: string) => string } | null;
  /** The table of entities that a class uses, if there is only one */
  onlyEntities(of: Class): string | null;
  entityTable(step: Step | null): string | null;
  /** Which variable a name stands for, for a function that is written somewhere else than where its names are declared */
  readonly declared: WeakMap<Node, Node>;
  changesReceiver(method: Method): boolean;
}

/** Methods that change what they are called on */
/** Whether the method can end in it. What a lambda gives back isn't that. */
const canEnd = (node: Node): boolean => node.k === "return" || (node.k !== "lambda" && parts(node).some(canEnd));

const CHANGES = /^(put|add|set|remove|clear|insert|sort|computeIf|merge|replace|push|poll|pop|append|flip|retain|update|setValue|fill|increment|decrement|track|store|cancel)/;

/** Which of what they are given the entries of `API` change that are functions */
const CHANGED: Record<string, number[]> = {
  "ChatUtil.jsonToLegacy/1": [0],
  "EntityRewriter.handleEntityData/3": [1],
  "EntityRewriterBase.handleEntityData/3": [1],
  "ComponentRewriterBase.removeDataComponents/2": [0], "ParticleRewriter.rewriteParticle/2": [1], "BlockRewriter1_21_5.handleBlockEntity/2": [1], "BlockRewriter.handleBlockEntity/2": [1],
  "ComponentRewriter.processText/2": [1], "ComponentRewriterBase.processText/2": [1],
  "TagUtil.getNamespacedCompoundTag/2": [0], "TagUtil.getRegistryEntries/2": [0], "ComponentRewriterBase.processTag/2": [1], "ComponentRewriterBase.handleShowItem/3": [1, 2], "TagUtil.getNamespacedCompoundTagList/2": [0],
};

/** The method that a function of Java has */
export const APPLIES = /^(\w*(Function|Operator)\.apply\w*|\w*Predicate\.test|\w*Consumer\.accept|\w*Supplier\.get\w*)\/\d$/;

const COMPARES: Record<string, string> = { "==": "!=", "!=": "==", "<": ">=", ">=": "<", ">": "<=", "<=": ">" };

/** Whether two expressions are written in the same way */
/** `name != null` */
const isPresent = (it: Node, name: string) => it.k === "bin" && it.op === "!=" && it.a.k === "id" && it.a.n === name && it.b.k === "lit" && it.b.c === undefined;
const isSame = (a: Node, b: Node): boolean => a.k === b.k && a.n === b.n && a.c === b.c && a.op === b.op && parts(a).length === parts(b).length && parts(a).every((it, index) => isSame(it, parts(b)[index]!));

/** Whether a `continue` without a name goes on with a loop that stands in this */
const isOfInnerLoop = (it: Node, root: Node): boolean => parts(root).some((one) => (["for", "each", "while"].includes(one.k) && [...walk(one)].includes(it)) || isOfInnerLoop(it, one));

/** The assignment of `(it = something) != null` */
const isKept = (node: Node): Node | null => {
  const it = node.k === "bin" && node.op === "!=" && node.b.k === "lit" && node.b.c === undefined ? (node.a as Node) : null;
  return it?.k === "assign" && !it.op && it.a.k === "id" ? it : null;
};

/** A number, a text or a tag of one: nobody can see whether it is the same object */
const isConstant = (node: Node): boolean => (node.k === "lit" && node.c !== undefined) || node.c !== undefined ||
  (node.k === "new" && /^(Byte|Short|Int|Long|Float|Double)Tag$/.test(simple(node.o ?? "")) && (node.args as Node[]).every(isConstant)) || (node.k === "cast" && isConstant(node.a));

const isNull = (it: Node) => it.k === "lit" && it.c === undefined;

/** Whether a function is over when a block is */
const goesBack = (node: Node): boolean => {
  const last = (node.k === "block" || node.k === "case") && Array.isArray(node.all) ? (node.all as Node[]).at(-1) : null;
  return !!last && (last.k === "return" || last.k === "throw" || goesBack(last));
};

const statements = new WeakSet<Node>();
/** Whether nobody looks at what a call gives back */
export const asStatement = (node: Node) => void statements.add(node);
export const isStatement = (node: Node): boolean => statements.has(node);

/** An array of nothing but written texts, which is only looked at */
const literals = (code: string): string | undefined =>
  /^vec!\[(String::from\("[^"\\]*"\)(, )?)+\]$/.test(code) ? code.slice(4).replaceAll(/String::from\(("[^"]*")\)/g, "$1") : undefined;

export class Body {
  readonly variables = new Map<Node, Variable>();
  private readonly order = new Map<Node, number>();
  /** The ways of `if` and `switch` that lead to the use of a variable */
  private readonly ways = new Map<Node, [Node, number][]>();
  /** The place of the last thing in it */
  private readonly end = new Map<Node, number>();
  /** Blocks that nothing goes on after */
  private readonly leaving: { from: number; to: number }[] = [];
  private readonly blocks: Node[] = [];
  private readonly scopes: Map<Variable, Value>[] = [new Map()];
  private labels = 0;
  lambdas = 0;
  targets: Target[];

  constructor(readonly world: World, readonly around: Around) {
    this.targets = [around.target];
  }

  get program() {
    return this.world.program;
  }

  // Variables

  /** Finds out what each name stands for, before anything is translated */
  prepare(root: Node, parameters: Node[]): Variable[] {
    const scopes: Map<string, Variable>[] = [new Map()];
    let count = this.order.size + 1;
    let lambdas = 0;
    const loops: Node[] = [];
    const declare = (node: Node) => {
      const it: Variable = { name: node.n!, node, uses: [], assigned: [], mutated: false, lambdas, loops: [...loops], rust: variable(node.n!) };
      scopes.at(-1)!.set(node.n!, it);
      this.variables.set(node, it);
      return it;
    };
    /** The ways that are taken to a place, where only one of several is */
    let ways: [Node, number][] = [];
    const along = (of: Node, way: number, action: () => void) => {
      ways = [...ways, [of, way]];
      action();
      ways = ways.slice(0, -1);
    };
    const visit = (node: Node) => {
      this.order.set(node, count++);
      if (node.k === "return" && node.a) for (const it of walk(node.a)) this.returned.add(it);
      const isBlock = ["block", "for", "each", "lambda", "case", "catch", "try", "class", "method"].includes(node.k);
      if (isBlock) scopes.push(new Map());
      if (node.k === "lambda") {
        lambdas++;
        (node.params as Node[]).forEach(declare);
      }
      const isLoop = node.k === "for" || node.k === "each" || node.k === "while" || node.k === "repeat";
      if (isLoop && node.k !== "each") loops.push(node);
      if (node.k === "id" && node.s !== "field" && node.s !== "enum_constant") {
        const found = [...scopes].reverse().map((it) => it.get(node.n!)).find((it) => it);
        if (found) {
          found.uses.push(node);
          this.variables.set(node, found);
          this.world.declared.set(node, found.node);
          node.loops = [...loops];
          node.lambdas = lambdas;
          this.ways.set(node, ways);
        }
      }
      if (node.k === "each") {
        visit(node.in);
        // It is another one in each round
        loops.push(node);
        declare(node.var);
        visit(node.body);
      } else if (node.k === "if") {
        // A pattern is known after an `if` that leaves when it doesn't fit
        visit(node.if);
        along(node, 0, () => visit(node.then));
        if (node.else) along(node, 1, () => visit(node.else));
      } else if (node.k === "switch") {
        parts(node).forEach((part, index) => (part.k === "case" && part.body ? along(node, index, () => visit(part)) : visit(part)));
      } else {
        for (const part of parts(node)) if (node.k !== "lambda" || part.s !== "parameter") visit(part);
      }
      if (node.k === "var") declare(node);
      if (node.k === "call") this.calls.push(node);
      if (node.k === "is") this.tested.add(node.a);
      const looked = this.lookedUp(node);
      if (looked) this.lookups.set(looked.tag, looked);
      const kept = isKept(node);
      if (kept) this.kept.add(kept);
      // The same object with another type
      if (node.k === "call" && node.of?.k === "assign" && node.of.b.k === "call" && node.of.b.n === "getAsJsonObject") this.kept.add(node.of);
      for (const all of [node.all as Node[] | undefined]) all?.forEach((it, index) => it.k === "do" && this.places.set(it.a, [all, index]));
      if (node.k === "assign" || (node.k === "un" && /[+-]{2}/.test(node.op))) {
        if (node.a.k === "id" && !this.world.givesBack(node)) this.variables.get(node.a)?.assigned.push(node);
      }
      this.end.set(node, count);
      if (goesBack(node)) this.leaving.push({ from: this.order.get(node)!, to: count });
      if (isLoop) loops.pop();
      if (isBlock) scopes.pop();
      if (node.k === "lambda") lambdas--;
    };
    const given = parameters.map(declare);
    visit(root);
    this.findChanges(root);
    return given;
  }

  /** The variable that a chain of getters begins with */
  private root(node: Node | undefined): Variable | null {
    while (node) {
      if (node.k === "id") return this.variables.get(node) ?? null;
      // What the connection keeps is no part of the packet
      if (node.k === "call" && node.n === "user" && simple(node.o ?? "") === "PacketWrapper") return null;
      // The key and the value of an entry of a tag belong to it
      node = node.k === "call" || node.k === "sel" ? node.of : node.k === "cast" || node.k === "at" || node.k === "is" ? node.a : undefined;
    }
    return null;
  }

  /** Whether there is something in it that was taken from the variable with this name in Rust, which it still belongs to */
  isPartOf(node: Node, name: string): boolean {
    const seen = new Set<Variable>();
    const isPart = (it: Variable): boolean => {
      if (seen.has(it)) return false;
      seen.add(it);
      const value = this.lookup(it);
      if (value?.mode === "place" && !value.path) return false;
      return (this.sources.get(it) ?? []).some((one) => one.rust === name || isPart(one));
    };
    return [...walk(node)].some((it) => it.k === "id" && this.variables.has(it) && isPart(this.variables.get(it)!));
  }

  /** `getOrCreate(tag, "display")` */
  private isPart(node: Node): boolean {
    const method = node.k === "call" ? this.program.method(node.o ?? "", node.n!, node.sig ?? []) : null;
    return !!method && this.world.partOf(method) !== null;
  }

  /** Changes of a tag in a tag that nothing in it notices */
  private readonly direct = new Set<Node>();

  /** Whether one of both never happens where the other one does */
  private areApart(a: Node, b: Node): boolean {
    if (((a.loops ?? []) as Node[]).length > 0) return false;
    const ways = this.ways.get(a) ?? [];
    return (this.ways.get(b) ?? []).some(([one, way]) => ways.some((own) => own[0] === one && own[1] !== way));
  }

  /** All variables that a value can be a part of */
  private roots(node: Node | undefined): Variable[] {
    if (node?.k === "cond") return [...this.roots(node.a), ...this.roots(node.b)];
    if (node?.k === "call" && simple(node.o ?? "") === "TagUtil") return this.roots(node.args[0]);
    // `getOrCreate(tag, "display").getString("Name")`
    for (let it = node; it; it = it.k === "call" || it.k === "sel" ? it.of : undefined) {
      if (it.k === "cond") return this.roots(it);
      const method = it.k === "call" ? this.program.method(it.o ?? "", it.n!, it.sig ?? []) : null;
      const part = method ? this.world.partOf(method) : null;
      if (part !== null) return this.roots((it as Call).args[part]);
    }
    const it = this.root(node);
    return it ? [it] : [];
  }

  /** What each variable was taken from */
  private readonly sources = new Map<Variable, Variable[]>();

  /** Whether something looks at it, or at what it is a part of, after this place */
  private isSeenAfter(of: Variable, node: Node, seen = new Set<Variable>()): boolean {
    if (seen.has(of)) return false;
    seen.add(of);
    const place = this.order.get(node)!;
    const again = (node.loops as Node[] ?? []).filter((it) => !of.loops.includes(it));
    // The next round of a loop over the things in it looks at another one
    const end = this.endAfter(place);
    const isLater = of.uses.some((it) => (this.order.get(it)! > place && this.order.get(it)! < end) || again.some((loop) => it.loops.includes(loop)));
    return isLater || (this.sources.get(of) ?? []).some((it) => this.isSeenAfter(it, node, seen));
  }

  /** What stands behind a block that leaves the function doesn't come after what is in it */
  private endAfter(place: number): number {
    return Math.min(...this.leaving.filter((it) => it.from <= place && place < it.to).map((it) => it.to));
  }

  private findChanges(root: Node) {
    const from = this.sources;
    const change = (node: Node | undefined, isShallow = false) => {
      for (const it of this.roots(node)) {
        it.mutated = true;
        (it.changes ??= new Set()).add(this.rootNode(node!));
        if (isShallow) continue;
        it.isDeep = true;
        (it.inside ??= new Set()).add(this.rootNode(node!));
      }
    };
    const derive = (node: Node, source: Node | undefined) => {
      const it = this.variables.get(node);
      // What is taken out of something isn't in it anymore
      if (source?.k === "call" && /^remove(Unchecked)?$/.test(source.n!) && this.program.is(erased(source.of?.t ?? ""), "com.viaversion.nbt.tag.CompoundTag")) return void (it && this.removed.add(it));
      if (it) from.set(it, [...(from.get(it) ?? []), ...this.roots(source)]);
    };
    for (const it of this.variables.values()) if (simple(it.node.t ?? "") === "PacketWrapper") it.mutated = true;
    for (const node of walk(root)) {
      // Nobody sees what is changed by hand
      if (node.k === "block") for (const it of node.all as Node[]) {
        const own = this.componentByHand(it, node.all, true) ?? this.statementByHand(it, true);
        own?.all.flatMap((one) => [...walk(one)]).filter((one) => one.k === "id").forEach((one) => change(one));
      }
      if (node.k === "bin" && /^[!=]=$/.test(node.op) && (isNull(node.a) || isNull(node.b))) for (const it of [node.a, node.b]) this.compared.add(it);
      if (node.k === "call" && node.n === "removeCustomTag") (this.variables.get(node.args[1]!) ?? ({} as Variable)).isTakenOut = true;
      if (node.k === "assign" && node.a.k !== "id") change(node.a.k === "at" ? node.a.a : node.a.of);
      if (node.k === "assign" && node.a.k === "id") derive(node.a, node.b);
      if (node.k === "un" && node.a.k === "at" && /[+-]{2}/.test(node.op)) change(node.a.a);
      if (node.k === "var") derive(node, node.init);
      if (node.k === "is" && node.pattern) derive(node.pattern, node.a);
      if (node.k === "each") derive(node.var, node.in);
      if (node.k === "ref" && node.of?.k === "id" && node.of.s !== "class" && CHANGES.test(node.n!)) change(node.of);
      if (node.k !== "call" && node.k !== "new") continue;
      const method = node.k === "call" ? this.program.method(node.o ?? "", node.n!, node.sig ?? []) : null;
      const key = `${simple(node.o ?? "")}.${node.n}/${node.sig?.length}`;
      const api = API[key];
      if (node.k === "call" && node.of) {
        // Is read into a tag there
        if (key === "StructuredDataContainer.get/1" && simple(node.t!) === "CompoundTag") change(node.of);
        if (typeof api === "string" ? api.startsWith("*") : method && !api ? this.world.changesReceiver(method) : CHANGES.test(node.n!)) {
          const isDirect = simple(node.o ?? "") === "CompoundTag" && /^(put|remove|clear)/.test(node.n!);
          change(node.of, node.of.k === "id" && isDirect);
          if (isDirect && this.isPart(node.of)) this.direct.add(this.rootNode(node.of));
        }
        // An action for each part can change them
        if (/^(forEach|map|removeIf|replaceAll|entrySet|values|keySet|iterator)$/.test(node.n!)) for (const it of node.args) if (it.k === "lambda") {
          for (const parameter of it.params) derive(parameter, node.of);
        }
      }
      (node.args as Node[]).forEach((it, index) => {
        // Which function it is depends on who calls this
        if (APPLIES.test(key) || (index === 1 && /\.handleItemTo(Client|Server)\/2$/.test(key))) return change(it);
        if (typeof api === "string" ? new RegExp(`\\$${index + 1}m`).test(api) : api ? CHANGED[key]?.includes(index) : method ? this.world.mutates(method, index) || CHANGED[key]?.includes(index) : false) change(it, key === "StructuredItemRewriter.removeBackupTag/2" || (!!method && !api && it.k === "id" && !this.world.mutatesDeeply(method, index)));
      });
    }
    for (let again = true; again;) {
      again = false;
      for (const [it, above] of from) if (it.mutated) for (const one of above) {
        if (!one.mutated || !one.isDeep) again = one.mutated = one.isDeep = true;
        for (const node of it.changes ?? []) if (!one.changes?.has(node)) again = !!(one.changes ??= new Set()).add(node);
      }
    }
  }

  /** Whether nothing looks at the variable after this place */
  private isLast(of: Variable, node: Node): boolean {
    const ways = this.ways.get(node) ?? [];
    const isElsewhere = (it: Node) => (this.ways.get(it) ?? []).some(([one, way]) => ways.some((own) => own[0] === one && own[1] !== way));
    if (!of.uses.slice(of.uses.indexOf(node) + 1).every(isElsewhere) || !of.uses.includes(node) || (node.lambdas ?? 0) > of.lambdas) return false;
    return (node.loops as Node[]).length === of.loops.length;
  }

  /**
   * Whether `list = tag.getListTag(key, ...)` stands before `tag.put(key, list)` or `tag.remove(key)` with nothing else about the tag between
   * them: nobody sees the one in the tag again, so a copy is the same.
   */
  private isPutBack(at: Node): boolean {
    if (at.k !== "call" || !/^get(List|Compound)Tag$/.test(at.n!) || at.of?.k !== "id") return false;
    const [tag, key] = [this.variables.get(at.of), at.args[0] as Node];
    const variable = [...this.variables.values()].find((it) => it.node.init === at);
    if (!variable || !tag) return false;
    const next = tag.uses[tag.uses.indexOf(at.of) + 1];
    const call = next && [...this.order.keys()].find((it) => it.k === "call" && it.of === next);
    if (!call || !["put", "remove"].includes(call.n!) || !isSame(call.args[0]!, key)) return false;
    const ways = (it: Node) => (this.ways.get(it) ?? []).filter(([one]) => (this.ways.get(at.of!) ?? []).every(([other]) => one !== other)).length;
    if (ways(next!) > 0) {
      // Without the way that asks whether it is there at all
      const block = [...this.order.keys()].find((it) => it.k === "if" && isPresent(it.if, variable.node.n!) && [...walk(it.then)].includes(call));
      if (!block || ways(next!) > 1) return false;
    }
    return call.n === "remove" || (call.args[1]!.k === "id" && call.args[1]!.n === variable.node.n);
  }

  /** Whether a variable becomes a copy of itself before anything changes in it */
  private isCopiedFirst(at: Node): boolean {
    const variable = [...this.variables.values()].find((it) => it.node.init === at);
    const [copy, ...others] = variable?.assigned ?? [];
    if (!variable || !copy || others.length > 0 || copy.b?.k !== "call" || copy.b.n !== "copy" || this.variables.get(copy.b.of) !== variable) return false;
    const place = this.order.get(copy) ?? Infinity;
    return [...(variable.changes ?? [])].every((it) => it === copy || (this.order.get(it) ?? 0) >= place);
  }

  /** Whether nobody asks for a variable after this */
  isLastUse(node: Node): boolean {
    const of = this.variables.get(node);
    return !!of && this.isLast(of, node);
  }

  /** Whether nobody looks at what a variable got any more when the thing that it came from changes */
  private isGoneBefore(of: Variable, at: Node): boolean {
    const all = [...this.variables.values()];
    const variable = all.find((it) => it.node.init === at || it.assigned.some((one) => one.b === at));
    const loops = (this.rootNode(at).loops ?? []) as Node[];
    if (!variable || variable.mutated || !of.changes || variable.loops.length !== loops.length || variable.lambdas !== (this.rootNode(at).lambdas ?? 0)) return false;
    const taken = new Set([variable]);
    for (const it of taken) for (const one of all) if (one.node.init && it.uses.includes(this.rootNode(one.node.init))) taken.add(one);
    if ([...taken].some((it) => it.mutated || it.lambdas !== variable.lambdas)) return false;
    const last = Math.max(...[...taken].flatMap((it) => it.uses).map((it) => (it.loops.length > variable.loops.length || it.lambdas > variable.lambdas ? Infinity : (this.order.get(it) ?? Infinity))));
    const from = this.order.get(at) ?? 0;
    return [...of.changes].map((it) => this.order.get(it) ?? from + 1).every((it) => it <= from || it > last);
  }

  /**
   * Whether `tag.getListTag("A")` stays as it is, because only what the tag has under other names changes inside after it. The tag itself can
   * get and lose things.
   */
  private isBesideChanges(of: Variable, at: Node): boolean {
    const all = [...this.variables.values()];
    const calls = [...this.order.keys()].filter((it) => it.k === "call" && it.of) as Call[];
    /** What is done with a variable, from the inside: `item.tag().getListTag("A").add(...)` */
    const chain = (of: Node) => {
      const chain: Call[] = [];
      for (let next = calls.find((it) => it.of === of); next; next = calls.find((it) => it.of === chain.at(-1))) chain.push(next);
      return chain;
    };
    const keyOf = (root: Node, isWhole: boolean): string | null | undefined => {
      for (const it of chain(root)) {
        if (/^get\w*Tag$/.test(it.n!)) return it.args[0]?.c as string | undefined;
        if (!isWhole && /^(put|remove|clear|set)/.test(it.n!)) return null;
        if (it.args.length > 0) return undefined;
      }
      return undefined;
    };
    const variable = all.find((it) => it.node.init === at);
    const root = this.rootNode(at);
    const own = keyOf(root, true);
    if (typeof own !== "string" || !variable || variable.mutated || !of.changes || ((root.loops ?? []) as Node[]).length !== of.loops.length) return false;
    const from = this.order.get(root) ?? 0;
    return [...of.changes].filter((it) => (this.order.get(it) ?? Infinity) > from).every((it) => {
      let changed = this.variables.get(it);
      let node = it;
      // What was taken out of it into a variable, perhaps through others
      for (let i = 0; changed && changed !== of && i < 8; i++) {
        const loop = calls.length > 0 ? [...this.order.keys()].find((one) => one.k === "each" && one.var === changed!.node) : undefined;
        const init: Node | undefined = changed.node.init ?? loop?.in;
        if (!init) return false;
        node = this.rootNode(init);
        changed = this.variables.get(node);
      }
      if (changed !== of) return false;
      const key = keyOf(node, node !== it);
      return key !== undefined && key !== own;
    });
  }

  /** Whether something in what is taken from a variable is another one later. What a tag has can come and go without that. */
  private changesInside(of: Variable, at: Node): boolean {
    if (this.isPutBack(at) || this.isCopiedFirst(at) || this.isGoneBefore(of, at) || this.isBesideChanges(of, at)) return false;
    // Nobody changes the bits that are in a packet, and what comes after them in it are other values
    if (at.k === "call" && /^passthrough/.test(at.n!) && simple(at.t!) === "BitSet" && [...this.variables.values()].some((it) => it.node.init === at && !it.mutated)) return false;
    return (at.k === "id" || !!of.isDeep) && this.changesAfter(of, this.rootNode(at));
  }

  private readonly compared = new Set<Node>();

  /** What stands in a `return` */
  private readonly returned = new Set<Node>();

  /** Whether somebody compares it with `null` */
  private isAsked(of: Variable): boolean {
    return of.uses.some((it) => this.compared.has(it));
  }

  private mayGiveNull(node: Node): boolean {
    const method = node.nullable ? null : this.program.method(node.o ?? "", node.n!, node.sig ?? []);
    return !!node.nullable || (!!method && this.world.optionalResult(method));
  }

  /** Whether a place compares a variable with `null` */
  private isCompared(node: Node): boolean {
    return this.compared.has(node);
  }

  private changesAfter(of: Variable, node: Node): boolean {
    if (!of.mutated || this.isLast(of, node)) return false;
    // Nothing comes after a `return`
    if (this.returned.has(node) && (node.lambdas ?? 0) === of.lambdas) return false;
    // In the next round of a loop comes all of it again
    const loop = (node.loops as Node[] ?? []).find((it) => !of.loops.includes(it));
    const place = this.order.get(node);
    if ((node.lambdas ?? 0) > of.lambdas || place === undefined || !of.changes) return true;
    const [from, end] = [loop ? (this.order.get(loop) ?? 0) : place, this.endAfter(place)];
    return [...of.changes].map((it) => this.order.get(it) ?? place + 1).some((it) => it > from && it < end);
  }

  private bind(of: Variable, value: Value) {
    this.scopes.at(-1)!.set(of, value);
  }

  private lookup(of: Variable): Value | undefined {
    for (let i = this.scopes.length - 1; i >= 0; i--) {
      const it = this.scopes[i]!.get(of);
      if (it) return it;
    }
    return undefined;
  }

  within<T>(action: () => T): T {
    this.scopes.push(new Map());
    try {
      return action();
    } finally {
      this.scopes.pop();
    }
  }

  /** Lets a parameter be known */
  parameter(of: Variable, value: Value) {
    this.bind(of, { ...value, of });
  }

  // Values

  kind(type: string, at: Node): Kind {
    return this.types(type, at).kind;
  }

  types(type: string, at: Node, isAsked = false) {
    return this.world.types.of(type) ?? (isAsked ? { kind: "object" as const, rust: "" } : null) ?? refuse(at, `the type ${simple(type)}`);
  }

  /** `&str` */
  text(value: Value, at: Node): string {
    const it = value.optional ? this.present(value, at, false) : value;
    if (!isText(it.type)) return refuse(at, `text of ${simple(it.type)}`);
    return it.mode === "ref" ? it.code : `&*${paren(it.code)}`;
  }

  /** `Option<&str>` */
  optionalText(value: Value): string {
    if (!value.optional) return `Some(${value.mode === "ref" ? value.code : `&*${paren(value.code)}`})`;
    return value.mode === "ref" ? value.code : `${paren(value.code)}.as_deref()`;
  }

  /** The value of something that must not be null here, or an error where Java has one too */
  present(value: Value, at: Node, change: boolean): Value {
    if (!value.optional) return value;
    if (value.sure) return value.sure;
    const { of: _, ...rest } = value;
    // The connection has it, and looks for it in its place
    if (value.symbol === "stored") return { ...rest, optional: false };
    const kind = value.symbol === undefined ? this.kind(value.type, at) : "symbol";
    const missing = ".ok_or(NULL)?";
    if (kind === "copy" || value.mode === "own" || value.mode === "ref") return { ...rest, optional: false, code: `${paren(value.code)}${missing}` };
    if (value.path) return { ...rest, optional: false, code: `${paren(value.code)}${missing}` };
    if (value.mode === "mut") return { ...rest, optional: false, code: `${paren(value.code)}.as_deref_mut()${missing}` };
    return { ...rest, optional: false, mode: change ? "mut" : "ref", code: `${paren(value.code)}.as_${kind === "text" ? "deref" : change ? "mut" : "ref"}()${missing}` };
  }

  /** The value itself */
  owned(value: Value, at: Node, type = value.type): string {
    if (value.symbol !== undefined && value.mode === "symbol") return refuse(at, `${value.symbol} as a value`);
    if (value.optional) value = this.present(value, at, false);
    const kind = this.kind(value.type, at);
    let code: string;
    if (value.mode === "own") code = isText(value.type) && value.literal ? `String::from(${value.code})` : value.code.replace(/\.to_utf8\(\)$/, ".to_utf8().into_owned()");
    else if (kind === "copy") code = value.mode === "ref" || value.mode === "mut" ? `*${paren(value.code)}` : value.code;
    else if (value.of && value.mode === "place" && this.isLast(value.of, at)) code = isText(value.type) ? `String::from(${value.code})` : value.code;
    else if (kind === "text") code = value.mode === "ref" ? `String::from(${value.code})` : `${paren(value.code)}.to_string()`;
    else {
      const root = this.root(at);
      if (kind === "object" && root && this.changesInside(root, at) && !(value.entity && this.world.leavesNotes(root.node.t!, value.type))) return refuse(at, "an object that two places have and change");
      // A parameter is a slice
      code = `${paren(value.code)}.${value.mode === "ref" && this.types(value.type, at).rust.startsWith("Vec<") ? "to_vec" : "clone"}()`;
    }
    return this.convert(code, value.type, type, at);
  }

  /** For a function that changes what it is given and gives it back */
  taken(node: Node, type: string, optional: boolean): string {
    const value = this.expression(node, true);
    const root = this.root(node);
    if (value.mode !== "own" && root && this.isSeenAfter(root, this.rootNode(node))) return refuse(node, "an object that a function changes and gives back while it is used");
    return optional ? this.optionalOwned(value, node, type) : this.owned(value, node, type);
  }

  /** Whether a method gives back what a parameter is */
  isReturned(of: Variable, root: Node): boolean {
    const names = new Set([of]);
    for (const it of walk(root)) if (it.k === "is" && it.pattern && it.a.k === "id" && names.has(this.variables.get(it.a)!)) names.add(this.variables.get(it.pattern)!);
    const gives = (it: Node | undefined): boolean => !!it && (it.k === "id" ? names.has(this.variables.get(it)!) : it.k === "cast" ? gives(it.a) : it.k === "cond" && (gives(it.a) || gives(it.b)));
    return [...walk(root)].some((it) => it.k === "return" && gives(it.a));
  }

  /** What a stream leaves, as a list */
  stream(node: Node): Value {
    const steps: Node[] = [];
    let from = node.of as Node;
    for (; from.k === "call" && (from.n === "map" || from.n === "filter"); from = from.of) steps.unshift(from);
    if (from.k !== "call" || from.n !== "stream" || !from.of || steps.length === 0) return refuse(node, "a stream of this kind");
    const lambdas = steps.map((it) => it.args[0] as Node);
    for (const it of lambdas) if (it.k === "lambda" && (it.params as Node[]).some((one) => !this.variables.has(one))) this.prepare(it, []);
    const [first] = lambdas;
    if (first!.k !== "lambda" || lambdas.some((it) => it.k === "lambda" && it.body.k === "block")) return refuse(node, "a stream of this kind");
    let type = element(from.of.t!);
    const make = () => {
      let value: Value | null = null;
      const lines: string[] = [];
      steps.forEach((it, index) => {
        const lambda = lambdas[index]!;
        if (value && lambda.k === "lambda") this.parameter(this.variables.get(lambda.params[0])!, value);
        if (it.n === "filter") return void lines.push(`if !(${this.truth(lambda.k === "lambda" ? lambda.body : refuse(it, "a filter that isn't written here"))}) {\ncontinue;\n}`);
        const made: Value = this.expression(lambda.k === "lambda" ? lambda.body : (this.named(lambda, [value!]) as Node));
        type = unboxed(made.type);
        lines.push(`let it${index} = ${this.owned(made, it, type)};`);
        value = { code: `it${index}`, type, mode: "place" };
      });
      return `${lines.join("\n")}\nall.push(${value === null ? refuse(node, "a stream of this kind") : (value as Value).code});`;
    };
    const loop = this.each({ k: "each", l: node.l, var: first!.params[0], in: from.of, body: { k: "block", l: node.l, all: [{ k: "made", l: node.l, make }] } });
    return { code: `{\nlet mut all = Vec::new();\n${loop}\nall\n}`, type: `java.util.List<${type}>`, mode: "own" };
  }

  /** `function.apply(value)`, or whatever its only method is called */
  apply(node: Node): Value {
    const it = this.functionOf(node.of);
    if (it.k === "ref") {
      const method = this.program.method(it.o ?? "", it.n!, it.sig ?? []) ?? refuse(node, `${simple(it.o ?? "?")}.${it.n} as a function`);
      const isBound = method.node.static || (it.of && it.of.s !== "class" && it.of.k !== "type");
      const [first, ...rest] = node.args as Node[];
      const call: Node = { ...it, k: "call", l: node.l, t: method.node.t!, sig: method.sig, static: method.node.static, args: isBound ? node.args : rest, ...(isBound ? {} : { of: first }) };
      return this.expression(call);
    }
    const parameters = it.params as Node[];
    if (parameters.some((one) => !this.variables.has(one))) this.prepare(it, []);
    const result = node.t!;
    if (result === "void") return this.within(() => {
      const given = parameters.map((one, index) => {
        const [variable, argument, type] = [this.variables.get(one)!, node.args[index] as Node, one.t!];
        const code = this.outside(() => this.argument(argument, type, false, variable.mutated));
        this.parameter(variable, { code: variable.rust, type, mode: this.kind(type, one) === "copy" ? "place" : variable.mutated ? "mut" : "ref" });
        return `let ${variable.rust} = ${code};`;
      });
      if ([...walk(it.body)].some((one) => one.k === "return")) return refuse(node, "a function that ends before its end");
      return { code: `{\n${given.join("\n")}\n${it.body.k === "block" ? this.statements(it.body.all) : this.action(it.body)}\n}`, type: "void", mode: "own" };
    });
    return this.within(() => {
      const given = parameters.map((one, index) => {
        const argument = node.args[index] as Node;
        const type = one.t!;
        this.parameter(this.variables.get(one)!, { code: this.variables.get(one)!.rust, type, mode: "place" });
        return `let ${this.variables.get(one)!.mutated ? "mut " : ""}${this.variables.get(one)!.rust} = ${this.owned(this.outside(() => this.expression(argument)), argument, type)};`;
      });
      if (it.body.k !== "block") {
        const value = this.expression(it.body);
        const optional = value.type === "null" || !!value.optional;
        return { code: `{\n${given.join("\n")}\n${optional ? this.optionalOwned(value, it.body, result) : this.owned(value, it.body, result)}\n}`, type: result, mode: "own", optional };
      }
      const optional = [...walk(it.body)].some((one) => one.k === "return" && one.a?.k === "lit" && one.a.c === undefined);
      const target: Target = { label: null, used: false, type: result, optional, inPlace: null };
      this.targets.push(target);
      try {
        const rust = this.types(result, node).rust;
        const code = this.statements(it.body.all);
        return { code: `(|| -> Result<${optional ? `Option<${rust}>` : rust}, Error> {\n${given.join("\n")}\n${code}\n})()?`, type: result, mode: "own", optional };
      } finally {
        this.targets.pop();
      }
    });
  }

  /** Translates something that stands outside of the innermost scope */
  private outside<T>(action: () => T): T {
    const scope = this.scopes.pop()!;
    try {
      return action();
    } finally {
      this.scopes.push(scope);
    }
  }

  /** The lambda or the method that stands somewhere, perhaps with a name */
  functionOf(node: Node): Node {
    const value = this.expression(node);
    return value.function ?? refuse(node, "a function that isn't known");
  }

  private rootNode(node: Node): Node {
    while (node.k !== "id") {
      const next = node.k === "call" || node.k === "sel" ? node.of : node.a;
      if (!next) break;
      node = next;
    }
    return node;
  }

  /** `Option` of the value itself */
  optionalOwned(value: Value, at: Node, type: string): string {
    if (value.type === "null") return "None";
    if (!value.optional) return `Some(${this.owned(value, at, type)})`;
    const kind = this.kind(value.type, at);
    if (value.mode === "own") {
      if (isText(value.type)) return `${paren(value.code)}.map(String::from)`;
      const mapped = this.convert("it", value.type, type, at);
      return mapped === "it" ? value.code : `${paren(value.code)}.map(|it| ${mapped})`;
    }
    if (kind === "copy") return value.mode === "place" ? value.code : `${paren(value.code)}.copied()`;
    if (value.of && value.mode === "place" && this.isLast(value.of, at)) return isText(value.type) ? `${value.code}.map(String::from)` : value.code;
    if (kind === "text") return value.mode === "ref" ? `${paren(value.code)}.map(String::from)` : `${paren(value.code)}.as_deref().map(String::from)`;
    const root = this.root(at);
    if (kind === "object" && root && this.changesInside(root, at) && !(value.entity && this.world.leavesNotes(root.node.t!, value.type))) return refuse(at, "an object that two places have and change");
    return value.mode === "place" ? `${paren(value.code)}.clone()` : `${paren(value.code)}.map(|it| ${this.convert("it.clone()", value.type, type, at)})`;
  }

  /** From one type of Java to another one that it fits into */
  convert(code: string, from: string, to: string, at: Node): string {
    [from, to] = [unboxed(from), unboxed(to)];
    if (from === to || to === "java.lang.Object" || from === "null") return code;
    if (isNumber(from) && isNumber(to)) return this.number(code, from, to);
    const tag = /^com\.viaversion\.nbt\.tag\.(\w*)Tag/.exec(from)?.[1];
    if (tag !== undefined && /\.(Number)?Tag$/.test(erased(to))) return tag === "" || tag === "Number" ? code : `Tag::${tag}(${code})`;
    const [a, b] = [this.types(from, at), this.types(to, at)];
    if (a.rust !== b.rust && ![a, b].some((it) => /\b[TVXY]\b/.test(it.rust))) return refuse(at, `${simple(from)} as ${simple(to)} (${a.rust} and ${b.rust})`);
    return code;
  }

  number(code: string, from: string, to: string): string {
    if (from === to) return code;
    if (/^-?[\d_]+$/.test(code)) return to === "float" || to === "double" ? `${code}.0` : code;
    // Java goes through an int
    if ((from === "float" || from === "double") && (to === "byte" || to === "short" || to === "char")) return `(${paren(code)} as i32) as ${this.world.types.of(to)!.rust}`;
    if (from === "char" && to === "short") return `${paren(code)} as i16`;
    return `${paren(code)} as ${this.world.types.of(to)!.rust}`;
  }

  /** A shared reference */
  shared(value: Value, at: Node): string {
    if (value.symbol !== undefined && value.mode === "symbol") return refuse(at, `${value.symbol} as a value`);
    const kind = this.kind(value.type, at);
    if (kind === "text") return this.text(value, at);
    const it = this.present(value, at, false);
    if (it.mode === "ref") return it.code;
    return it.mode === "mut" ? `&*${paren(it.code)}` : `&${paren(it.code)}`;
  }

  changeable(value: Value, at: Node): string {
    if (value.symbol !== undefined && value.mode === "symbol") return refuse(at, `${value.symbol} as a value`);
    const it = this.present(value, at, true);
    if (it.mode === "ref") return refuse(at, "a change of something that is only looked at");
    if (it.mode !== "mut") return `&mut ${paren(it.code)}`;
    return it.of ? `&mut *${it.code}` : it.code;
  }

  /** As a function in Rust wants to have it */
  argument(node: Node, type: string, optional: boolean, change: boolean): string {
    const value = this.expression(node, change);
    const kind = this.kind(type, node);
    if (!optional) return kind === "copy" ? this.owned(value, node, type) : change ? this.changeable(value, node) : this.sharedAs(value, node, type);
    if (value.type === "null") return "None";
    if (kind === "copy") return this.optionalOwned(value, node, type);
    if (kind === "text") return this.optionalText(value);
    if (!value.optional) return `Some(${change ? this.changeable(value, node) : this.sharedAs(value, node, type)})`;
    if (value.mode === "ref" && !change) return value.code;
    if (value.mode === "mut") return change ? `${value.code}.as_deref_mut()` : `${value.code}.as_deref()`;
    return `${paren(value.code)}.as_${change ? "mut" : "ref"}()`;
  }

  private sharedAs(value: Value, node: Node, type: string): string {
    const [a, b] = [this.types(value.type, node).rust, this.types(type, node).rust];
    return a === b || type === "java.lang.Object" ? this.shared(value, node) : `&${paren(this.owned(value, node, type))}`;
  }

  // Expressions

  /** A number or something like it */
  copy(node: Node, type = node.t!): string {
    return this.owned(this.expression(node), node, type);
  }

  expression(node: Node, change = false): Value {
    const size = this.sizes.get(node);
    if (size) return this.expression(size);
    switch (node.k) {
      case "lit": return this.literal(node);
      case "id": return this.name(node, change);
      case "sel": return this.select(node, change);
      case "call": return this.call(node, change);
      case "new": return this.construct(node);
      case "bin": return this.binary(node);
      case "un": return this.unary(node);
      case "cond": return this.conditional(node, change);
      case "cast": return this.cast(node, change);
      case "at": return this.at(node, change);
      case "array": return this.array(node);
      case "is": return { code: `(if ${this.within(() => this.condition(node))} { true } else { false })`, type: "boolean", mode: "own" };
      case "choose": return this.choose(node);
      case "given": return node.value as Value;
      case "assign": {
        if (this.kept.has(node) && node.b.n === "getAsJsonObject") {
          const value = this.expression(node.b);
          this.bind(this.variables.get(node.a)!, value);
          return value;
        }
        if (node.op || this.kind(node.a.t!, node) !== "copy") return refuse(node, "an assignment as a value");
        const code = this.assignment(node);
        return { code: `{ ${code} ${this.copy(node.a)} }`, type: node.a.t!, mode: "own" };
      }
      case "lambda": case "ref": return { code: "", type: node.t ?? "", mode: "symbol", symbol: "function", function: node };
      default: return refuse(node, `the expression ${node.k}`);
    }
  }

  private literal(node: Node): Value {
    if (node.c === undefined) return { code: "None", type: "null", mode: "own", optional: true };
    return this.constant(node.c, node.t!);
  }

  constant(value: string | number | boolean, type: string): Value {
    type = unboxed(type);
    if (isText(type)) return { code: string(String(value)), type, mode: "ref", literal: true };
    let code = String(value);
    if (type === "float" || type === "double") {
      const rust = type === "float" ? "f32" : "f64";
      if (/Infinity|NaN/.test(code)) code = `${rust}::${code.startsWith("-") ? "NEG_INFINITY" : code === "NaN" ? "NAN" : "INFINITY"}`;
      else if (code === "3.141592653589793") code = "core::f64::consts::PI";
      else code = `${/[.E]/.test(code) ? code.replace("E", "e") : `${code}.0`}_${rust}`;
    } else if (type === "long") code = `${code}_i64`;
    else if (type !== "boolean") return { code, type, mode: "own", literal: true };
    return { code, type, mode: "own" };
  }

  private name(node: Node, change: boolean): Value {
    if (node.c !== undefined) return this.constant(node.c, node.t!);
    const of = this.variables.get(node);
    const known = of && this.lookup(of);
    if (known) return known;
    // A function knows the variables that are around it. Those that are always the same can be made there again.
    const outer = this.world.declared.get(node);
    if (outer?.k === "var" && outer.init && isConstant(outer.init) && !of?.assigned.length) return this.expression(outer.init);
    const constants = outer?.k === "var" && !of?.assigned.length ? this.world.localConstants(this, outer) : null;
    if (constants) return constants;
    if (of) return refuse(node, `the variable ${of.name} from outside`);
    if (node.n === "this") return this.self(node);
    if (node.s === "field" || node.s === "enum_constant") return this.fieldOf(node, node.static ? null : this.self(node), change);
    return refuse(node, `the name ${node.n}`);
  }

  /** Whether a variable or what it stands for changes */
  isMutated(node: Node): boolean {
    return !!this.variables.get(node)?.mutated;
  }

  self(node: Node): Value {
    return this.around.self ?? { code: "", type: node.n === "this" ? node.t! : this.around.of.name, mode: "symbol", symbol: "this" };
  }

  private select(node: Node, change: boolean): Value {
    if (node.c !== undefined) return this.constant(node.c, node.t!);
    if (node.n === "class") return { code: "", type: node.t!, mode: "symbol", symbol: `class ${node.of.o ?? node.of.t}` };
    if (node.n === "length" && node.of.t && isArray(node.of.t)) {
      const of = this.present(this.expression(node.of), node, false);
      return { code: `${literals(of.code) ?? paren(of.code)}.len() as i32`, type: "int", mode: "own" };
    }
    if (node.n === "this" && this.program.is(node.t!, "com.viaversion.viaversion.api.protocol.Protocol")) return { code: "", type: node.t!, mode: "symbol", symbol: "this" };
    if (node.s !== "field" && node.s !== "enum_constant") return refuse(node, `the name ${node.n}`);
    const isStatic = node.static || node.s === "enum_constant";
    return this.fieldOf(node, isStatic ? null : this.expression(node.of, change), change);
  }

  private fieldOf(node: Node, receiver: Value | null, change: boolean): Value {
    const known = CONSTANTS[simple(node.o!)]?.(node.n!, this, node);
    if (known) return known;
    if (receiver && receiver.mode !== "symbol") receiver = this.present(receiver, node, change);
    return this.world.field(this, node, node.o!, node.n!, receiver);
  }

  /** The type of a sum or a comparison */
  private promoted(a: string, b: string): string {
    const types = [unboxed(a), unboxed(b)];
    return ["double", "float", "long"].find((it) => types.includes(it)) ?? "int";
  }

  private binary(node: Node): Value {
    const { op, a, b } = node as Node & { op: string; a: Node; b: Node };
    const own = (code: string, type: string): Value => ({ code, type, mode: "own" });
    if (node.c !== undefined) return this.constant(node.c, node.t!);
    if (op === "&&" || op === "||") return own(this.truth(node), "boolean");
    if (op === "+" && isText(node.t)) return this.concatenation(node);
    if (op === "==" || op === "!=") return own(this.equal(node), "boolean");
    if (unboxed(a.t!) === "boolean") return own(`${paren(this.copy(a))} ${op} ${paren(this.copy(b))}`, "boolean");
    const isComparison = op in COMPARES;
    const isShift = op === "<<" || op === ">>" || op === ">>>";
    const type = isShift ? this.promoted(a.t!, "int") : this.promoted(a.t!, b.t!);
    let left = this.copy(a, type);
    const right = this.copy(b, isShift ? "int" : type);
    if (isComparison) return own(`${paren(left)} ${op} ${paren(right)}`, "boolean");
    const rust = this.world.types.of(type)!.rust;
    if (type === "float" || type === "double") return own(`${paren(left)} ${op} ${paren(right)}`, type);
    // A number alone has no methods
    if (/^-?[\d_]+$/.test(left)) left = left.startsWith("-") ? `(${left}_${rust})` : `${left}_${rust}`;
    if (isShift) {
      const amount = /^\d+$/.test(right) && Number(right) < (type === "long" ? 64 : 32) ? right : null;
      if (op === ">>>") {
        const [unsigned] = [type === "long" ? "u64" : "u32"];
        return own(`(${paren(left)} as ${unsigned}).wrapping_shr(${amount ?? `${paren(right)} as u32`}) as ${rust}`, type);
      }
      return own(amount ? `${paren(left)} ${op} ${amount}` : `${paren(left)}.wrapping_${op === "<<" ? "shl" : "shr"}(${paren(right)} as u32)`, type);
    }
    const wrapping: Record<string, string> = { "+": "wrapping_add", "-": "wrapping_sub", "*": "wrapping_mul", "/": "wrapping_div", "%": "wrapping_rem" };
    if (wrapping[op]) {
      if ((op === "/" || op === "%") && !/^[1-9][\d_]*$/.test(right)) return own(`java::divisor(${right})?`.replace(/^/, `${paren(left)}.${wrapping[op]}(`) + ")", type);
      return own(`${paren(left)}.${wrapping[op]}(${right})`, type);
    }
    return own(`${paren(left)} ${op} ${paren(right)}`, type);
  }

  private concatenation(node: Node): Value {
    let format = "";
    const given: string[] = [];
    const add = (it: Node) => {
      if (it.c !== undefined && isText(it.t)) format += String(it.c).replace(/[{}]/g, "$&$&");
      else if (it.k === "bin" && it.op === "+" && isText(it.t)) {
        add(it.a);
        add(it.b);
      } else {
        const type = unboxed(it.t!);
        if (it.c !== undefined && (type === "int" || type === "long" || type === "char")) format += type === "char" ? String.fromCharCode(Number(it.c)) : String(it.c);
        else {
          format += "{}";
          if (isText(type)) given.push(this.text(this.expression(it), it));
          else if (["int", "long", "short", "byte", "boolean"].includes(type)) given.push(this.copy(it));
          else if (type === "char") given.push(`java::character(${this.copy(it)})`);
          else if (type === "java.util.UUID") given.push(`java::uuid(${this.copy(it)})`);
          else if (it.k === "call" && it.n === "getValue" && it.o === "com.viaversion.nbt.tag.Tag") given.push(`java::value_text(${this.shared(this.expression(it.of), it.of)})?`);
          else refuse(it, `text of ${simple(type)}`);
        }
      }
    };
    add(node);
    const escaped = string(format);
    return { code: given.length ? `format!(${escaped}, ${given.join(", ")})` : `String::from(${escaped})`, type: "java.lang.String", mode: "own" };
  }

  private equal(node: Node): string {
    const { op, a, b } = node as Node & { op: string; a: Node; b: Node };
    if (isNull(b) || isNull(a)) {
      const known = this.decided(node);
      if (known !== null) return String(known);
      const it = isNull(b) ? a : b;
      // `data.getValue() == null`, where the type isn't said yet
      if (it.k === "call" && it.of && /\.EntityData$/.test(it.o ?? "") && /^(value|getValue)$/.test(it.n!) && it.t === "java.lang.Object") {
        // Since 1.20.5 an item that isn't there is an object too
        if (!(Number(/1_(\d+)/.exec(this.around.step?.name ?? "")?.[1]) < 20)) return refuse(node, "whether data of an entity are null");
        return `${op === "==" ? "" : "!"}java::is_null(&${paren(this.expression(it.of).code)}.value)`;
      }
      // What a variable already holds can't be asked for again while it can change
      const holder = it.k === "call" && it.of?.k === "id" && it.args.length === 0 ? [...new Set(this.variables.values())].find((one) => one.mutated && one.assigned.length === 0 && one.node.init?.k === "call" &&
        one.node.init.n === it.n && one.node.init.of?.k === "id" && this.variables.get(one.node.init.of) === this.variables.get(it.of) && this.lookup(one)?.mode === "mut") : undefined;
      const value = holder ? this.lookup(holder)! : this.expression(it);
      if (value.symbol === "tracked") {
        const [context, id] = value.code.split("|");
        return `${context}.entity(${id}).is_${op === "==" ? "none" : "some"}()`;
      }
      const kept = value.symbol === "stored" && !value.place ? this.world.whenKept(value, this.around.step) : null;
      if (kept !== null) return op !== "==" ? kept : kept === "true" ? "false" : `!${kept}`;
      if (value.symbol === "stored") return value.place ? `${value.place}.is_${op === "==" ? "none" : "some"}()` : refuse(node, "whether something that is kept is there");
      if (value.symbol !== undefined && !value.optional) return refuse(node, `whether ${value.symbol} is null`);
      if (!value.optional) return op === "==" ? "false" : "true";
      // The one that is handled is among them too
      const others = /^(.*)\.others\.at\((.*), \1\.extra\)\?$/.exec(value.code);
      if (others) return `${op === "==" ? "!" : ""}${others[1]}.has_at(${others[2]})?`;
      return `${paren(value.code)}.is_${op === "==" ? "none" : "some"}()`;
    }
    const [from, to] = [unboxed(a.t!), unboxed(b.t!)];
    if (isNumber(from) && isNumber(to)) {
      if (from === "boolean") return `${paren(this.copy(a))} ${op} ${paren(this.copy(b))}`;
      const type = this.promoted(from, to);
      return `${paren(this.copy(a, type))} ${op} ${paren(this.copy(b, type))}`;
    }
    const [left, right] = [this.expression(a), this.expression(b)];
    if (left.symbol !== undefined || right.symbol !== undefined) return refuse(node, `whether ${left.symbol ?? "it"} is ${right.symbol ?? "it"}`);
    if (this.kind(from, a) !== "copy") return refuse(node, `the identity of ${simple(from)}`);
    // Each version has types of its own, which are never those of another one, also when they have the same name
    const table = this.world.entityTable(this.around.step);
    const [constant, other] = left.code.startsWith("entity_type!(") ? [left.code, right.code] : [right.code, left.code];
    const its = /^entity_type!\((\w+), /.exec(constant)?.[1];
    if (table && its && its !== table && !other.startsWith("entity_type!(")) {
      if (process.env.WARN) console.error(`${this.around.of.simple}:${node.l} ${its} in ${table}: ${other}`);
      if (/^context\.entity\([\w.]+\)$/.test(other)) return op === "==" ? "false" : "true";
    }
    if (left.optional || right.optional) return `${paren(this.optionalOwned(left, a, from))} ${op} ${this.optionalOwned(right, b, to)}`;
    return `${paren(this.owned(left, a))} ${op} ${paren(this.owned(right, b))}`;
  }

  private unary(node: Node): Value {
    if (node.c !== undefined) return this.constant(node.c, node.t!);
    const type = unboxed(node.t!);
    if (node.op === "!") return { code: this.truth(node), type, mode: "own" };
    if (/[+-]{2}/.test(node.op)) {
      const isOwn = node.a.k === "id" || (node.a.k === "sel" && node.a.of?.k === "id" && node.a.of.n === "this");
      if (!isOwn) return refuse(node, "a counter as a value");
      const it = this.copy(node.a);
      const step = `${it} = ${it}.wrapping_${node.op.includes("+") ? "add" : "sub"}(1)`;
      return { code: node.op.startsWith("x") ? `{ let before = ${it}; ${step}; before }` : `{ ${step}; ${it} }`, type, mode: "own" };
    }
    const it = paren(this.copy(node.a, type));
    if (node.op === "~") return { code: `!${it}`, type, mode: "own" };
    if (node.op === "-") return { code: type === "float" || type === "double" ? `-${it}` : `${it}.wrapping_neg()`, type, mode: "own" };
    return { code: it, type, mode: "own" };
  }

  /** `entity.get(Some.class)`, or `null` instead if there is no such entity */
  private isNote(node: Node): boolean {
    if (node.k === "cond") {
      const [check, a, b] = [node.if, node.a, node.b] as [Node, Node, Node];
      return this.isNote(a) && isNull(b) && check.k === "bin" && check.op === "!=" && isNull(check.b) && check.a.k === "id" && a.of!.k === "id" && this.variables.get(check.a) === this.variables.get(a.of!);
    }
    return node.k === "call" && node.n === "get" && simple(node.o ?? "") === "TrackedEntity";
  }

  /**
   * `connection.storables(protocol) instanceof Some storables ? storables.it() : connection.get(It.class)`: the step that makes `Some` also puts
   * its `it()` into the connection, so both ways give the same object
   */
  private isSameKept(node: Node): boolean {
    const [check, a, b] = [node.if, node.a, node.b] as [Node, Node, Node];
    return check.k === "is" && !!check.pattern && check.a.k === "call" && check.a.n === "storables" && a.k === "call" && a.of?.k === "id" && this.variables.get(a.of) === this.variables.get(check.pattern) &&
      b.k === "call" && b.n === "get" && simple(b.o ?? "") === "UserConnection" && this.world.isPutBy(b.t!, check.pattern.t!, a.n!);
  }

  private conditional(node: Node, change: boolean): Value {
    if (node.c !== undefined) return this.constant(node.c, node.t!);
    const known = this.decided(node.if);
    if (known !== null) return this.expression(known ? node.a : node.b, change);
    if (this.isSameKept(node)) return this.expression(node.b, change);
    // Nothing is noted of an entity that isn't there
    if (this.isNote(node)) {
      const it = this.expression(node.a, change);
      return { ...it, code: it.code.replace(".note_of::", ".note::").replace(/\?$/, "") };
    }
    // `it != null ? it : other`, and nobody asks for `it` afterwards
    const asked = isPresent(node.if, node.a.n ?? "") && node.a.k === "id" ? this.variables.get(node.a) : undefined;
    const found = asked && this.lookup(asked);
    if (change && found?.optional && found.mode === "place" && this.kind(found.type, node) === "object" && this.isLast(asked!, node.a)) {
      return { code: `(match ${found.code} { Some(it) => it, None => ${this.owned(this.expression(node.b), node.b, node.t!)} })`, type: node.t!, mode: "own" };
    }
    return this.within(() => {
      const [condition, first, second] = this.isNegative(node.if) ? [this.negated(node.if), node.b, node.a] : [node.if, node.a, node.b];
      const code = this.condition(condition as Node);
      return this.either(node, code, first, second, change);
    });
  }

  /** `if code { a } else { b }`, both of the same type */
  private either(node: Node, code: string, first: Node, second: Node, change: boolean): Value {
    const type = node.t!;
    const a = this.expression(first, change);
    // What the condition has found out doesn't hold for the other one
    const known = this.scopes.pop()!;
    const b = this.expression(second, change);
    this.scopes.push(known);
    const optional = isNull(first) || isNull(second) || !!a.optional || !!b.optional;
    const result = (x: string, y: string, rest: Partial<Value>): Value => ({ code: `(if ${code} { ${x} } else { ${y} })`, type, mode: "own", optional, ...rest });
    if (a.mode === "symbol" || b.mode === "symbol") return refuse(node, "a choice between things that aren't values");
    if (isText(type) && !optional && (a.mode === "ref" || b.mode === "ref") && a.mode !== "own" && b.mode !== "own") return result(this.text(a, first), this.text(b, second), { mode: "ref" });
    const kind = this.kind(type, node);
    if (kind === "object") {
      // Both sides are found somewhere, and are the same thing there afterwards
      const isPlace = (it: Value, at: Node) => isNull(at) || it.mode === (change ? "mut" : "ref") || it.mode === "place" || (!change && it.mode === "mut");
      const isSame = [a, b].every((it, index) => isNull([first, second][index]!) || this.types(it.type, node).rust === this.types(type, node).rust);
      if (isSame && isPlace(a, first) && isPlace(b, second)) {
        const borrow = (it: Value, at: Node) => {
          if (isNull(at)) return "None";
          if (it.optional && it.mode === "place") return `${paren(it.code)}.as_${change ? "mut" : "ref"}()`;
          if (it.optional) return it.mode === "mut" && !change ? `${paren(it.code)}.${it.of ? "as_deref()" : "map(|it| &*it)"}` : it.code;
          return optional ? `Some(${change ? this.changeable(it, at) : this.shared(it, at)})` : change ? this.changeable(it, at) : this.shared(it, at);
        };
        return result(borrow(a, first), borrow(b, second), { mode: change ? "mut" : "ref" });
      }
      const isNew = (it: Value, at: Node) => isNull(at) || it.mode === "own";
      if (change && !(isNew(a, first) && isNew(b, second))) return refuse(node, "a choice between something new and something that is changed");
    }
    if (optional) return result(this.optionalOwned(a, first, type), this.optionalOwned(b, second, type), {});
    return result(this.owned(a, first, type), this.owned(b, second, type), {});
  }

  /** Whether a variable begins as what a method of this name gives */
  startsAs(node: Node, method: string): boolean {
    const init = this.variables.get(node)?.node.init as Node | undefined;
    return init?.k === "call" && init.n === method;
  }

  private cast(node: Node, change: boolean): Value {
    if (node.c !== undefined) return this.constant(node.c, node.t!);
    // `(String) tag.getValue()`, whose tag has to be one of a string
    const tagOf = ({ "java.lang.String": "StringTag", "int[]": "IntArrayTag" } as Record<string, string>)[node.t!];
    if (tagOf && node.a.k === "call" && node.a.n === "getValue" && node.a.of && node.a.o === "com.viaversion.nbt.tag.Tag") {
      const of: Node = { k: "cast", l: node.l, t: `com.viaversion.nbt.tag.${tagOf}`, a: node.a.of };
      return this.expression({ ...node.a, o: of.t!, t: node.t!, of }, change);
    }
    // The text of an item is a tag of any kind until somebody looks inside
    const isPart = node.a.k === "call" && node.a.n === "get" && simple(node.a.o ?? "") === "StructuredDataContainer" && simple(node.t!) === "CompoundTag";
    const isValue = node.a.k === "call" && /^(getValue|value)$/.test(node.a.n!) && simple(node.a.o ?? "") === "EntityData";
    const isArgument = node.a.k === "call" && node.a.n === "getValue" && /ParticleData$/.test(node.a.o ?? "");
    const value = this.expression(isPart || isValue || isArgument ? { ...node.a, t: node.t! } : node.a, change);
    const [from, to] = [unboxed(value.type), unboxed(node.t!)];
    if (from === to || erased(from) === erased(to)) return { ...value, type: node.t! };
    if (isNumber(from) && isNumber(to)) return { code: this.number(this.owned(value, node.a), from, to), type: to, mode: "own" };
    if (from === "java.lang.Object" && value.code.startsWith("java::data(") && to === "int") return { ...value, code: value.code.replace("data(", "data_number("), type: node.t!, optional: true };
    if (from === "java.lang.Object" && value.code.startsWith("java::data(")) return { ...value, code: value.code.replace("data(", `data::<${this.types(to, node).rust}>(`), type: to };
    if (value.symbol === "value of a tag" && isText(to)) return { code: `java::string_tag(${value.code})?.to_utf8()`, type: to, mode: "own" };
    if (value.mode === "symbol") return { ...value, type: node.t! };
    if (simple(from) === "Tag" && simple(to) === "NumberTag" && !change) {
      // Nothing stays nothing, and is no number for the one who asks for it
      const present = this.present(value, node, false);
      return { code: `java::number_tag(${this.shared(present, node)})?`, type: to, mode: "ref" };
    }
    const known = [this.world.types.of(from)?.rust, this.world.types.of(to)?.rust];
    if (known[0] !== undefined && known[0] === known[1]) return { ...value, type: node.t! };
    if (simple(from) === "Tag" && /Tag$/.test(simple(to))) {
      const kind = simple(to).slice(0, -3);
      const isCopy = this.kind(to, node) === "copy";
      const present = this.present(value, node, change && !isCopy);
      const isOwn = present.mode === "own" || (present.mode === "place" && !!present.of && this.isLast(present.of, node.a));
      const name = `java::${snake(kind)}`;
      const made = (): Value => {
      if (isCopy) return { code: `${name}_tag(${this.shared(present, node)})?`, type: node.t!, mode: "own" };
      if (isOwn) return { code: `${name}_from(${present.code})?`, type: node.t!, mode: "own" };
      return change ? { code: `${name}_tag_mut(${this.changeable(present, node)})?`, type: node.t!, mode: "mut" } : { code: `${name}_tag(${this.shared(present, node)})?`, type: node.t!, mode: "ref" };
      };
      const sure = made();
      if (!value.optional) return sure;
      // Nothing stays nothing
      const mapped = (it: string, function_: string): string => `${paren(it)}.map(${function_}).transpose()?`;
      if (isCopy || (!change && !isOwn)) return { ...sure, optional: true, sure, code: mapped(value.mode === "place" || value.mode === "own" ? `${paren(value.code)}.as_ref()` : value.code, `${name}_tag`) };
      if (isOwn) return { ...sure, optional: true, sure, code: mapped(value.code, `${name}_from`) };
      return { ...sure, optional: true, sure, code: mapped(value.mode === "mut" ? value.code : `${paren(value.code)}.as_mut()`, `${name}_tag_mut`) };
    }
    if (from === "null") return value;
    return refuse(node, `a cast from ${simple(from)} to ${simple(to)}`);
  }

  private at(node: Node, change: boolean): Value {
    const list = this.present(this.expression(node.a, change), node, change);
    const index = this.copy(node.i, "int");
    const type = element(node.a.t!);
    const texts = change ? undefined : literals(list.code);
    if (texts) return { code: `java::text_at(&${texts}, ${index})?`, type, mode: "ref" };
    if (type === "byte") return { code: `*java::at(&${paren(list.code)}, ${index})? as i8`, type, mode: "own" };
    if (this.kind(type, node) === "copy") return { code: `*java::at(${this.shared(list, node)}, ${index})?`, type, mode: "own" };
    return change
      ? { code: `java::at_mut(${this.changeable(list, node)}, ${index})?`, type, mode: "mut" }
      : isText(type) ? { code: /::[A-Z\d_]+\)*$/.test(list.code) || /^&*[A-Z\d_]+$/.test(list.code) ? `*java::at(${this.shared(list, node)}, ${index})?` : `java::at(${this.shared(list, node)}, ${index})?.as_str()`, type, mode: "ref" }
      : { code: `java::at(${this.shared(list, node)}, ${index})?`, type, mode: "ref" };
  }

  /**
   * The assignments that fill a new array from its beginning to its end. An array in Java begins with nothing in each place. Here it grows
   * instead, which is the same if each round of the loop that follows gives a value to the next place.
   */
  private filling(node: Node, of: Variable): Node[] | null {
    const all = this.blocks.at(-1)?.all as Node[] | undefined;
    const at = all?.indexOf(node) ?? -1;
    if (at < 0) return null;
    const isOf = (it: Node | undefined) => it?.k === "id" && this.variables.get(it) === of;
    const loop = all!.slice(at + 1).find((it) => [...walk(it)].some(isOf));
    if (!loop || !["for", "each"].includes(loop.k)) return null;
    if ([...walk(loop.body)].some((it) => (it.k === "continue" && (it.n || !isOfInnerLoop(it, loop.body))) || (it.k === "break" && it.n) || it.k === "return")) return null;
    const statements = (loop.body.k === "block" ? loop.body.all : [loop.body]) as Node[];
    if (statements.some((it) => it.k === "break")) return null;
    const uses = [...walk(loop.body)].filter(isOf);
    const fills = statements.filter((it) => it.k === "do" && it.a.k === "assign" && !it.a.op && it.a.a.k === "at" && isOf(it.a.a.a)).map((it) => it.a as Node);
    if (fills.length !== 1 || uses.length !== 1) return null;
    const index = fills[0]!.a.i as Node;
    const size = node.init.sizes[0] as Node;
    if (loop.k === "for") {
      const [first] = loop.init as Node[];
      const counter = first && this.variables.get(first);
      // Its own length is what it was made with, as nothing comes between
      const isOwnLength = loop.while?.k === "bin" && loop.while.b.k === "sel" && loop.while.b.n === "length" && isOf(loop.while.b.of) && all![at + 1] === loop;
      const isWhole = loop.init.length === 1 && first?.init?.c === 0 && index.k === "id" && this.variables.get(index) === counter && counter?.assigned.length === 1 &&
        loop.while?.k === "bin" && loop.while.op === "<" && loop.while.a.k === "id" && this.variables.get(loop.while.a) === counter && (isOwnLength || isSame(loop.while.b, size));
      if (isWhole && isOwnLength) this.sizes.set(loop.while.b, size);
      return isWhole ? fills : null;
    }
    // `array[index++] = it`, or an index that is counted at the end
    const counter = index.k === "un" ? this.variables.get(index.a) : undefined;
    const declared = counter?.node;
    return index.k === "un" && index.op.startsWith("x") && counter?.assigned.length === 1 && declared?.init?.c === 0 ? fills : null;
  }

  private readonly filled = new Set<Node>();

  /** What is asked for instead of the length of an array that grows */
  private readonly sizes = new Map<Node, Node>();

  private array(node: Node): Value {
    const type = node.t!;
    const inside = element(type);
    if (node.values) {
      const all = (node.values as Node[]).map((it) => (inside === "byte" ? `${paren(this.copy(it, "byte"))} as u8` : this.owned(this.expression(it), it, inside)));
      return { code: isFew(type) ? `java::Few::from([${all.join(", ")}])` : `vec![${all.join(", ")}]`, type, mode: "own" };
    }
    if (isFew(type)) refuse(node, "an array of vectors without its values");
    const zero = isNumber(inside) ? (inside === "boolean" ? "false" : inside === "float" || inside === "double" ? "0.0" : "0") : simple(inside) === "Item" ? "Item::hole()" : node.sizes.length > 1 ? this.array({ ...node, t: inside, sizes: node.sizes.slice(1) }).code : null;
    if (node.sizes[0].c === 0) return { code: "Vec::new()", type, mode: "own" };
    if (zero === null) return refuse(node, `an empty array of ${simple(inside)}`);
    return { code: `java::array(${zero}${inside === "byte" ? "_u8" : ""}, ${this.copy(node.sizes[0], "int")})?`, type, mode: "own" };
  }

  // Conditions

  /** Without the side of `&&` and `||` that is known for this step and says nothing */
  private simplified(node: Node): Node {
    while (node.k === "bin" && (node.op === "&&" || node.op === "||")) {
      const [a, b] = [this.decided(node.a), this.decided(node.b)];
      const nothing = node.op === "&&";
      if (a === nothing) node = node.b;
      else if (b === nothing) node = node.a;
      else break;
    }
    return node;
  }

  /** What an `if` can have in front of its block. Narrows variables for what follows in this scope. */
  condition(node: Node): string {
    node = this.simplified(node);
    if (node.k === "bin" && node.op === "&&") return `${this.condition(node.a)} && ${this.condition(node.b)}`;
    if (node.k === "un" && node.op === "!") {
      const negated = this.negated(node.a);
      if (negated.k !== "un") return this.condition(negated);
    }
    const checked = this.nullCheck(node);
    if (checked && node.op === "!=") return this.binding(checked, node);
    if (node.k === "is") return this.pattern(node);
    const kept = isKept(node);
    if (kept) return this.keeping(kept);
    const code = this.truth(node);
    return / \|\| /.test(code) ? `(${code})` : code;
  }

  /** The variable that is compared with null, if it is one that a new name can stand for */
  private nullCheck(node: Node): Variable | null {
    if (node.k !== "bin" || (node.op !== "==" && node.op !== "!=")) return null;
    const it = isNull(node.b) ? node.a : isNull(node.a) ? node.b : null;
    if (it?.k !== "id") return null;
    const of = this.variables.get(it);
    const value = of && this.lookup(of);
    if (!value?.optional || value.mode === "symbol") return null;
    if (value.path) return of!;
    // Whoever gives it another value needs the old name
    return of!.assigned.some((assigned) => this.order.get(assigned)! > this.order.get(node)! || this.sharesLoop(assigned, node)) ? null : of!;
  }

  /** `(it = something) != null` */
  private keeping(node: Node): string {
    const of = this.variables.get(node.a)!;
    const value = this.expression(node.b, of.mutated);
    if (!value.optional || value.mode === "symbol") return refuse(node, "an assignment as a value");
    const isCopy = this.kind(value.type, node) === "copy";
    const name = of.rust;
    this.bind(of, { code: name, type: value.type, mode: isCopy ? "place" : value.mode === "own" ? "place" : value.mode, of });
    return `let Some(${isCopy || value.mode !== "own" || !of.mutated ? "" : "mut "}${name}) = ${isCopy && value.mode !== "own" ? `${value.code}.copied()` : value.code}`;
  }

  private sharesLoop(a: Node, b: Node): boolean {
    const [first, second] = [a.a?.loops ?? [], (b.a?.loops ?? b.b?.loops ?? []) as Node[]];
    return (first as Node[]).some((it) => second.includes(it));
  }

  /** `let Some(it) = it` */
  private binding(of: Variable, at: Node): string {
    const value = this.lookup(of)!;
    if (value.path) {
      this.bind(of, { ...value, optional: false, code: `${paren(value.code)}${of.isTakenOut ? ".unwrap_or(&mut Compound::new())" : ".ok_or(NULL)?"}` });
      return `${paren(value.code)}.is_some()`;
    }
    const use = at.a?.k === "id" ? at.a : at.b;
    const kind = this.kind(value.type, at);
    const name = of.rust;
    let from = value.code;
    let mode = value.mode;
    if (kind === "copy") {
      if (mode === "ref" || mode === "mut") from = `${value.code}.copied()`;
      this.bind(of, { ...value, code: name, mode: "place", optional: false });
      return `let Some(${of.assigned.length > 0 ? "mut " : ""}${name}) = ${from}`;
    }
    const usedAfterwards = !(use.loops as Node[]).every((it) => of.loops.includes(it)) || (use.lambdas ?? 0) > of.lambdas || of.node.s === "field";
    if (kind === "text") {
      from = value.mode === "ref" ? value.code : `${value.code}.as_deref()`;
      mode = "ref";
    } else if (mode === "place") {
      from = `${of.mutated ? "&mut" : "&"} ${value.code}`;
      mode = of.mutated ? "mut" : "ref";
    } else if (mode === "mut") from = `${value.code}.as_deref_mut()`;
    void usedAfterwards;
    this.bind(of, { ...value, code: name, mode, optional: false });
    return `let Some(${name}) = ${from}`;
  }

  /** `it instanceof Something other` */
  private pattern(node: Node): string {
    const of = node.pattern ? this.variables.get(node.pattern)! : null;
    const change = of?.mutated ?? false;
    const wanted = node.pattern ? (node.pattern.t as string) : (node.type as string);
    const value = this.expression(node.a, change);
    if (value.symbol === "value of a tag" && isText(wanted) && !of) return `let Tag::String(_) = ${value.code}`;
    if (value.mode === "symbol") return refuse(node, `whether ${value.symbol} is a ${simple(wanted)}`);
    if (simple(wanted) === "AttributeModifiers1_21.OverrideText") {
      if (of) this.bind(of, { code: of.rust, type: wanted, mode: "ref", of });
      return `let Some(${of ? of.rust : "_"}) = Some(${this.shared(value, node.a)}).filter(|it| it.text.is_some())`;
    }
    // Data of an entity whose value is an item
    if (!of && node.a.k === "call" && /^(getValue|value)$/.test(node.a.n!) && simple(node.a.o ?? "") === "EntityData" && /^(Data)?Item$/.test(simple(wanted))) {
      return `java::is_item(&${paren(this.expression(node.a.of!).code)}.value)`;
    }
    // The entities of a step are all of the enum of its version
    if (of && value.optional && simple(erased(value.type)) === "EntityType" && /^EntityTypes\w+\.EntityType$/.test(simple(wanted)) && value.mode === "own") {
      this.bind(of, { code: of.rust, type: wanted, mode: "own" });
      return `let Some(${of.rust}) = ${value.code}`;
    }
    const tag = /^com\.viaversion\.nbt\.tag\.(\w+)Tag$/.exec(erased(wanted))?.[1];
    if (tag === undefined || simple(value.type) !== "Tag") return refuse(node, `whether a ${simple(value.type)} is a ${simple(wanted)}`);
    const name = of ? of.rust : "_";
    const from = value.mode === "place" && value.optional && tag === "Number" ? `${value.code}.as_ref()` : value.mode === "place" ? `${change ? "&mut" : "&"} ${value.code}` : value.mode === "mut" && value.of ? (value.optional ? `${value.code}.as_deref_mut()` : `&mut *${value.code}`) : value.code;
    if (tag === "Number") {
      if (of) this.bind(of, { code: name, type: wanted, mode: value.mode === "own" ? "place" : "ref", of });
      const [root, code] = [this.root(node.a), `let Some(${name}) = ${value.optional ? paren(from) : `Some(${from})`}.filter(|it| java::is_number(it))`];
      if (!of || !root || value.mode === "own" || !this.changesAfter(root, this.rootNode(node.a))) return code;
      // It is taken out before somebody asks for its value
      this.bind(of, { code: name, type: wanted, mode: "place", of });
      return `${code}.cloned()`;
    }
    const isCopy = value.mode !== "own" && this.kind(wanted, node) === "copy";
    if (of) this.bind(of, isCopy ? { code: `*${name}`, type: wanted, mode: "own" } : { code: name, type: wanted, mode: value.mode === "own" ? "place" : change ? "mut" : "ref", of });
    const inside = `Tag::${tag}(${value.mode === "own" && change ? "mut " : ""}${name})`;
    return `let ${value.optional ? `Some(${inside})` : inside} = ${from}`;
  }

  private isNegative(node: Node): boolean {
    return (node.k === "un" && node.op === "!" && node.a.k !== "call") || (node.k === "bin" && node.op === "==" && this.nullCheck(node) !== null) ||
      (node.k === "bin" && node.op === "||" && this.isNegative(node.a));
  }

  /** The opposite of a condition */
  negated(node: Node): Node {
    if (node.k === "un" && node.op === "!") return node.a;
    if (node.k === "bin" && (node.op === "&&" || node.op === "||")) {
      const it = { ...node, op: node.op === "&&" ? "||" : "&&", a: this.negated(node.a), b: this.negated(node.b) };
      this.order.set(it, this.order.get(node)!);
      return it;
    }
    const isFloat = node.k === "bin" && [node.a.t, node.b.t].some((it: string | undefined) => /^(float|double)$/.test(unboxed(it ?? "")));
    if (node.k === "bin" && node.op in COMPARES && (!isFloat || node.op === "==" || node.op === "!=")) {
      const it = { ...node, op: COMPARES[node.op]! };
      this.order.set(it, this.order.get(node)!);
      return it;
    }
    const it: Node = { k: "un", op: "!", l: node.l, t: "boolean", a: node };
    this.order.set(it, this.order.get(node) ?? 0);
    return it;
  }

  private hasBinding(node: Node): boolean {
    if (node.k === "un" && node.op === "!") return this.hasBinding(node.a);
    if (node.k === "bin" && (node.op === "&&" || node.op === "||")) return this.hasBinding(node.a) || this.hasBinding(node.b);
    return node.k === "is" || this.nullCheck(node) !== null || isKept(node) !== null;
  }

  /** A condition where no variable gets another name */
  truth(node: Node): string {
    node = this.simplified(node);
    if (node.k === "un" && node.op === "!") {
      const inside = this.truth(node.a);
      return inside.startsWith("!") && /^![\w.:]+(\(.*\))?$/.test(inside) ? inside.slice(1) : `!${paren(inside)}`;
    }
    if (node.k === "bin" && (node.op === "&&" || node.op === "||")) {
      if (this.hasBinding(node)) {
        return this.within(() => {
          if (node.op === "&&") return `(if ${this.condition(node)} { true } else { false })`;
          return `(if ${this.condition(this.negated(node))} { false } else { true })`;
        });
      }
      const side = (it: Node) => {
        const code = this.truth(it);
        return it.k === "bin" && it.op !== node.op && (it.op === "||" || it.op === "&&") && !code.startsWith("(") ? `(${code})` : code;
      };
      return `${side(node.a)} ${node.op} ${side(node.b)}`;
    }
    if (node.k === "bin" && (node.op === "==" || node.op === "!=")) return this.equal(node);
    if (node.k === "is") return this.expression(node).code;
    return this.copy(node, "boolean");
  }

  // Calls

  /** Puts what a call has too many into the array that Java makes of it */
  private packed(node: Node): Node {
    const wanted = node.sig ?? [];
    const last = wanted.at(-1);
    if (!last?.endsWith("[]") || node.args.length < wanted.length - 1) return node;
    const end = node.args.at(-1) as Node | undefined;
    if (node.args.length === wanted.length && (end!.t?.endsWith("[]") || (end!.k === "lit" && end!.c === undefined))) return node;
    const rest = node.args.slice(wanted.length - 1) as Node[];
    const type = last === "java.lang.Object[]" && rest[0]?.t ? `${rest.every((it) => it.t === rest[0]!.t) ? rest[0].t : "java.lang.Object"}[]` : last;
    return { ...node, args: [...node.args.slice(0, wanted.length - 1), { k: "array", l: node.l, t: type, values: rest }] };
  }

  private call(node: Node, change: boolean): Value {
    const isAlone = isStatement(node);
    node = this.packed(node);
    if (!node.static && !node.of) node = { ...node, of: { k: "id", l: node.l, n: "this", t: this.around.of.name, s: "field" } };
    if (isAlone) asStatement(node);
    const parameters = (node.sig ?? []).length;
    let method = this.program.method(node.o ?? "", node.n!, node.sig ?? []);
    let receiver: Value | null = null;
    const isSuper = node.of?.k === "id" && node.of.n === "super";
    let key = `${simple(node.o ?? "?")}.${node.n}/${parameters}`;
    const isOne = !node.static && key !== "PacketHandler.handle/1" && !!this.program.classes.get(erased(node.o ?? "")) && this.types(node.o!, node, true).kind === "symbol";
    if (isSuper) {
      receiver = { ...this.self(node), symbol: "super" };
      if (method) key = `${simple(method.of.name)}.${node.n}/${parameters}`;
    } else if (isOne) {
      receiver = node.of ? this.expression(node.of) : this.self(node);
      const dynamic = this.world.dynamic(receiver, this);
      const found = dynamic ? this.world.dispatch(node, dynamic) : null;
      if (found) {
        method = found;
        // The most exact name wins, so a class can have an entry that the one above has too
        const names = [...this.program.family(dynamic!)].filter((it) => it.methods.some((one) => one.name === node.n && one.sig.length === parameters)).map((it) => simple(it.name));
        const own = names.indexOf(simple(found.of.name));
        // What a step does with a text is asked for each part of it, `own_json`
        const listed = names.map((it, index) => ({ it: `${it}.${node.n}/${parameters}`, index })).find(({ it, index }) => it in API && (index <= own || !found.node.body || node.n === "processText"));
        key = listed?.it ?? `${simple(found.of.name)}.${node.n}/${parameters}`;
      }
    }
    if (APPLIES.test(key)) return this.apply(node);
    if (node.n === "values" && parameters === 0 && this.program.classes.get(erased(node.o ?? ""))?.node.kind === "enum" && !/^EntityTypes/.test(simple(node.o ?? ""))) key = "Enum.values/0";
    if (!(key in API) && !(key in REGISTRATIONS) && !this.world.dynamic(receiver ?? { code: "", type: "", mode: "own" }, this)) {
      for (const it of this.program.family(erased(node.o ?? ""))) {
        // What stands closer to it wins
        if (`${it.simple}.${node.n}/${parameters}` in API) key = `${it.simple}.${node.n}/${parameters}`;
        if (key in API || (method && it === method.of && !this.program.classes.get(erased(node.o!))?.node.interfaces.length && it.node.kind !== "class")) break;
      }
    }
    if (this.isConfiguring(node, method)) return { code: this.unrolled(node, method!, receiver), type: "void", mode: "own" };
    const registration = REGISTRATIONS[key];
    if (registration && receiver && (!registration.needs || [...this.program.family(receiver.type)].some((it) => it.simple === registration.needs) || (registration.needs === "NBTComponentRewriter" && this.world.readsTags(receiver.type, this.around.step)))) {
      if (registration.isAboutData && !this.world.hasData(this.around.step ?? refuse(node, "a registration of an unknown step"))) return { code: "", type: "void", mode: "own" };
      const code = this.template(registration.code, node, false);
      const minor = /clientbound_play_1_(\d+)/.exec(code.code)?.[1];
      return registration.before1_14 && minor && Number(minor) < 14 ? this.template(registration.before1_14, node, false) : code;
    }
    // The class of a type isn't always the one that says how it reads
    const known = API[/^(read|write)(Primitive)?$/.test(node.n!) && node.sig?.[0] === "io.netty.buffer.ByteBuf" && node.of && this.program.is(node.of.t ?? "", "com.viaversion.viaversion.api.type.Type") ? `Type.${node.n!.replace("Primitive", "")}/${parameters}` : this.isOwnItem(node, method) ? `StructuredItemRewriter.${node.n}/2` : key];
    if (known) return typeof known === "string" ? this.template(known, node, change) : known(this, node as Call, change);
    if (!method) {
      // The compiler makes these for a record
      const of = this.program.classes.get(erased(node.of?.t ?? node.o ?? ""));
      const other = node.args[0] as Node | undefined;
      if (of && node.n === "equals" && other && erased(other.t ?? "") === of.name && this.world.isEasyToCompare(of)) {
        return { code: `${paren(this.present(this.expression(node.of!), node, false).code)} == ${this.present(this.expression(other), other, false).code}`, type: "boolean", mode: "own" };
      }
      if (of?.node.kind !== "record" || node.args.length > 0 || !of.fields.has(node.n!) || !node.of) return refuse(node, key);
      return this.world.field(this, node, of.name, node.n!, this.present(this.expression(node.of, change), node, change));
    }
    // Its components are a part of it, which the shared code takes apart
    const [, item, components] = node.args as Node[];
    if (node.n === "handleShowItem" && parameters === 3 && components?.k === "call" && components.n === "getCompoundTag" && components.args[0]?.c === "components" && item?.k === "id" && components.of?.n === item.n) {
      return { code: `rewriter::text::handle_show_item(RULES, ${this.around.context ?? refuse(node, "a connection while a step is registered")}, ${this.changeable(this.expression(item, true), item)})?`, type: "void", mode: "own" };
    }
    if (!node.static && !receiver) receiver = node.of ? this.expression(node.of, this.world.changesReceiver(method)) : this.self(node);
    return this.world.call(this, node, method, receiver, change);
  }

  /** Whether a step changes an item in its own way, which the shared code does with its rules */
  private isOwnItem(node: Node, method: Method | null | undefined): boolean {
    return !!method && !!this.around.step && /^handleItemTo(Client|Server)$/.test(method.name) && method.sig.length === 2 && node.of?.n !== "super" && node.of?.k !== "given"
      && this.world.isOfStep(method.of, this.around.step) && [...this.program.family(method.of.name)].some((it) => it.simple === "ItemRewriter");
  }

  /**
   * `code -> result`: `$0` is what it is called on, `$1` and so on what it is given, with `o` to have it, `m` to change it, `s` as text and `?` if it can be missing.
   * `~` becomes `_mut` if somebody changes the result, and `$context` the connection.
   */
  template(spec: string, node: Node, change: boolean): Value {
    const isChanging = spec.startsWith("*");
    let [code, result = ""] = spec.replace(/^\*/, "").split(" -> ") as [string, string?];
    const wantsChange = isChanging || (change && (code.includes("~") || result.startsWith("~")));
    // What is given back can be a part of something that nobody keeps
    let temporary = false;
    const look = (value: Value) => {
      // A key is no part of what is found with it
      const isKey = isText(value.type) && !isText(node.t ?? "");
      temporary ||= value.mode === "own" && !isKey && !value.literal && value.symbol === undefined && this.kind(value.type, node) !== "copy";
      return value;
    };
    const before: string[] = [];
    code = code.replace(/\$(\d|context|rules|registry)([omsr]?)(\??)/g, (_, which: string, how: string, optional: string) => {
      if (which === "context") return this.around.context ?? refuse(node, "a connection while a step is registered");
      if (which === "rules" || which === "registry") return which === "rules" ? "RULES" : "registry";
      if (which === "0") {
        const receiver = node.of ? look(this.expression(node.of, wantsChange)) : this.self(node);
        if (how === "s") return this.text(receiver, node);
        if (how === "r") return this.shared(receiver, node);
        if (receiver.symbol === "mappings") return receiver.code;
        if (receiver.mode === "symbol") return receiver.optional ? refuse(node, `${receiver.symbol} that can be missing`) : receiver.code;
        return paren(this.present(receiver, node, wantsChange).code);
      }
      const given = (node.args as Node[])[Number(which) - 1]!;
      const type = node.sig![Number(which) - 1]!;
      if (!isNumber(unboxed(type))) look(this.expression(given));
      const wanted = isNumber(unboxed(type)) || !this.world.types.of(type) || type === "java.lang.Object" ? (isNumber(unboxed(type)) ? type : given.t!) : type;
      if (how === "s") return optional ? this.optionalText(this.expression(given)) : this.text(this.expression(given), given);
      if (how === "o") return optional ? this.optionalOwned(this.expression(given), given, wanted) : this.owned(this.expression(given), given, wanted);
      if (how === "m") return this.changeable(this.expression(given, true), given);
      const symbol = simple(type) === "Type" ? this.expression(given) : null;
      if (symbol?.symbol === "type") return symbol.code;
      const argument = this.argument(given, wanted, optional !== "", false);
      // A number that is read out of what is changed here is read first
      const root = isNumber(unboxed(type)) && wantsChange && node.of && !spec.includes(" = ") ? this.rootNode(node.of) : null;
      const holder = root?.k === "id" ? /^\W*(\w+)/.exec(this.lookup(this.variables.get(root)!)?.code ?? root.n!)?.[1] : undefined;
      if (!holder || !isUsed(argument, holder)) return argument;
      before.push(`let given_${which} = ${argument};`);
      return `given_${which}`;
    });
    if (before.length > 0) code = `{\n${before.join("\n")}\n${code}\n}`;
    code = code.replaceAll("~", change ? "_mut" : "");
    const optional = result.endsWith("?");
    result = result.replace("?", "");
    const type = node.t!;
    const mode: Mode = result === "~" ? (change ? "mut" : "ref") : result === "ref" || result === "mut" || result === "place" ? result : "own";
    return { code, type, mode, optional, ...(temporary && (mode === "ref" || mode === "mut") ? { temporary } : {}) };
  }

  private construct(node: Node): Value {
    node = this.packed(node);
    const key = `new ${simple(node.o ?? node.t!)}/${(node.sig ?? []).length}`;
    // Its class of the same name is another one
    const known = key === "new Vector3d/3" && /\.viarewind\./.test(node.o ?? node.t!) ? undefined : API[key];
    if (known) return typeof known === "string" ? this.template(known, node, false) : known(this, node as Call, false);
    return this.world.construct(this, node);
  }

  // Statements

  block(node: Node): string {
    return node.k === "block" ? this.within(() => this.statements(node.all)) : this.within(() => this.statement(node));
  }

  /** The code of all of them, or of all but the last */
  statements(all: Node[], isWithoutLast = false): string {
    this.findPreparing(all);
    this.blocks.push({ k: "block", l: 0, all });
    try {
      const done = new Set<Node>();
      const left = this.listsLast(all.filter((it) => !this.preparations.has(it) && !(isWithoutLast && it === all.at(-1))));
      let isOver = false;
      return left.flatMap((it, index) => {
        if (isOver) return [];
        const both = done.has(it) ? null : (this.renamed(it, left[index + 1]) ?? this.both(it, left[index + 1]) ?? this.orNew(it, left[index + 1]) ?? this.givenOrLeaves(it, left[index + 1]));
        if (both) {
          done.add(left[index + 1]!);
          return [both, ...this.changedComponents(all, left[index + 1]!)];
        }
        if (done.has(it) || this.world.fillsByHand(this.around.of, it)) return [];
        const own = this.componentByHand(it, all) ?? this.statementByHand(it);
        own?.all.forEach((one) => done.add(one));
        const code = own ? own.code : this.statement(it);
        // In a step without data the question for them is answered here
        isOver = it.k === "if" && /^return [^;{]*;$/.test(code.trim());
        return [code, ...this.changedComponents(all, it)];
      }).join("\n");
    } finally {
      this.blocks.pop();
    }
  }

  /** What is only read from the packet can be read in any order. A list that is changed later holds the packet, so the numbers come first. */
  private listsLast(all: Node[]): Node[] {
    const isRead = (it: Node | undefined) => it?.k === "var" && it.init?.k === "call" && `${simple(it.init.o ?? "")}.${it.init.n}` === "PacketWrapper.get";
    const isList = (it: Node) => /^java\.util\.List\b|^com\..*\[\]$/.test(it.t ?? "");
    const sorted = [...all];
    for (let place = 0; place + 1 < sorted.length; place++) {
      const [it, next] = [sorted[place]!, sorted[place + 1]!];
      if (isRead(it) && isRead(next) && isList(it) && !isList(next)) [sorted[place], sorted[place + 1]] = [next, it];
    }
    return sorted;
  }

  /** Values of components are read from their bytes. In Java they are the same objects, so what has changed them has changed the component. */
  private changedComponents(all: Node[], node: Node): string[] {
    return all.flatMap((it) => {
      const [of, get] = [this.variables.get(it), it.init as Node | undefined];
      if (it === node || it.k !== "var" || !of?.mutated || get?.k !== "call" || `${simple(get.o ?? "")}.${get.n}` !== "StructuredDataContainer.get") return [];
      const value = this.lookup(of);
      if (value?.mode !== "place" || value.path || !["object", "value"].includes(this.kind(value.type, it))) return [];
      const inside = [...walk(node)];
      if (!inside.some((one) => of.changes?.has(one))) return [];
      if (node.k !== "return" && canEnd(node)) return refuse(node, "a component that is changed before the end of a method");
      const key = this.expression(get.args[0]);
      const type = this.world.field(this, get, "component", key.code, key).code;
      const container = this.changeable(this.expression(get.of!, true), get);
      const write = (code: string) => `${paren(container.replace(/^&mut /, ""))}.change_value(&${key.code}, ${type}, ${code})?;`;
      return [value.optional ? `if let Some(it) = &${value.code} {\n${write("it")}\n}` : write(`&${value.code}`)];
    });
  }

  /** All that is done with the value of a component, if that is written by hand. It is called like the variable that has the value. */
  private componentByHand(node: Node, all: Node[], isAsking = false): { code: string; all: Node[] } | null {
    if (node.k !== "var" || node.init?.k !== "call" || node.init.n !== "get" || simple(node.init.o ?? "") !== "StructuredDataContainer") return null;
    const uses = all.slice(all.indexOf(node) + 1).filter((it) => [...walk(it)].some((one) => one.k === "id" && this.variables.get(one) === this.variables.get(node)));
    const block: Node = { k: "block", l: node.l, all: [node, ...uses] };
    if (isAsking) return this.world.hasPart(this, node.n!) ? { code: "", all: block.all } : null;
    const own = this.world.partByHand(this, block, node.n!);
    return own ? { code: `${own}(${this.neededBy(block)})?;`, all: block.all } : null;
  }

  /** A statement about a component, called like that component */
  /** `tag.remove("a"); tag.put("b", it)` with an `it` that is what `a` was */
  private renamed(first: Node, second: Node | undefined): string | null {
    const [remove, put] = [first, second].map((it) => (it?.k === "do" && it.a.k === "call" && simple(it.a.o ?? "") === "CompoundTag" ? (it.a as Node) : null));
    if (remove?.n !== "remove" || put?.n !== "put" || remove.of?.k !== "id" || put.of?.k !== "id" || put.args[1].k !== "id" || typeof remove.args[0].c !== "string") return null;
    const [tag, value] = [this.variables.get(remove.of), this.variables.get(put.args[1])];
    const found = this.lookedUp(value?.node.init);
    if (!tag || !value || !found || tag !== this.variables.get(put.of) || this.variables.get(found.tag) !== tag || found.key.c !== remove.args[0].c || value.assigned.length > 0 || value.uses.at(-1) !== put.args[1]) return null;
    const holder = paren(this.present(this.expression(put.of, true), put, true).code);
    return `if let Some(given) = ${holder}.remove(${string(remove.args[0].c)}) {\n${holder}.put(${this.text(this.expression(put.args[0]), put.args[0])}, given);\n}`;
  }

  /** The tag of a component, which is made if there is none: `if (it == null) container.set(KEY, it = new CompoundTag())` */
  private orNew(first: Node, second: Node | undefined): string | null {
    const [get, block] = [first.init, second?.then];
    if (first.k !== "var" || get?.k !== "call" || `${simple(get.o ?? "")}.${get.n}` !== "StructuredDataContainer.get" || simple(first.t ?? "") !== "CompoundTag") return null;
    if (second?.k !== "if" || second.else || second.if.k !== "bin" || second.if.op !== "==" || !isNull(second.if.b) || second.if.a.n !== first.n) return null;
    const [set, ...others] = (block!.k === "block" ? block!.all : [block]) as Node[];
    const call = set?.k === "do" ? set.a : set;
    if (others.length > 0 || call?.k !== "call" || call.n !== "set" || simple(call.o ?? "") !== "StructuredDataContainer") return null;
    const [key, made] = call.args as Node[];
    if (key!.n !== get.args[0].n || made?.k !== "assign" || made.a.n !== first.n || made.b.k !== "new" || made.b.args.length > 0) return null;
    const [value, of] = [this.expression(get, true), this.variables.get(first)!];
    this.bind(of, { code: of.rust, type: first.t!, mode: "mut", of });
    return `let ${of.rust} = ${value.code.replace(/\.compound\((.*)\)\?$/, ".compound_or_new($1)?")};`;
  }

  /** `it = other(); if (it == null) return null;`: whoever asks for it later knows that it is there */
  private givenOrLeaves(first: Node, second: Node | undefined): string | null {
    const assign = first.k === "do" ? (first.a as Node) : first;
    const of = assign?.k === "assign" && !assign.op && assign.a.k === "id" ? this.variables.get(assign.a) : undefined;
    if (!of || second?.k !== "if" || second.else || !leaves(second.then)) return null;
    const check = second.if as Node;
    if (check.k !== "bin" || check.op !== "==" || !isNull(check.b) || check.a.k !== "id" || this.variables.get(check.a) !== of) return null;
    if (of.uses.filter((it) => this.compared.has(it)).length !== 1 || this.lookup(of)?.optional) return null;
    const [place, value] = [this.expression(assign.a, true), this.expression(assign.b)];
    if (!value.optional || place.mode === "symbol") return null;
    const body = this.block(second.then);
    return `let Some(given) = ${this.optionalOwned(value, assign.b, place.type)} else {\n${body}\n};\n${place.mode === "mut" ? "*" : ""}${place.code} = given;`;
  }

  /** `part = tag.getCompoundTag("a"); tag.remove("a"); use(part)`: what is taken out of a tag lives on for whoever has it in the hands */
  detached(node: Call): string {
    const [key] = node.args;
    if (typeof key?.c !== "string" || node.of?.k !== "id") return "";
    const from = this.variables.get(node.of);
    return [...new Set(this.variables.values())].flatMap((it) => {
      // Others have their own already, if they need one
      const get = (it.assigned.length === 1 && !it.node.init ? it.assigned[0]!.b : null) as Node | null;
      const known = this.lookup(it);
      if (get?.k !== "call" || !/^get\w*Tag$/.test(get.n!) || get.args[0]?.c !== key.c || get.of?.k !== "id" || this.variables.get(get.of) !== from) return [];
      if (!known || known.mode === "own" || known.optional || !it.uses.some((use) => this.order.get(use)! > this.order.get(node)!)) return [];
      return [`let ${known.code} = &${known.mode === "mut" ? "mut " : ""}${known.code}.clone();\n`];
    }).join("");
  }

  /** Two values of a packet that are changed after both have passed */
  private both(first: Node, second: Node | undefined): string | null {
    const all = [first, second].map((it) => {
      if (it?.k !== "var" || it.init?.k !== "call" || it.init.n !== "passthrough" || simple(it.init.o ?? "") !== "PacketWrapper") return null;
      const of = this.variables.get(it)!;
      return of.mutated && of.assigned.length === 0 && this.kind(it.t!, it) === "object" ? { node: it, of } : null;
    });
    const [a, b] = all;
    if (!a || !b || !a.of.uses.some((it) => this.order.get(it)! > this.order.get(b.node)!)) return null;
    const values = [a, b].map((it) => ({ ...it, value: this.expression(it.node.init, true) }));
    const parts = values.map((it) => /^(\w+)\.passthrough\(([^()]*)\)\?(\.as_mut\(\))?$/.exec(it.value.code) ?? refuse(it.node, "two values that change"));
    values.forEach((it) => this.bind(it.of, { code: it.of.rust, type: it.node.t!, mode: "mut", of: it.of, optional: !!it.value.optional }));
    const later = values.flatMap((it, index) => (parts[index]![3] ? [`let mut ${it.of.rust} = ${it.of.rust}.as_mut();`] : []));
    return [`let (${values.map((it) => it.of.rust).join(", ")}) = ${parts[0]![1]}.passthrough_both(${parts.map((it) => it![2]).join(", ")})?;`, ...later].join("\n");
  }

  private statementByHand(node: Node, isAsking = false): { code: string; all: Node[] } | null {
    if (node.k !== "do") return null;
    for (const it of walk(node)) {
      if (isAsking && it.k === "sel" && this.world.hasPart(this, it.n!)) return { code: "", all: [node] };
      const own = !isAsking && it.k === "sel" && simple(it.o ?? "") === "StructuredDataKey" ? this.world.partByHand(this, node, it.n!) : null;
      if (own) return { code: `${own}(${this.neededBy(node)})?;`, all: [node] };
    }
    return null;
  }

  /** The variables of which a part has to know, in the order in which it asks for them */
  private neededBy(node: Node): string {
    const inside = new Set([...walk(node)].filter((it) => it.k === "var").map((it) => this.variables.get(it)));
    const uses = new Map<Variable, Node>();
    for (const it of walk(node)) {
      const of = it.k === "id" ? this.variables.get(it) : undefined;
      if (of && !inside.has(of) && !uses.has(of) && this.lookup(of)) uses.set(of, it);
    }
    return [...uses].flatMap(([, it]) => {
      const value = this.expression(it, true);
      if (value.symbol === "user") return this.around.context ?? refuse(it, "a connection while a step is registered");
      // Whoever writes it by hand knows the version
      if (value.mode === "symbol") return [];
      return this.kind(value.type, it) === "object" ? this.changeable(value, it) : isText(value.type) ? this.text(value, it) : this.owned(value, it);
    }).join(", ");
  }

  /** The statements that make what `addEntries` is given: they go into the function that makes the entries */
  private readonly prepared = new Map<Node, Node[]>();
  private readonly preparations = new Set<Node>();

  private findPreparing(all: Node[]) {
    all.forEach((it, index) => {
      const call = it.k === "do" && it.a.k === "call" && it.a.n === "addEntries" ? (it.a as Node) : null;
      if (!call || this.prepared.has(call)) return;
      const names = new Set<Variable>();
      const add = (of: Node) => {
        for (const one of walk(of)) if ((one.k === "id" || one.k === "var") && this.variables.has(one)) names.add(this.variables.get(one)!);
      };
      call.args.slice(1).forEach(add);
      const before: Node[] = [];
      for (const one of all.slice(0, index).reverse()) {
        if (![...walk(one)].some((part) => names.has(this.variables.get(part)!))) continue;
        add(one);
        before.unshift(one);
        this.preparations.add(one);
      }
      this.prepared.set(call, before);
    });
  }

  preparing(call: Node): string {
    // `call` is a copy of the node if it had too many values
    const before = [...this.prepared].find(([it]) => it === call || it.args[0] === call.args[0])?.[1] ?? [];
    before.forEach((it) => this.preparations.delete(it));
    const outer = this.around.isRegistering;
    this.around.isRegistering = false;
    try {
      return this.statements(before);
    } finally {
      this.around.isRegistering = outer;
      before.forEach((it) => this.preparations.add(it));
    }
  }

  /** Whether a method of a step only says what it changes, with names that it is given */
  private isConfiguring(node: Node, method: Method | null): boolean {
    return !!method?.node.body && this.around.context === null && !!this.around.step && this.world.life(method.of) === "one" && method.of.file === this.around.of.file && this.world.configures(method);
  }

  /** Such a method in the place of its call, where the names are known, and each round of a loop over names on its own */
  private unrolled(node: Node, method: Method, receiver: Value | null): string {
    const copy = (it: Node, given: Map<string, Node>): Node => {
      if (it.k === "id" && it.s !== "field" && it.s !== "enum_constant" && given.has(it.n!)) return copy(given.get(it.n!)!, new Map());
      return Object.fromEntries(Object.entries(it).filter(([key]) => key !== "loops" && key !== "lambdas").map(([key, value]) => [key, Array.isArray(value) ? value.map((one) => (one !== null && typeof one === "object" ? copy(one, given) : one)) : value !== null && typeof value === "object" ? copy(value, given) : value])) as Node;
    };
    const flat = (all: Node[]): Node[] => all.flatMap((it) => {
      if (it.k !== "each" || it.in.k !== "array" || !it.in.values) return [it];
      const body = (it.body.k === "block" ? it.body.all : [it.body]) as Node[];
      return (it.in.values as Node[]).flatMap((value) => flat(body.map((one) => copy(one, new Map([[it.var.n as string, value]])))));
    });
    const given = new Map((method.node.params as Node[]).map((it, index) => [it.n!, node.args[index] as Node]));
    for (const it of given.values()) if (it.c === undefined && !(it.k === "array" && it.values?.every((one: Node) => one.c !== undefined))) return refuse(it, "a name that isn't written here");
    const all = flat((method.node.body.all as Node[]).map((it) => copy(it, given)));
    const inner = new Body(this.world, { ...this.around, of: method.of, dynamic: (receiver && this.world.dynamic(receiver, this)) ?? method.of.name, self: null });
    inner.prepare({ k: "block", l: node.l, all }, []);
    return inner.statements(all);
  }

  /** Whether a variable is the value of these data of an entity */
  isValueOf(node: Node, data: Node): boolean {
    const init = this.variables.get(node)?.node.init as Node | undefined;
    const it = init?.k === "cast" ? (init.a as Node) : init;
    return it?.k === "call" && /^(value|getValue)$/.test(it.n!) && it.of?.k === "id" && data.k === "id" && this.variables.get(it.of) === this.variables.get(data);
  }

  /**
   * After something has gone into another thing it is found there. `path` says how. `false` if a variable stands for it where that isn't true.
   */
  isMoved(node: Node, path: Value): boolean {
    if (node.k !== "id") return true;
    const of = this.variables.get(node);
    if (!of) return true;
    const place = this.order.get(node)!;
    const later = of.uses.filter((it) => this.order.get(it)! > place);
    if (later.length === 0 && (node.loops as Node[]).length === of.loops.length) return true;
    const all = this.blocks.at(-1)?.all as Node[] | undefined;
    const last = all?.at(-1);
    if (!last || (node.loops as Node[]).length !== of.loops.length || of.assigned.some((it) => this.order.get(it)! > place)) return false;
    if (later.some((it) => this.order.get(it)! > this.end.get(last)!)) return false;
    this.bind(of, path);
    return true;
  }

  /** Whether something has the same value from here on until the variable is used for the last time */
  isSteadyKey(node: Node): boolean {
    if (node.c !== undefined) return true;
    const of = node.k === "id" ? this.variables.get(node) : undefined;
    return !!of && of.assigned.length === 0;
  }

  /** What a step isn't told because of a statement that is refused, it says itself. All other statements stay what they are. */
  statement(node: Node): string {
    if (!this.around.isRegistering || this.around.context !== null || !["do", "var", "each", "for"].includes(node.k)) return this.translated(node);
    try {
      return this.translated(node);
    } catch (error) {
      if (!(error instanceof Refused)) throw error;
      return `registry.refuse(${string(this.world.refused(this, node, error))});`;
    }
  }

  private translated(node: Node): string {
    switch (node.k) {
      case "do": return this.action(node.a);
      case "var": return this.declaration(node);
      case "if": return this.ifs(node);
      case "return": return this.returns(node);
      case "each": return this.each(node);
      case "for": return this.counted(node);
      case "while": {
        const condition = this.scopes.length;
        void condition;
        return this.within(() => `while ${this.condition(node.while)} {\n${this.block(node.body)}\n}`);
      }
      case "repeat": {
        if ([...walk(node.body)].some((it) => it.k === "continue")) return refuse(node, "a continue in a loop that asks at its end");
        return this.within(() => `loop {\n${this.loop(node.body, null)}\nif !(${this.truth(node.while)}) {\nbreak;\n}\n}`);
      }
      case "block": return `{\n${this.block(node)}\n}`;
      case "break": return node.n ? refuse(node, "a break out of more than one loop") : `break${this.breaks.at(-1) ?? ""};`;
      case "continue": return node.n ? refuse(node, "a continue of an outer loop") : `${this.continues.at(-1) ?? "continue"};`;
      case "throw": return "return Err(java::thrown());";
      case "switch": return this.switches(node);
      case "nothing": return "";
      case "made": return node.make();
      case "try": return this.attempt(node);
      default: return refuse(node, `the statement ${node.k}`);
    }
  }

  private readonly breaks: string[] = [];
  private readonly continues: string[] = [];

  /** An expression whose result nobody wants */
  action(node: Node): string {
    statements.add(node);
    if (node.k === "assign") {
      if (!this.world.givesBack(node)) return this.assignment(node);
      asStatement(node.b);
      node.b.isKept = true;
      return this.action(node.b);
    }
    if (node.k === "un" && /[+-]{2}/.test(node.op)) {
      const one: Node = { k: "lit", l: node.l, t: "int", c: 1 };
      return this.assignment({ k: "assign", l: node.l, t: node.t, op: node.op.includes("+") ? "+" : "-", a: node.a, b: one });
    }
    const value = this.expression(node);
    if (value.made) return `${value.made.code};`;
    if (value.code === "") return value.mode === "symbol" ? refuse(node, `${value.symbol} as a statement`) : "";
    if (value.mode === "symbol") return refuse(node, `${value.symbol} as a statement`);
    const code = /^\*[^*].*\?$/s.test(value.code) && !value.code.includes(" = ") ? value.code.slice(1) : value.code;
    return /^[\w]+$/.test(code) ? "" : `${node.t === "void" || value.type === "void" || code.endsWith("?") ? "" : "let _ = "}${code};`;
  }

  private assignment(node: Node): string {
    if (this.skipped.has(node)) return "";
    const { a, op } = node as Node & { a: Node; op?: string };
    let b = node.b as Node;
    if (this.filled.has(node)) {
      const type = element(a.a.t!);
      return `${this.expression(a.a, true).code}.push(${this.owned(this.expression(b), b, type)});`;
    }
    if (a.k === "at") return this.elementAssignment(node, a, op, b);
    const place = this.expression(a, true);
    if (place.mode === "symbol") {
      const made = this.world.field(this, { ...a, assigned: node }, a.o!, a.n!, null);
      return made.symbol === "rewriter" ? "" : made.code;
    }
    const type = place.type;
    if (op) {
      if (isText(type)) return `${place.code}.push_str(&${paren(this.concatenation({ k: "bin", op: "+", l: node.l, t: "java.lang.String", a: { k: "lit", l: node.l, t: "java.lang.String", c: "" }, b }).code)});`;
      const sum: Node = { k: "bin", l: node.l, op, a, b, t: unboxed(type) === "boolean" ? "boolean" : this.promoted(type, op.length > 1 ? "int" : b.t!) };
      b = sum;
    }
    // What is given away here is what gets the new value
    if (b.k === "call" && a.k === "id") for (const it of b.args as Node[]) if (it.k === "id" && it.n === a.n) it.isReplaced = true;
    const target = place.mode === "mut" || place.mode === "ref" ? `*${place.code}` : place.code;
    const value = this.expression(b);
    if (place.optional) return `${target} = ${this.optionalOwned(value, b, type)};`;
    // Whoever asks later would find that it is there
    if (value.optional && a.k === "id" && this.variables.has(a) && this.isAsked(this.variables.get(a)!)) return refuse(node, "a variable that is null later");
    return `${target} = ${this.owned(value, b, type)};`;
  }

  private elementAssignment(node: Node, a: Node, op: string | undefined, b: Node): string {
    // What is given away here is what gets the new value
    if (b.k === "call" && a.a.k === "id" && a.i.k === "id") for (const it of b.args as Node[]) if (it.k === "at" && isSame(it, a)) it.isReplaced = true;
    const type = element(a.a.t!);
    const list = this.changeable(this.expression(a.a, true), a.a);
    const index = this.copy(a.i, "int");
    const value = op ? this.binary({ k: "bin", l: node.l, op, a, b, t: this.promoted(type, b.t!) }) : this.expression(b);
    const code = simple(type) === "Item" && value.optional ? `${paren(this.optionalOwned(value, b, type))}.unwrap_or_else(Item::hole)` : this.owned(value, b, type);
    return `*java::at_mut(${list}, ${index})? = ${type === "byte" ? `${paren(code)} as u8` : code};`;
  }

  private declaration(node: Node): string {
    const of = this.variables.get(node)!;
    // A number of any kind is of the kind that it gets
    const isWide = node.t === "java.lang.Number" || (simple(node.t!) === "EntityReplacement" && node.init?.n === "getObjectData");
    const type = isWide && node.init && of.assigned.length === 0 ? this.expression(node.init).type : node.t!;
    const name = of.rust;
    const isNullLater = of.assigned.some((it) => it.b?.k === "lit" && it.b.c === undefined) || (this.isAsked(of) && of.assigned.some((it) => it.b?.k === "call" && this.mayGiveNull(it.b)));
    if (!node.init) {
      // It has a value only where a condition gives it one
      if (of.assigned.length === 1 && this.kept.has(of.assigned[0]!)) return "";
      const rust = this.types(type, node).rust;
      this.bind(of, { code: name, type, mode: "place", of, optional: isNullLater });
      return `let ${of.assigned.length > 1 || of.mutated || of.assigned.some((it) => (it.loops ?? it.a?.loops ?? []).length > of.loops.length) ? "mut " : ""}${name}: ${isNullLater ? `Option<${rust}>` : rust};`;
    }
    const constants = of.assigned.length === 0 ? this.world.localConstants(this, node) : null;
    if (constants) {
      this.bind(of, { ...constants, of });
      return "";
    }
    // `PacketHandler.handle` looks at how it is made
    if (node.init.k === "call" && simple(type) === "PacketHandler" && node.init.args.length > 0 && of.assigned.length === 0) return "";
    if (node.init.k === "lambda" || node.init.k === "ref" || (node.init.k === "new" && node.init.body && simple(type) === "PacketHandlers")) {
      if (of.assigned.length > 0) return refuse(node, "a function that changes");
      this.bind(of, { code: "", type, mode: "symbol", symbol: "function", function: node.init, of });
      return "";
    }
    if (node.init.k === "array" && !node.init.values && node.init.sizes.length === 1 && !isNumber(element(node.init.t!))) {
      const fills = this.filling(node, of);
      if (fills && of.assigned.length === 0) {
        fills.forEach((it) => this.filled.add(it));
        this.bind(of, { code: name, type, mode: "place", of });
        return `let mut ${name}: ${this.types(type, node).rust} = Vec::new();`;
      }
    }
    if (this.isTaken(node, of)) {
      const value = this.expression(node.init, true);
      if (value.mode === "mut" && value.optional) {
        this.bind(of, { code: name, type, mode: "place", of, optional: true });
        this.takenOut.add(of);
        return `let ${of.mutated ? "mut " : ""}${name} = ${value.code}.map(std::mem::take);`;
      }
    }
    const mixed = this.newOrChanged(node, of);
    if (mixed !== null) return mixed;
    const alias = this.alias(node, of);
    if (alias) {
      this.bind(of, alias);
      return "";
    }
    const value = this.expression(node.init, of.mutated);
    if (value.mode === "symbol") {
      if (of.assigned.length > 0) return refuse(node, `a variable for ${value.symbol} that changes`);
      if (value.made) {
        const { made, ...rest } = value;
        if (value.optional) {
          if (of.uses.some((it) => this.isCompared(it))) return refuse(node, "an entity that can be missing");
          // Whoever has it uses it, which is where Java fails
          this.bind(of, { ...rest, optional: false, code: made.keep(name), of });
          return of.uses.length > 0 ? `let ${name} = ${paren(made.code)}.ok_or(NULL)?;` : `${made.code};`;
        }
        this.bind(of, { ...rest, code: made.keep(name), of });
        return of.uses.length > 0 ? `let ${name} = ${made.code};` : `${made.code};`;
      }
      this.bind(of, { ...value, type: value.symbol === "entity data types" ? type : value.type, of });
      return "";
    }
    const mut = of.assigned.length > 0 ? "mut " : "";
    const optional = value.optional || isNullLater;
    const bind = (code: string, rest: Partial<Value>, annotation = "") => {
      this.bind(of, { code: name, type, mode: "place", of, optional, ...rest });
      return `let ${mut || (rest.mode === undefined && of.mutated ? "mut " : "")}${name}${annotation} = ${code};`;
    };
    if (value.type === "null") {
      // Something that the step doesn't have
      if (of.assigned.length === 0 && this.world.types.of(type)?.kind === "symbol") {
        this.bind(of, value);
        return "";
      }
      const rust = this.types(type, node).rust;
      return bind("None", {}, `: Option<${rust}>`);
    }
    const kind = this.kind(value.type, node);
    const isSame = this.world.types.of(value.type)?.rust === this.world.types.of(type)?.rust;
    if (kind === "copy" || !isSame || of.assigned.length > 0) {
      const number = isNumber(unboxed(type)) && /^-?[\d_]+$/.test(value.code) ? `: ${this.types(type, node).rust}` : "";
      return optional ? bind(this.optionalOwned(value, node.init, type), {}) : bind(this.owned(value, node.init, type), {}, number);
    }
    if (value.mode === "own" && of.mutated && kind === "object" && node.init.k === "call" && this.world.losesChanges(node.init)) return refuse(node, "a change to a part of something, which is a copy here");
    if (value.mode === "own") return bind(value.code, value.literal ? { mode: "ref" } : {});
    if (value.mode === "place") {
      if (kind === "value" || kind === "text" || (kind === "object" && !of.mutated && value.code.startsWith(`${this.around.context}.storage`) && this.isSentMeanwhile(node, of))) return bind(value.optional ? this.optionalOwned(value, node.init, type) : this.owned(value, node.init, type), {});
      return bind(`${of.mutated ? "&mut" : "&"} ${value.code}`.replace(/^(&(?:mut)?) (.*)$/, value.optional ? (of.mutated ? "$2.as_mut()" : "$2.as_ref()") : "$1 $2"), { mode: of.mutated ? "mut" : "ref" }).replace(/^let (?!mut )/, value.optional && of.mutated ? "let mut " : "let ");
    }
    if (value.temporary && of.mutated && kind === "object") return refuse(node, "a change inside of something that nobody keeps");
    // It stays in the packet, which goes on meanwhile
    const passed = /^(\w+)\.passthrough\(([^()]*)\)\?(\.as_mut\(\))?$/.exec(value.code);
    if (passed && of.mutated && kind === "object" && this.goesOnMeanwhile(node, of)) {
      this.bind(of, { ...value, code: `${passed[1]}.at(${passed[2]}, ${of.rust})?${passed[3] ?? ""}`, of, path: true });
      return `let ${of.rust} = ${passed[1]}.passthrough_place(${passed[2]})?;`;
    }
    // Something else needs what this is a part of
    if (value.temporary || (!of.mutated && (this.isNeededMeanwhile(node, of) || (value.entity !== undefined && !value.path)))) {
      const code = value.optional ? this.optionalOwned(value, node.init, type) : this.owned(value, node.init, type);
      return bind(code, {});
    }
    return bind(value.code, { mode: value.mode }).replace(/^let /, optional && value.mode === "mut" ? "let mut " : "let ");
  }

  /** `x = condition ? tag : tag.copy()` that is changed: the new one needs a place of its own */
  private newOrChanged(node: Node, of: Variable): string | null {
    const init = node.init as Node;
    if (init.k !== "cond" || init.c !== undefined || !of.mutated || of.assigned.length > 0 || this.decided(init.if) !== null) return null;
    const sides = [init.a, init.b] as Node[];
    if (this.types(node.t!, node).kind !== "object" || sides.filter((it) => it.k === "call" && it.n === "copy").length !== 1) return null;
    return this.within(() => {
      const code = this.condition(init.if);
      const [a, b] = sides.map((it) => {
        const value = this.expression(it, true);
        if (value.mode !== "own") return this.changeable(value, it);
        return `${of.rust}_new = ${this.owned(value, it, node.t!)};\n&mut ${of.rust}_new`;
      });
      this.scopes.at(-2)!.set(of, { code: of.rust, type: node.t!, mode: "mut", of });
      return `let mut ${of.rust}_new;\nlet ${of.rust} = if ${code} {\n${a}\n} else {\n${b}\n};`;
    });
  }

  /**
   * Whether what a variable gets out of a tag is never seen there again, so that it can be taken out: either something else always comes to
   * its place, or all of the tag is taken apart. Its name keeps its place, as the order of a tag can be seen.
   */
  private isTaken(node: Node, of: Variable): boolean {
    const parts = this.lookedUp(node.init);
    const tag = parts && this.variables.get(parts.tag);
    if (!tag || of.assigned.length > 0 || !this.isSteadyKey(parts.key) || tag.assigned.length > 0) return false;
    const last = of.uses.at(-1);
    if (!last || tag.lambdas !== of.lambdas) return false;
    // Who gets both looks at the part itself
    const isGivenBoth = (it: Node) => this.calls.some((call) => call.args.includes(it) && (call.args as Node[]).some((one) => one.k === "id" && this.variables.get(one) === of));
    const isParted = (it: Node, index: number) => {
      const other = this.lookups.get(it);
      if (!other && isGivenBoth(it)) return true;
      return !!other && other.key.c !== undefined && tag.uses.every((one, at) => at === index || this.lookups.get(one)?.key.c !== other.key.c) && it.loops.length === tag.loops.length;
    };
    const isRemoved = (it: Variable) => this.removed.has(it) && it.assigned.length === 0;
    const isOwn = isRemoved(tag) || (!!this.sources.get(tag)?.length && this.sources.get(tag)!.every((it) => isRemoved(it) && it.uses.every((one) => this.tested.has(one))));
    if (isOwn && tag.uses.every(isParted) && of.mutated) return true;
    const statements = this.blocks.at(-1)?.all as Node[] | undefined;
    const at = statements?.indexOf(node) ?? -1;
    return at >= 0 && this.isReplaced(statements!.slice(at + 1), of, tag, parts.key) === true;
  }

  /**
   * Whether a part of a tag that is put into another one, too, can be changed later in one of both. In Java that is seen in the other one,
   * as both have the same object.
   */
  isShared(node: Node, holder: Node): boolean {
    const of = node.k === "id" ? this.variables.get(node) : undefined;
    if (of?.node.init && this.isPutBack(of.node.init)) return false;
    const sources = of ? (this.sources.get(of) ?? []) : [];
    const place = this.order.get(this.rootNode(node));
    if (!of || sources.length === 0 || this.takenOut.has(of) || place === undefined || !/^((Compound|List|String)?Tag)$/.test(simple(of.node.t!))) return false;
    const end = this.endAfter(place);
    const at = this.rootNode(node);
    const isLater = (change: Node) => (this.order.get(change) ?? 0) > place && (this.order.get(change) ?? 0) < end && !this.areApart(at, change);
    const isPart = this.isPart(holder);
    return sources.some((it) => [...(it.inside ?? [])].some(isLater)) || this.roots(holder).some((it) => [...(it.inside ?? [])].some((change) => isLater(change) && !(isPart && this.direct.has(change))));
  }

  private readonly takenOut = new Set<Variable>();

  /** The tag and the name in `tag.getCompoundTag("name")` and the like */
  private lookedUp(node: Node | undefined): { tag: Node; key: Node } | null {
    if (node?.k !== "call") return null;
    const of = simple(node.o ?? "");
    const isUtil = of === "TagUtil" && /^getNamespaced(CompoundTag|CompoundTagList|ListTag|Tag)$/.test(node.n!);
    const isGet = of === "CompoundTag" && /^get((Compound|List|IntArray|ByteArray|LongArray|String)Tag)?$/.test(node.n!);
    const [tag, key] = isUtil ? node.args : isGet ? [node.of, node.args[0]] : [];
    return tag?.k === "id" && key ? { tag, key } : null;
  }

  /** What `instanceof` looks at */
  private readonly tested = new Set<Node>();

  /** What was removed from a tag, so that nobody else has it */
  private readonly removed = new Set<Variable>();

  private readonly lookups = new Map<Node, { tag: Node; key: Node }>();

  /** `true` if the statements put something else at the place of the variable or remove it, before anybody looks at the tag. `null` if they do nothing with it. */
  private isReplaced(statements: Node[], of: Variable, tag: Variable, key: Node): boolean | null {
    const isOf = (it: Node | undefined, variable: Variable) => it?.k === "id" && this.variables.get(it) === variable;
    const isSame = (it: Node | undefined) => !!it && (it.c !== undefined ? it.c === key.c : it.k === "id" && this.variables.get(it) === this.variables.get(key));
    const asks = (it: Node, op: string) => it.k === "bin" && it.op === op && isNull(it.b) && isOf(it.a, of);
    const replaces = (it: Node) =>
      it.k === "call" && ((/^(put\w*|remove)$/.test(it.n!) && isOf(it.of, tag) && isSame(it.args[0])) || (/^remove(Namespaced|DataComponents)$/.test(it.n!) && isOf(it.args[0], tag) && it.args.slice(1).some(isSame)));
    for (const it of statements) {
      if (it.k === "if" && !it.else && asks(it.if, "==") && leaves(it.then)) continue;
      const all = [...walk(it)];
      if (it.k === "if" && !it.else && asks(it.if, "!=") && it.then.k === "block") {
        const inside = this.isReplaced(it.then.all, of, tag, key);
        // Without it there is nothing to take
        if (inside !== null) return inside && statements.slice(statements.indexOf(it) + 1).every((one) => ![...walk(one)].some((use) => isOf(use, of)));
      }
      const own = all.filter((one) => isOf(one, tag));
      if (it.k === "do" && all.filter(replaces).length === 1 && own.length === 1) return true;
      if (own.length > 0 || all.some((one) => ["return", "continue", "break"].includes(one.k))) return false;
    }
    return null;
  }

  /**
   * `it = tag.getCompoundTag("name")`, while the tag itself is used and changed too: there is no place for two references in Rust, so the name
   * stands for the way to it. `null` if an own name will do or something could come into its place.
   */
  private alias(node: Node, of: Variable): Value | null {
    const init = node.init as Node;
    // What the connection has noted of an entity is found there again and again
    if (this.isNote(init) && of.assigned.length === 0) return { ...this.expression(init, of.mutated), path: true };
    if (init.k !== "call") return null;
    // What a packet has, while the packet itself is given to somebody
    if (init.n === "get" && simple(init.o ?? "") === "PacketWrapper" && init.of?.k === "id" && of.mutated && of.assigned.length === 0) {
      const [packet, last] = [this.variables.get(init.of), of.uses.at(-1)];
      const [from, to] = [this.order.get(node)!, last ? this.order.get(last)! : 0];
      const isGiven = packet && this.calls.some((it) => (it.args as Node[]).some((one) => one.k === "id" && this.variables.get(one) === packet) && this.order.get(it)! > from && this.order.get(it)! < to);
      // Or is asked for something else where it is given
      const isAsked = packet && this.calls.some((it) => (it.args as Node[]).includes(last!) && (it.args as Node[]).some((one) => one.k === "call" && one.n === "get" && one.of?.k === "id" && this.variables.get(one.of) === packet));
      if (isGiven || isAsked) return { ...this.expression(init, true), path: true };
    }
    const inItem = this.partOfItem(node, init, of);
    if (inItem) return inItem;
    // `TagUtil` takes a name with a namespace before the one without
    const isUtil = simple(init.o ?? "") === "TagUtil" && init.n === "getNamespacedCompoundTag";
    if (!isUtil && (!/^get(Compound|List|IntArray|ByteArray|LongArray|String)Tag$/.test(init.n!) || simple(init.o ?? "") !== "CompoundTag" || !init.of)) return null;
    const [from_, key] = (isUtil ? init.args : [init.of, init.args[0]]) as [Node, Node];
    if (!this.isSteadyKey(key)) return null;
    const source = this.root(from_);
    if (!source || source.assigned.some((it) => this.order.get(it)! > this.order.get(node)!)) return null;
    const last = of.uses.at(-1);
    const [from, to] = [this.end.get(init)!, last ? this.order.get(last)! : 0];
    const meanwhile = source.uses.filter((it) => this.order.get(it)! >= from && this.order.get(it)! < to);
    if (!of.mutated && of.assigned.length === 0 && meanwhile.length === 0) return null;
    if (meanwhile.length === 0 && of.assigned.length === 0) return null;
    const isSame = (it: Node | undefined) => !!it && (it.c !== undefined ? it.c === key.c || (isUtil && it.c === `minecraft:${key.c}`) : it.k === "id" && this.variables.get(it) === this.variables.get(key));
    // The name of what a step keeps for itself is no name of Minecraft
    const canBeSame = (it: Node) => it.c === undefined && !(it.k === "call" && it.n === "nbtTagName" && key.c !== undefined);
    // All that is given to it has to go into the same place at once
    for (const assigned of of.assigned) {
      const [block, index] = this.around_(assigned);
      const next = block?.[index + 1];
      const put = next?.k === "do" && next.a.k === "call" && next.a.n === "put" ? (next.a as Node) : null;
      if (!put || !isSame(put.args[0]) || put.args[1].k !== "id" || this.variables.get(put.args[1]) !== of || put.of.k !== "id" || from_.k !== "id" || this.variables.get(put.of) !== this.variables.get(from_)) return null;
      this.pending.set(put, assigned.b);
      this.skipped.add(assigned);
    }
    for (const it of this.calls) {
      if (this.order.get(it)! < from || this.order.get(it)! > to || this.pending.has(it) || !/^(put|remove|removeUnchecked|clear|rename)/.test(it.n!)) continue;
      if (/^remove(Namespaced|DataComponents)$/.test(it.n!) && it.args[0]?.k === "id" && this.root(it.args[0]) === source && it.args.slice(1).some((one: Node) => isSame(one) || canBeSame(one))) return null;
      if (it.of && this.root(it.of) === source && it.of.k === from_.k && (it.args.length === 0 || isSame(it.args[0]) || canBeSame(it.args[0]))) return null;
    }
    const holder = this.expression(from_, true);
    if (holder.mode === "ref") return null;
    const value = this.expression(init, of.mutated);
    return { ...value, path: true };
  }

  /** The components of an item, and the custom data among them, are used together with what they are in */
  private partOfItem(node: Node, init: Node, of: Variable): Value | null {
    const name = `${simple(init.o ?? "")}.${init.n}`;
    if ((init.n !== "dataContainer" && name !== "StructuredDataContainer.get") || init.of?.k !== "id" || of.assigned.length > 0) return null;
    const source = this.variables.get(init.of);
    if (!source || source.assigned.some((it) => this.order.get(it)! > this.order.get(node)!)) return null;
    const holder = this.expression(init.of, true);
    if (holder.optional || holder.mode === "own" || holder.mode === "symbol") return null;
    if (init.n === "dataContainer") return /^\w+$/.test(holder.code) ? { code: `${holder.code}.components`, type: init.t!, mode: "place" } : null;
    if (init.args[0].n !== "CUSTOM_DATA" || !of.mutated) return null;
    const last = of.uses.at(-1);
    const isMeanwhile = (it: Node) => this.order.get(it)! >= this.end.get(init)! && !!last && this.order.get(it)! < this.order.get(last)!;
    if (!source.uses.some(isMeanwhile)) return null;
    // It has to stay where it is
    if (this.calls.some((it) => isMeanwhile(it) && it.of && this.root(it.of) === source && /^(remove|replace|set|clear|put)/.test(it.n!) && (it.args as Node[]).some((one) => one.n === "CUSTOM_DATA"))) return null;
    return { ...this.expression(init, true), path: true };
  }

  /** Statements that `alias` has made a part of the ones that follow them */
  readonly pending = new Map<Node, Node>();
  private readonly skipped = new Set<Node>();
  private readonly kept = new Set<Node>();
  private readonly calls: Node[] = [];
  private readonly places = new Map<Node, [Node[], number]>();

  private around_(node: Node): [Node[] | null, number] {
    return this.places.get(node) ?? [null, 0];
  }

  /** Whether what a variable was taken from is used again before the variable for the last time */
  private isNeededMeanwhile(node: Node, of: Variable): boolean {
    const last = of.uses.at(-1);
    if (!last) return false;
    const from = this.order.get(node)!;
    const end = this.order.get(last)!;
    const inside = new Set(walk(node.init));
    const within = (it: Node) => this.order.get(it)! > from && this.order.get(it)! < end && !inside.has(it);
    // A function can give back a part of what it is given
    const roots = node.init.k === "call" && node.init.static ? (node.init.args as Node[]).map((it) => this.root(it)) : [this.root(node.init)];
    for (let source of roots) {
      const seen = new Set<Variable>();
      while (source && !seen.has(source)) {
        if (source.uses.some(within)) return true;
        seen.add(source);
        // It only stands for the way to it
        source = this.lookup(source)?.path && source.node.init ? this.root(source.node.init) : null;
      }
    }
    return false;
  }

  /** Whether something else of the packet that a variable came from is read or written before the variable is used for the last time */
  private goesOnMeanwhile(node: Node, of: Variable): boolean {
    const [from, end] = [this.order.get(node)!, Math.max(...of.uses.map((it) => this.order.get(it)!))];
    const packet = this.root(node.init);
    return [...this.order].some(([it, at]) => at > from && at < end && it.k === "call" && /^(passthrough|read|write|create|set|get)\b/.test(it.n!) && it.of?.k === "id" &&
      this.variables.get(it.of) === packet && !!packet && it !== node.init);
  }

  /** What stays in a packet is taken out before the packet is cleared, if it is still needed then */
  keptFromPacket(node: Node): string {
    const now = this.order.get(node)!;
    const known = new Map(this.scopes.flatMap((it) => [...it]));
    return [...known].flatMap(([of, value]) => {
      const place = /^(\w+\.at\([^()]*\)\?)(\.as_mut\(\))?$/.exec(value.code);
      if (!place || !value.path || !of.uses.some((it) => this.order.get(it)! > now)) return [];
      const name = of.rust!;
      this.bind(of, { code: name, type: value.type, mode: "place", of });
      const isChanged = [...(of.changes ?? [])].some((it) => this.order.get(it)! > now);
      return [`let ${isChanged ? "mut " : ""}${name} = ${place[1]}.clone();\n`];
    }).join("");
  }

  /** Whether a packet goes out, for which the connection is needed, before a variable is used for the last time */
  private isSentMeanwhile(node: Node, of: Variable): boolean {
    const [from, end] = [this.order.get(node)!, this.order.get(of.uses.at(-1) ?? node)!];
    return this.calls.some((it) => /^send/.test(it.n!) && simple(it.o ?? "") === "PacketWrapper" && this.order.get(it)! > from && this.order.get(it)! < end);
  }

  /** A condition that is known for the step that is translated, as whether it has a class for something. `null` for all others. */
  decided(node: Node): boolean | null {
    if (typeof node.c === "boolean") return node.c;
    const own = this.around.self?.fields?.get(node.n ?? "");
    if (own && node.t === "boolean" && (node.k === "sel" || (node.k === "id" && !this.variables.has(node)))) return { true: true, false: false }[own().code] ?? null;
    if (node.k === "un" && node.op === "!") {
      const it = this.decided(node.a);
      return it === null ? null : !it;
    }
    if (node.k !== "bin") return null;
    if (node.op === "&&" || node.op === "||") {
      const all = [this.decided(node.a), this.decided(node.b)];
      const wins = node.op === "||";
      return all[0] === wins ? wins : all.every((it) => it === !wins) ? !wins : null;
    }
    const it = isNull(node.b) ? node.a : isNull(node.a) ? node.b : null;
    if (!it || (node.op !== "==" && node.op !== "!=") || !/^(id|call|sel|given)$/.test(it.k) || this.world.types.of(it.t ?? "")?.kind !== "symbol") return null;
    try {
      const value = this.expression(it);
      if (value.type === "null") return node.op === "==";
      return ["rewriter", "protocol", "data", "version", "type"].includes(value.symbol!) && (value.symbol === "type" || !value.optional) ? node.op === "!=" : null;
    } catch (error) {
      if (error instanceof Refused) return null;
      throw error;
    }
  }

  private ifs(node: Node): string {
    const known = this.decided(node.if);
    if (known !== null) {
      const chosen = known ? node.then : node.else;
      return chosen ? this.statements(chosen.k === "block" ? chosen.all : [chosen]) : "";
    }
    const condition = node.if as Node;
    if (!node.else && leaves(node.then) && this.hasBinding(condition)) {
      // `if (it == null || other) return;`: what is known when it didn't leave holds for all that follows
      const either = (it: Node): Node[] => (it.k === "bin" && it.op === "||" ? [...either(it.a), ...either(it.b)] : [it]);
      const reasons = either(condition);
      if (reasons.length === 1 || [...walk(node.then)].length < 30) {
        return reasons.map((it) => {
          const opposite = this.negated(it);
          const isBinding = (opposite.k === "is") || (this.nullCheck(opposite) !== null && opposite.op === "!=");
          if (!isBinding) return this.within(() => `if ${this.condition(it)} {\n${this.block(node.then)}\n}`);
          const body = this.block(node.then);
          const code = this.condition(opposite);
          return code.startsWith("let ") ? `${code} else {\n${body}\n};` : `if !${paren(code)} {\n${body}\n}`;
        }).join("\n");
      }
    }
    const isTurned = !!node.else && this.isNegative(condition);
    const [first, second] = isTurned ? [node.else, node.then] : [node.then, node.else];
    const code = this.within(() => `if ${this.condition(isTurned ? this.negated(condition) : condition)} {\n${this.block(first)}\n}`);
    if (!second) return code;
    return `${code} else ${second.k === "if" ? this.ifs(second) : `{\n${this.block(second)}\n}`}`;
  }

  /**
   * `try` with something that fails for bad values, and one `catch`. What Java can't catch, because it is a limit or isn't ported, is
   * no reason to go on, so only {@link java::is_caught} is.
   */
  private attempt(node: Node): string {
    const [one, ...others] = node.catches as Node[];
    if (!one || others.length > 0 || node.finally || (node.with as Node[] | undefined)?.length) return refuse(node, "try");
    const caught = ((one.types ?? one.var.t) as string).split("|").map((it) => simple(it.trim()));
    const all = caught.some((it) => /^(Exception|RuntimeException|Throwable)$/.test(it));
    if (!all && !caught.every((it) => /^(IllegalArgument|URISyntax|NumberFormat|JsonSyntax)/.test(it))) return refuse(node, `a catch of ${caught.join(", ")}`);
    const statements = node.body.all as Node[];
    const [only] = statements;
    const otherwise = (): string => this.within(() => this.statements(one.body.all));
    const arms = () => `Err(error) if java::is_caught(&error, ${all}) => {\n${otherwise()}\n}\nErr(error) => return Err(error),`;
    const target = this.targets.at(-1)!;
    if (statements.length === 1 && only!.k === "return" && only!.a && target.inPlace === null && !target.label) {
      const inner: Target = { label: null, used: false, type: target.type, optional: target.optional, inPlace: null };
      this.targets.push(inner);
      const code = this.within(() => this.returns(only!));
      this.targets.pop();
      return `match (|| -> Result<_, Error> {\n${code}\n})() {\nOk(it) => return Ok(it),\n${arms()}\n}`;
    }
    const assigned = only?.k === "do" && only.a.k === "assign" && only.a.a.k === "id" ? (only.a as Node) : null;
    if (statements.length === 1 && assigned && !leaves(one.body)) {
      const to = this.variables.get(assigned.a) ?? refuse(node, "try");
      const isOptional = !!this.lookup(to)?.optional;
      const value = this.within(() => {
        const it = this.expression(assigned.b);
        return isOptional ? this.optionalOwned(it, assigned.b, to.node.t!) : this.owned(it, assigned.b, to.node.t!);
      });
      return `match (|| -> Result<_, Error> { Ok(${value}) })() {\nOk(it) => ${to.rust} = it,\n${arms()}\n}`;
    }
    if (statements.length === 1 && assigned) {
      const to = this.variables.get(assigned.a) ?? refuse(node, "try");
      const [name, type] = [to.rust, to.node.t!];
      const value = this.within(() => this.owned(this.expression(assigned.b), assigned.b, type));
      return `${name} = match (|| -> Result<_, Error> { Ok(${value}) })() {\nOk(it) => it,\n${arms()}\n};`;
    }
    const has = (kinds: string[]) => [...walk(node.body)].some((it) => kinds.includes(it.k) || (it.k === "assign" && it.a.k === "id"));
    if (!has(["break", "continue"]) && has(["return"]) && target.inPlace === null && !target.label && !target.isPart && target.type !== "void") {
      this.targets.push({ label: null, used: false, type: target.type, optional: target.optional, inPlace: null, isTried: true });
      const code = this.within(() => this.statements(statements));
      this.targets.pop();
      return `match (|| -> Result<_, Error> {\n${code}\nOk(None)\n})() {\nOk(Some(it)) => return Ok(it),\nOk(None) => {}\n${arms()}\n}`;
    }
    if (has(["return", "break", "continue"])) return refuse(node, "try with a way out");
    const code = this.within(() => this.statements(statements));
    return `match (|| -> Result<(), Error> {\n${code}\nOk(())\n})() {\nOk(()) => {}\n${arms()}\n}`;
  }

  private returns(node: Node): string {
    const target = this.targets.at(-1)!;
    target.used = true;
    if (target.label) return node.a ? refuse(node, "a value of a handler") : `break ${target.label};`;
    if (!node.a) return "return Ok(());";
    if (target.inPlace !== null) {
      const it = node.a.k === "id" ? this.variables.get(node.a)?.name : null;
      if (node.a.k === "call" && (node.a.args as Node[]).some((one) => one.k === "id" && this.variables.get(one)?.name === target.inPlace)) {
        statements.add(node.a);
        node.a.isKept = true;
        const { code, type } = this.expression(node.a);
        if (type === "void") return `${code};\nreturn Ok(());`;
      }
      return it === target.inPlace ? "return Ok(());" : refuse(node, "another object than the one that was given");
    }
    const value = this.expression(node.a);
    if (simple(target.type) === "PacketWrapper") return node.a.k === "id" && value.code !== "wrapper" ? `return Ok(${value.code});` : refuse(node, "a packet that wasn't made here");
    if (target.isPart) return value.mode === "mut" && !value.optional ? `return Ok(${value.code});` : refuse(node, "a part of what was given that is something else");
    if (value.symbol === "tracked" || (value.type === "null" && simple(target.type) === "TrackedEntity")) {
      const id = value.type === "null" ? "None" : value.made ? value.made.code : value.code.split("|")[1]!;
      return `return Ok(${id !== "None" && value.optional && !value.made ? (target.optional ? `${value.code.split("|")[0]}.has_entity(${id}).then_some(${id})` : refuse(node, "an entity that can be missing")) : target.optional && id !== "None" && !(value.made && value.optional) ? `Some(${id})` : id});`;
    }
    if (target.type === "void") return `${value.code};\nreturn Ok(());`;
    const code = target.optional ? this.optionalOwned(value, node.a, target.type) : this.owned(value, node.a, target.type);
    return `return Ok(${target.isTried ? `Some(${code})` : code});`;
  }

  /** The body of a loop, with a place where `continue` goes to if something has to happen there */
  private loop(body: Node, after: string | null): string {
    const hasContinue = after !== null && [...walk(body)].some((it) => it.k === "continue" && (it.n || !isOfInnerLoop(it, body)));
    if (!hasContinue) {
      this.breaks.push("");
      this.continues.push("continue");
      const code = this.block(body);
      this.breaks.pop();
      this.continues.pop();
      return after ? `${code}\n${after}` : code;
    }
    const label = `'next${++this.labels}`;
    const outer = `'loop${this.labels}`;
    this.breaks.push(` ${outer}`);
    this.continues.push(`break ${label}`);
    const code = this.block(body);
    this.breaks.pop();
    this.continues.pop();
    return `${label}: {\n${code}\n}\n${after}`;
  }

  private each(node: Node): string {
    return this.within(() => {
      const of = this.variables.get(node.var)!;
      const pair = /^(entrySet|int2IntEntrySet|int2ObjectEntrySet|object2IntEntrySet|values|keySet)$/.test(node.in.n ?? "") && !node.in.static && node.in.of;
      if (pair) return this.entries(node, of);
      if (simple(node.in.t!) === "CompoundTag") return this.entries({ ...node, in: { k: "call", n: "entrySet", of: node.in, l: node.l } as Node }, of);
      const list = this.present(this.expression(node.in, of.mutated), node.in, of.mutated);
      if (list.symbol === "objects" && of.assigned.length === 0) {
        this.bind(of, { code: of.rust, type: element(node.in.t!), mode: "place", of });
        return `for ${of.rust} in ${list.code} {\n${this.loop(node.body, null)}\n}`;
      }
      if (isSet(node.in.t!) && list.symbol === undefined && of.assigned.length === 0) {
        this.bind(of, { code: of.rust, type: element(node.in.t!), mode: "ref", of });
        return `for ${of.rust} in ${paren(list.code)}.in_order()? {\n${this.loop(node.body, null)}\n}`;
      }
      if (isSet(node.in.t!) || entry(node.in.t!)) return refuse(node, `the order of ${simple(node.in.t!)}`);
      if (!isArray(node.in.t!) && !isList(node.in.t!) && simple(node.in.t!) !== "ListTag") return refuse(node, `each of ${simple(node.in.t!)}`);
      const type = element(node.in.t!);
      const name = of.rust;
      let iterator: string;
      const isTag = simple(node.in.t!) === "ListTag";
      if (isTag) {
        const kind = /(\w+)Tag$/.exec(erased(type))?.[1] ?? "";
        iterator = kind === "" ? `${paren(list.code)}.${of.mutated ? "iter_mut" : "tags().iter"}()` : `java::${snake(kind)}s${of.mutated ? "_mut" : ""}(${of.mutated ? this.changeable(list, node.in) : this.shared(list, node.in)})`;
      } else iterator = `${paren(list.code)}.iter${of.mutated ? "_mut" : ""}()`;
      if (simple(type) === "StructuredDataKey") {
        this.bind(of, { code: name, type, mode: "symbol", symbol: "component" });
        return `for ${name} in ${iterator}.copied() {\n${this.loop(node.body, null)}\n}`;
      }
      const isCopy = this.kind(type, node) === "copy";
      if (isCopy) iterator += type === "byte" ? ".map(|it| *it as i8)" : ".copied()";
      this.bind(of, { code: name, type, mode: isCopy ? "place" : of.mutated ? "mut" : "ref", of });
      const mut = of.assigned.length > 0 ? (isCopy ? "mut " : refuse(node, "another value for what a loop gives")) : "";
      return `for ${mut}${name} in ${iterator} {\n${this.loop(node.body, null)}\n}`;
    });
  }

  /** The entries of a tag, in the order that both have */
  private entries(node: Node, of: Variable): string {
    const from = node.in.of as Node;
    const pair = entry(from.t!);
    if (pair) {
      if (of.assigned.length > 0) return refuse(node, "another value for what a loop gives");
      const map = this.present(this.expression(from), from, false);
      const [name, names] = [of.rust, node.in.n as string];
      const inside = (which: number, code: string): Value => ({ code: isText(pair[which]) && map.symbol !== "constants" ? `${code}.as_str()` : code, type: pair[which]!, mode: "ref", of });
      if (names === "values" || names === "keySet") this.bind(of, inside(names === "values" ? 1 : 0, name));
      else this.bind(of, { code: name, type: `java.util.Map.Entry<${pair.join(",")}>`, mode: "symbol", symbol: "pair", static: map.symbol === "constants" });
      const left = names === "values" ? `(_, ${name})` : names === "keySet" ? `(${name}, _)` : `(${name}_key, ${name}_value)`;
      // What an entity has is a part of the connection, which others need in the loop
      if (map.symbol === "constants") return `for &${left} in &${this.world.inOrder(from, node)} {\n${this.loop(node.body, null)}\n}`;
      const own = /\.note(_of)?::</.test(map.code) ? ".clone()" : "";
      return `for ${left} in ${paren(map.code)}${own}.entries()? {\n${this.loop(node.body, null)}\n}`;
    }
    if (simple(from.t!) !== "CompoundTag") return refuse(node, "the entries of a map");
    if (of.assigned.length > 0) return refuse(node, "another value for what a loop gives");
    const tag = this.present(this.expression(from, of.mutated), from, of.mutated);
    const name = of.rust;
    const iterator = `${paren(tag.code)}.iter${of.mutated ? "_mut" : ""}()`;
    const TAG = "com.viaversion.nbt.tag.Tag";
    if (node.in.n === "values") {
      this.bind(of, { code: name, type: TAG, mode: of.mutated ? "mut" : "ref", of });
      return `for (_, ${name}) in ${iterator} {\n${this.loop(node.body, null)}\n}`;
    }
    if (node.in.n === "keySet") {
      this.bind(of, { code: `${name}.to_utf8()`, type: "java.lang.String", mode: "own" });
      // What is in it changes meanwhile, but not which names it has
      const holder = from.k === "id" ? this.variables.get(from) : undefined;
      if (holder?.changes && [...walk(node.body)].some((it) => holder.changes!.has(it))) return `for ${name} in java::names(${this.shared(tag, from)}) {\n${this.loop(node.body, null)}\n}`;
      return `for (${name}, _) in ${iterator} {\n${this.loop(node.body, null)}\n}`;
    }
    this.bind(of, { code: name, type: of.node.t!, mode: "symbol", symbol: "entry" });
    return `for (${name}_key, ${name}_value) in ${iterator} {\n${this.loop(node.body, null)}\n}`;
  }

  private counted(node: Node): string {
    return this.within(() => {
      const [init] = node.init as Node[];
      const [next] = node.next as Node[];
      const of = init && this.variables.get(init);
      const isCounter = node.init.length === 1 && node.next.length === 1 && init?.k === "var" && init.t === "int" && next?.a?.k === "un" && next.a.op.includes("++") &&
        next.a.a.k === "id" && this.variables.get(next.a.a) === of && of!.assigned.length === 1 && node.while?.k === "bin" && node.while.op === "<" &&
        node.while.a.k === "id" && this.variables.get(node.while.a) === of;
      if (isCounter && this.isSteady(node.while.b, node.body)) {
        const [from, to] = [this.copy(init!.init, "int"), this.copy(node.while.b, "int")];
        this.bind(of!, { code: of!.rust, type: "int", mode: "place", of });
        // Nothing else would say which numbers these are
        const typed = /^\d+$/.test(from) && /^\d+$/.test(to) && of!.uses.length > 2 ? `${from}_i32` : from;
        return `for ${of!.uses.length > 2 ? of!.rust : "_"} in ${typed}..${paren(to)} {\n${this.loop(node.body, null)}\n}`;
      }
      const start = (node.init as Node[]).map((it) => this.statement(it)).join("\n");
      const after = (node.next as Node[]).map((it) => this.statement(it)).join("\n");
      const before = this.labels;
      const body = this.loop(node.body, after);
      const label = new RegExp(`'loop${before + 1}\\b`).test(body) ? `'loop${before + 1}: ` : "";
      const code = `${label}while ${node.while ? this.condition(node.while) : "true"} {\n${body}\n}`;
      return `{\n${start}\n${code}\n}`;
    });
  }

  /** Whether an expression has the same value each time that the loop looks at it */
  private isSteady(node: Node, body: Node): boolean {
    if (node.c !== undefined) return true;
    if (node.k === "id") {
      const of = this.variables.get(node);
      return !!of && of.assigned.every((it) => ![...walk(body)].includes(it));
    }
    // The length of an array never changes
    return node.k === "sel" && node.n === "length" && node.of.k === "id" && this.isSteady(node.of, body);
  }

  // Switches

  private labelsOf(cases: Node): string {
    const labels = this.eachLabel(cases);
    // Constants that Rust finds while it compiles are no patterns
    return labels.every((it) => it.startsWith("entity_type!(")) ? `it if ${labels.map((it) => `it == ${it}`).join(" || ")}` : labels.join(" | ");
  }

  private eachLabel(cases: Node): string[] {
    return (cases.labels as Node[]).map((it) => {
      if (it.k === "default") return "_";
      if (it.c !== undefined) return isText(it.t) ? string(String(it.c)) : String(it.c);
      if (it.s === "enum_constant" || it.k === "id") return this.expression(it).code;
      return refuse(it, "what a case compares with");
    });
  }

  private chosen(node: Node): string {
    const value = this.expression(node.a);
    return isText(value.type) ? this.text(value, node.a) : this.owned(value, node.a);
  }

  private switches(node: Node): string {
    const cases: string[] = [];
    let labels: string[] = [];
    let hasDefault = false;
    for (const it of node.cases as Node[]) {
      if (it.guard) return refuse(it, "a case with a condition");
      labels.push(this.labelsOf(it));
      hasDefault ||= labels.at(-1)!.split(" | ").includes("_");
      const all: Node[] = it.all ?? (it.body.k === "block" ? it.body.all : [it.body]);
      if (all.length === 0 && it.all) continue;
      const isRule = !it.all;
      const isLast = it === node.cases.at(-1);
      const end = all.at(-1);
      if (!isRule && !isLast && !(end && leaves(end))) return refuse(it, "a case that goes on into the next one");
      const inner = !isRule && end?.k === "break" ? all.slice(0, -1) : all;
      if (inner.some((one) => [...walk(one)].some((x) => x.k === "break" && !x.n) && !["for", "each", "while"].includes(one.k))) return refuse(it, "a break in the middle of a case");
      const pattern = labels.join(" | ");
      cases.push(`${pattern.split(" | ").includes("_") ? "_" : pattern} => {\n${this.within(() => this.statements(inner.map((one) => (isRule && one.k !== "do" && one.k !== "throw" && !one.k.match(/^(if|return|var|each|for|block|switch|while)$/) ? { k: "do", l: one.l, a: one } : one))))}\n}`);
      labels = [];
    }
    // A default in the middle would hide what follows
    cases.sort((a, b) => Number(a.startsWith("_ ")) - Number(b.startsWith("_ ")));
    return `match ${this.chosen(node)} {\n${cases.join("\n")}${hasDefault ? "" : "\n_ => {}"}\n}`;
  }

  private choose(node: Node): Value {
    const type = node.t!;
    type Result = { labels: string; before: string; node: Node | null; value: Value | null };
    const results = (node.cases as Node[]).map((it): Result => {
      if (!it.body || it.guard) return refuse(it, "a case of an older kind that has a value");
      if (it.body.k === "throw") return { labels: this.labelsOf(it), before: "", node: null, value: null };
      const all: Node[] = it.body.k === "block" ? it.body.all : [it.body];
      const last = all.at(-1)!;
      if (it.body.k === "block" && (last.k !== "yield" || all.slice(0, -1).some((one) => [...walk(one)].some((x) => x.k === "yield")))) return refuse(it, "a case with statements that has more than one value");
      const body = (last.k === "do" || last.k === "yield" ? last.a : last) as Node;
      return this.within(() => ({ labels: this.labelsOf(it), before: this.statements(all.slice(0, -1)), node: body, value: this.expression(body) }));
    });
    const optional = results.some((it) => it.value?.optional);
    if (results.some((it) => it.value?.mode === "symbol")) return refuse(node, "a choice between things that aren't values");
    const isBorrowed = isText(type) && !optional && results.every((it) => !it.value || it.value.mode === "ref");
    const cases = results.map((it) => {
      const code = !it.value ? "return Err(java::thrown())" : isBorrowed ? it.value.code : optional ? this.optionalOwned(it.value, it.node!, type) : this.owned(it.value, it.node!, type);
      return `${it.labels.split(" | ").includes("_") ? "_" : it.labels} => ${it.before ? `{\n${it.before}\n${code}\n}` : code},`;
    });
    cases.sort((a, b) => Number(a.startsWith("_ ")) - Number(b.startsWith("_ ")));
    if (!cases.some((it) => it.startsWith("_ "))) return refuse(node, "a choice without a default");
    return { code: `match ${this.chosen(node)} {\n${cases.join("\n")}\n}`, type, mode: isBorrowed ? "ref" : "own", optional };
  }

  // Handlers

  /** Whether a function changes what it is given */
  changes(node: Node): boolean {
    if (node.k === "id") node = this.functionOf(node);
    return node.k === "lambda" && !!this.variables.get(node.params[0])?.mutated;
  }

  /** What `Name::method` does with values, as if it had been called */
  named(node: Node, given: Value[]): Node {
    const args = given.map((value): Node => ({ k: "given", l: node.l, t: value.type, value }));
    if (node.n === "new" || node.n === "<init>") return { k: "new", l: node.l, t: node.o!, o: node.o!, sig: node.sig!, args };
    const field = this.program.classes.get(node.o ?? "")?.fields.get(node.n!);
    if (field && node.sig?.length === 0) return { ...node, k: "call", t: field.t!, args: [], of: args[0] };
    if (!node.static && node.of && node.of.s !== "class" && node.of.k !== "type" && `${simple(node.o ?? "")}.${node.n}/${node.sig?.length}` in API) return { ...node, k: "call", t: "void", args };
    const ofGiven = `${simple(node.o ?? "")}.${node.n}/0`;
    if (args.length === 1 && !node.sig?.length && !this.program.classes.has(node.o ?? "") && ofGiven in API) return { ...node, k: "call", t: ofGiven === "StringTag.getValue/0" ? "java.lang.String" : node.t!, sig: [], args: [], of: args[0] };
    const method = this.program.method(node.o ?? "", node.n!, node.sig ?? []) ?? refuse(node, `${simple(node.o ?? "?")}.${node.n} as a function`);
    const call: Node = { ...node, k: "call", t: method.node.t!, sig: method.sig, static: method.node.static, args };
    if (method.node.static || (node.of && node.of.s !== "class" && node.of.k !== "type")) return call;
    return { ...call, of: args[0], args: args.slice(1) };
  }

  /** What a function of one value gives back, as the body of a closure that can fail */
  function(node: Node, given: Value[], result: string, optional = false): string {
    const isAction = result === "void";
    const gives = (it: Node) => (optional ? this.optionalOwned(this.expression(it), it, result) : this.owned(this.expression(it), it, result));
    if (node.k === "id") node = this.functionOf(node);
    if (node.k === "ref") {
      const call = this.named(node, given);
      return this.within(() => (isAction ? `{\n${this.action(call)}\nOk(())\n}` : `Ok(${gives(call)})`));
    }
    if (node.k !== "lambda") return refuse(node, "a function that isn't written here");
    if ((node.params as Node[]).some((it) => !this.variables.has(it))) this.prepare(node, []);
    return this.within(() => {
      (node.params as Node[]).forEach((it, index) => this.parameter(this.variables.get(it)!, given[index]!));
      const target: Target = { label: null, used: false, type: result, optional, inPlace: null };
      this.targets.push(target);
      try {
        if (isAction) return `{\n${node.body.k === "block" ? this.statements(node.body.all) : this.action(node.body)}\nOk(())\n}`;
        if (node.body.k === "block") return `{\n${this.statements(node.body.all)}\n}`;
        return `Ok(${gives(node.body)})`;
      } finally {
        this.targets.pop();
      }
    });
  }

  /** `list.stream().limit(count).map(change).filter(Objects::nonNull)` with any number of changes */
  collected(node: Node, to: string): Value {
    const calls: Node[] = [];
    let of = node;
    for (; of.k === "call" && of.n !== "stream"; of = of.of!) calls.unshift(of);
    if (of.k !== "call" || calls.some((it) => !["limit", "map", "filter"].includes(it.n!))) return refuse(node, "a stream of something that isn't known here");
    const list = simple(of.o ?? "") === "Arrays" ? (of.args as Node[])[0]! : of.of!;
    const isTag = simple(list.t!) === "ListTag";
    if (!isTag && !isArray(list.t!) && !isList(list.t!)) return refuse(node, `a stream of ${simple(list.t!)}`);
    const from = element(list.t!);
    const kind = isTag ? (/(\w+)Tag$/.exec(erased(from))?.[1] ?? refuse(node, "a stream of any tags")) : null;
    const value = this.present(this.expression(list), list, false);
    const isNumber = !isTag && this.kind(from, node) === "copy";
    let code = kind ? `java::${snake(kind)}s(${this.shared(value, list)})` : `${paren(value.code)}.iter()${isNumber ? ".copied()" : ""}`;
    const mapping = calls.findLast((it) => it.n === "map")?.args[0] as Node | undefined;
    const isChanging = kind === "Compound" && !!mapping?.params?.some((it: Node) => this.variables.get(it)?.mutated);
    if (isChanging) code = `java::compounds_mut(${this.changeable(this.expression(list, true), list)})`;
    const isFull = calls.at(-1)?.n === "filter";
    if (isFull) {
      const how = (calls.pop()!.args as Node[])[0]!;
      if (how.k !== "ref" || how.n !== "nonNull") return refuse(node, "a filter of a stream");
    }
    while (calls[0]?.n === "limit") code += `.take(${this.copy((calls.shift()!.args as Node[])[0]!)} as usize)`;
    const last = calls.pop();
    if (!last || last.n !== "map" || calls.some((it) => it.n !== "map")) return refuse(node, "a stream in another order");
    const given: Value = { code: "one", type: from, mode: isNumber ? "place" : isChanging ? "mut" : "ref" };
    const inner = this.within(() => {
      const it = calls.reduce((it, { args }) => {
        const how = (args as Node[])[0]!;
        return how.k === "ref" ? this.expression(this.named(how, [it])) : refuse(node, "more functions in a stream");
      }, given);
      return this.function((last.args as Node[])[0]!, [it], to, isFull);
    });
    const { rust } = this.types(to, node);
    return { code: `${code}.map(|one| ${inner})${isFull ? ".filter_map(Result::transpose)" : ""}.collect::<Result<Vec<${rust}>, Error>>()?`, type: node.t!, mode: "own" };
  }

  /** A function of its own for a lambda whose values are known */
  separate(name: string, parameters: string, lambda: Node, given: Value[], context: string | null): string {
    if (lambda.k === "id") lambda = this.functionOf(lambda);
    if (lambda.k !== "lambda" && lambda.k !== "ref") return refuse(lambda, "a function that isn't written here");
    const before = this.around.context;
    this.around.context = context;
    const target: Target = { label: null, used: false, type: "void", optional: false, inPlace: null };
    this.targets.push(target);
    try {
      return this.within(() => {
        if (lambda.k === "ref") return `fn ${name}(${parameters}) -> Result<(), Error> {\n${this.action(this.named(lambda, given))}\nOk(())\n}`;
        (lambda.params as Node[]).forEach((it, index) => this.parameter(this.variables.get(it)!, given[index]!));
        const code = lambda.body.k === "block" ? this.statements(lambda.body.all) : this.action(lambda.body);
        return `fn ${name}(${parameters}) -> Result<(), Error> {\n${code}\n${/return Ok\(\(\)\);\s*$/.test(code) ? "" : "Ok(())\n"}}`;
      });
    } finally {
      this.targets.pop();
      this.around.context = before;
    }
  }

  /** What a step does with a packet, as a closure that the registry keeps */
  handler(lambda: Node): string {
    const { context } = this.around;
    this.around.context = "context";
    const target: Target = { label: null, used: false, type: "void", optional: false, inPlace: null };
    this.targets.push(target);
    try {
      return this.within(() => {
        const [wrapper] = lambda.params as Node[];
        // One that stands in another method
        if (wrapper && !this.variables.has(wrapper)) this.prepare(lambda, []);
        if (wrapper) this.parameter(this.variables.get(wrapper)!, { code: "wrapper", type: wrapper.t!, mode: "mut" });
        const code = lambda.body.k === "block" ? this.statements(lambda.body.all) : this.action(lambda.body);
        const inside = new Set([...walk(lambda)]);
        // A number or a text that the method around it was given
        const isKept = (it: Value | undefined) => it?.mode === "place" || (this.around.isRegistering && it?.mode === "ref" && isText(it.type));
        const hasGiven = [...inside].some((it) => it.k === "id" && this.variables.has(it) && !inside.has(this.variables.get(it)!.node) && isKept(this.lookup(this.variables.get(it)!) ?? undefined));
        return `${hasGiven ? "move " : ""}|wrapper, context| {\n${code}\n${/return Ok\(\(\)\);\s*$/.test(code) ? "" : "Ok(())\n"}}`;
      });
    } finally {
      this.targets.pop();
      this.around.context = context;
    }
  }

  /** What a function does with what it is given, in a block of its own. `null` for the last one, whose `return` can leave everything. */
  inline(lambda: Node, given: Value[], isLast: boolean): string {
    if (lambda.k === "id") lambda = this.functionOf(lambda);
    if (lambda.k !== "lambda") return refuse(lambda, "a handler that isn't written here");
    return this.within(() => {
      (lambda.params as Node[]).forEach((it, index) => this.parameter(this.variables.get(it)!, given[index]!));
      const outer = this.targets.at(-1)!;
      const target: Target = isLast ? outer : { label: `'handler${++this.labels}`, used: false, type: "void", optional: false, inPlace: null };
      this.targets.push(target);
      const code = lambda.body.k === "block" ? this.statements(lambda.body.all) : this.action(lambda.body);
      this.targets.pop();
      return target.used && target.label ? `${target.label}: {\n${code}\n}` : code;
    });
  }
}
