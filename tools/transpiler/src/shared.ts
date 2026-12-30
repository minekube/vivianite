/**
 * What Via registers for all steps in a range of versions, `DefaultRegistrations` in Java. Which versions a step stands between is known here, so
 * each step gets just the registrations that it has: nothing is looked for when it starts.
 */

import type { Body, Value } from "./body.ts";
import { refuse, Refused } from "./body.ts";
import { type Class, erased, type Method, type Node, simple, walk } from "./tree.ts";
import type { Vivianite } from "./world.ts";

const VIA = "com.viaversion.viaversion.";
const DEFAULTS = `${VIA}protocol.shared_registration.def.DefaultRegistrations`;
const CONTEXT = `${VIA}protocol.shared_registration.RegistrationContext`;
const VERSION = `${VIA}api.protocol.version.ProtocolVersion`;
const PACKET = `${VIA}api.protocol.packet.PacketType`;

interface Group {
  min: string;
  max: string | null;
  /** What gives the second parameter of the action */
  selector: Node | null;
  action: Node;
}

/** What stands for a variable of Java here: the context of the registration, a class of the step or nothing */
type Bound = "context" | "nothing" | Value;

export interface Registering {
  /** The class of a rewriter of the step, `null` if it has none */
  rewriter: (getter: string) => Value | null;
  /** The packet with this name in what the step gets */
  packet: (name: string, state: string, direction: string) => string | null;
  /** Says that something isn't translated and gives the text for it */
  note: (error: Refused, of: Class) => string;
  hasData: boolean;
}

const strip = (node: Node): Node => (node.k === "cast" || node.k === "paren" ? strip(node.a) : node);

export class Shared {
  private readonly groups: Group[] = [];
  private readonly order: string[];
  /** Client and server of each protocol */
  readonly versions = new Map<string, [string, string]>();

  constructor(private readonly world: Vivianite) {
    const { program } = world;
    this.order = [...program.classes.get(VERSION)!.fields.values()].filter((it) => it.static && it.t === VERSION && it.init?.n === "register").map((it) => it.n!);
    for (const it of program.classes.values()) for (const method of it.methods) {
      if (!/^registerProtocols$|^init$|^load/.test(method.name) || !method.node.body) continue;
      for (const node of walk(method.node.body)) {
        if (node.k !== "call" || node.n !== "registerProtocol" || node.args.length !== 3 || node.args[0].k !== "new") continue;
        const [client, server] = [node.args[1], node.args[2]].map((one: Node) => (one.k === "sel" ? [one] : (one.args as Node[]))).map((all) => all.map((one) => one.n!));
        this.versions.set(erased(node.args[0].t), [client!.sort((a, b) => this.at(a) - this.at(b)).at(-1)!, server![0]!]);
      }
    }
    const apply = program.classes.get(DEFAULTS)!.methods.find((it) => it.name === "apply")!;
    const chain: Node[] = [];
    for (let it: Node | undefined = apply.node.body.all[0].a; it?.k === "call"; it = it.of) chain.unshift(it);
    const isVersion = (it: Node) => it.t === VERSION;
    for (const it of chain) {
      if (["defaultRegistrations", "registrations", "register"].includes(it.n!)) continue;
      const args = it.args as Node[];
      const action = args.at(-1)!;
      const [first, second] = args.filter(isVersion).map((one) => one.n!);
      const selector = args.length > 1 && !isVersion(args[0]!) ? args[0]! : null;
      if (it.n === "since") this.groups.push({ min: first!, max: null, selector, action });
      else if (it.n === "range") this.groups.push({ min: first!, max: second!, selector, action });
      else if (it.n === "ranges") {
        const parts: Node[] = [];
        for (let one: Node | undefined = action.body.k === "block" ? action.body.all[0].a : action.body; one?.k === "call"; one = one.of) parts.unshift(one);
        let min = first!;
        for (const one of parts) {
          const max = one.n === "to" ? one.args[0].n as string : one.n === "since" ? null : refuse(one, `ranges with ${one.n}`);
          this.groups.push({ min, max, selector, action: one.args.at(-1) });
          min = max!;
        }
      } else refuse(it, `registrations with ${it.n}`);
    }
    for (const it of this.groups) if (it.action.k !== "ref") refuse(it.action, "a registration without a name");
    // Java sorts them by their beginning too, and keeps the order of what begins at the same
    this.groups.sort((a, b) => this.at(a.min) - this.at(b.min));
  }

  /** Where a version stands in the order of all of them */
  private at(version: string): number {
    const at = this.order.indexOf(version);
    if (at < 0) throw new Error(`No version is called ${version}`);
    return at;
  }

  /** The code that registers everything for a step */
  write(protocol: Class, body: Body, step: Registering): string[] {
    const versions = this.versions.get(protocol.name);
    if (!versions) return [];
    const [client, server] = versions.map((it) => this.at(it)) as [number, number];
    const lines: string[] = [];
    for (const group of this.groups) {
      if (this.at(group.min) > server || (group.max && server >= this.at(group.max))) continue;
      new Group_(this.world, body, step, protocol, {
        isAdded: Math.min(client, server) >= this.at(group.min), isRemoved: group.max !== null && Math.max(client, server) >= this.at(group.max),
      }, lines).run(group);
    }
    return lines;
  }
}

class Group_ {
  constructor(
    private readonly world: Vivianite,
    private readonly body: Body,
    private readonly step: Registering,
    private readonly protocol: Class,
    private readonly bounds: { isAdded: boolean; isRemoved: boolean },
    private readonly lines: string[],
  ) {}

  private method(ref: Node): Method {
    return this.world.program.method(ref.o!, ref.n!, ref.sig!) ?? refuse(ref, `${simple(ref.o!)}.${ref.n}`);
  }

  run({ selector, action }: Group) {
    const given: Bound[] = ["context"];
    if (selector) {
      const getter = this.method(selector).node.body.all[0].a as Node;
      const value = this.value(getter, new Map([["ctx", "context"]]));
      if (value === "nothing") return;
      given.push(value);
    }
    this.call(this.method(action), given);
  }

  private call(method: Method, given: Bound[]) {
    if (method.of.simple === "ConfigurationRegistrations") {
      if (this.bounds.isAdded) this.lines.push("crate::shared::configuration_state_switching(registry);");
      return;
    }
    const names = new Map((method.node.params as Node[]).map((it, index) => [it.n!, given[index]!]));
    this.statements(method.node.body.all, names, method);
  }

  /** `false` if nothing after it happens */
  private statements(all: Node[], names: Map<string, Bound>, method: Method): boolean {
    for (const it of all) {
      if (it.k === "return") return false;
      if (it.k === "block") {
        if (!this.statements(it.all, names, method)) return false;
      } else if (it.k === "var") names.set(it.n!, this.value(it.init, names));
      else if (it.k === "if") {
        const condition = this.truth(it.if, names);
        const chosen: Node | undefined = condition === false ? it.else : it.then;
        const before = this.lines.length;
        if (typeof condition === "string" && it.else) refuse(it, "a condition of a registration");
        const goesOn = !chosen || this.statements([chosen], names, method);
        if (typeof condition === "string") this.lines.splice(before, Infinity, `if ${condition} {\n${this.lines.slice(before).join("\n")}\n}`);
        else if (!goesOn) return false;
      } else if (it.k === "do" && it.a.k === "call") this.registration(it.a, names, method);
      else refuse(it, "a statement of a registration");
    }
    return true;
  }

  private registration(it: Node, names: Map<string, Bound>, method: Method) {
    if (it.o !== CONTEXT) {
      if (it.static) return this.call(this.method(it), (it.args as Node[]).map((one) => this.value(one, names)));
      this.attempt(it, null, () => this.body.expression(this.bound(it, names, null)).code, method);
      return;
    }
    const [type, action, ...markers] = it.args as [Node, Node, ...Node[]];
    for (const one of markers) {
      if (one.n === "ADDED_AT_MIN" ? !this.bounds.isAdded : one.n === "REMOVED_AT_MAX" ? this.bounds.isRemoved : refuse(one, "a bound of a packet")) return;
    }
    const direction = it.n!.startsWith("client") ? "Clientbound" : "Serverbound";
    const known = this.world.known.packets.get(simple(type.o!));
    const state = known ? this.world.known.sets.get(known)!.state : /Configuration/.test(type.o!) ? "Configuration" : "Play";
    const packet = this.step.packet(type.n!, state, direction) ?? refuse(type, `the packet ${type.n}`);
    const value: Node = { k: "given", l: type.l, n: type.n!, t: PACKET, value: { code: packet, type: PACKET, mode: "own" } };
    this.attempt(it, packet, () => {
      if (action.k === "lambda") return this.body.expression(this.bound(action.body, names, new Map([[(action.params as Node[])[0]!.n!, value]]))).code;
      if (action.k !== "ref") return refuse(action, "a registration that is neither a method nor a function");
      const of = this.bound(action.of, names, null);
      if (it.n!.endsWith("Handler")) return `registry.register(${packet}, ${this.world.handler(this.body, { ...action, of }, type.n!)})`;
      return this.body.expression({ ...action, k: "call", t: "void", of, args: [value] }).code;
    }, method);
  }

  private attempt(at: Node, packet: string | null, action: () => string, method: Method) {
    try {
      const code = action();
      if (code !== "") this.lines.push(`${code};`);
    } catch (error) {
      if (!(error instanceof Refused)) throw error;
      const text = JSON.stringify(this.step.note(error, method.of));
      this.lines.push(packet === null ? `registry.refuse(${text});` : `registry.register(${packet}, |_, _| Err(ErrorKind::NotPorted(${text}).into()));`);
    }
  }

  /** With the classes of the step in the place of variables */
  private bound(node: Node, names: Map<string, Bound>, more: Map<string, Node> | null): Node {
    if (node.k === "id" && more?.has(node.n!)) return more.get(node.n!)!;
    if (node.k === "id" && names.has(node.n!) && node.s !== "field") {
      const value = names.get(node.n!)!;
      return typeof value === "string" ? refuse(node, `a ${value} of a registration`) : { k: "given", l: node.l, t: value.type, value };
    }
    if (node.k === "call" && (node.o === CONTEXT || (node.of?.k === "call" && node.of.o === CONTEXT))) {
      const value = this.value(node, names);
      return typeof value === "string" ? refuse(node, `a ${value} of a registration`) : { k: "given", l: node.l, t: value.type, value };
    }
    return Object.fromEntries(Object.entries(node).map(([key, it]) => {
      const inner = (one: unknown) => (one !== null && typeof one === "object" && "k" in one ? this.bound(one as Node, names, more) : one);
      return [key, Array.isArray(it) ? it.map(inner) : inner(it)];
    })) as Node;
  }

  private value(node: Node, names: Map<string, Bound>): Bound {
    node = strip(node);
    if (node.k === "id" && names.has(node.n!)) return names.get(node.n!)!;
    if (node.k === "call" && node.n === "protocol" && node.o === CONTEXT) return { code: "RULES", type: this.protocol.name, mode: "symbol", symbol: "protocol" };
    if (node.k === "call" && node.of?.k === "call" && node.of.n === "protocol") {
      if (node.n === "getMappingData") return this.step.hasData ? { code: "RULES", type: node.t!, mode: "symbol", symbol: "data" } : "nothing";
      return this.step.rewriter(node.n!) ?? "nothing";
    }
    if (node.k === "new") return this.body.expression(this.bound(node, names, null));
    return refuse(node, "a value of a registration");
  }

  /** Text if it depends on the data */
  private truth(node: Node, names: Map<string, Bound>): boolean | string {
    node = strip(node);
    const isNull = (it: Node) => it.k === "lit" && it.c === undefined;
    if (node.k === "un" && node.op === "!") {
      const it = this.truth(node.a, names);
      return typeof it === "string" ? `!${it}` : !it;
    }
    if (node.k === "bin" && (node.op === "==" || node.op === "!=") && isNull(node.b)) return (this.value(node.a, names) === "nothing") === (node.op === "==");
    if (node.k === "bin" && (node.op === "&&" || node.op === "||")) {
      const all = [this.truth(node.a, names), this.truth(node.b, names)];
      const wins = node.op === "||";
      if (all.includes(wins)) return wins;
      const open = all.filter((it) => typeof it === "string");
      return open.length === 0 ? !wins : open.join(` ${node.op} `);
    }
    if (node.k === "is") {
      const value = this.value(node.a, names);
      if (typeof value === "string" || !this.world.program.is(value.type, erased(node.pattern?.t ?? node.type))) return false;
      if (node.pattern) names.set(node.pattern.n, value);
      return true;
    }
    if (node.k === "call" && node.n === "isIntIdIdentity") return "rewriter::command::has_same_arguments(RULES)";
    return refuse(node, "a condition of a registration");
  }
}
