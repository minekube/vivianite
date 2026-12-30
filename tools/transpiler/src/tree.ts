/** The source of Via as java/TreeWriter.java writes it: trees that know their types. */

/** A piece of Java. `k` is its kind and `l` its line, the rest depends on the kind. */
export interface Node {
  k: string;
  l: number;
  /** The type of an expression or a variable */
  t?: string;
  /** The value of a constant */
  c?: string | number | boolean;
  /** Its name */
  n?: string;
  /** The class that declares what is used */
  o?: string;
  /** What kind of thing a name stands for */
  s?: string;
  sig?: string[];
  static?: boolean;
  nullable?: boolean;
  // Everything else is a child or a list of them
  [child: string]: any;
}

export interface Method {
  id: string;
  of: Class;
  node: Node;
  name: string;
  sig: string[];
}

export interface Class {
  name: string;
  /** With the names of the classes around it, `Outer.Inner` */
  simple: string;
  file: string;
  node: Node;
  outer: Class | null;
  methods: Method[];
  fields: Map<string, Node>;
  /** Has what the class above it has */
  isFlat?: boolean;
}

const STORABLE = "com.viaversion.viaversion.api.connection.StorableObject";

/** Takes away the arguments of a type */
export const erased = (type: string) => type.replace(/<.*>/, "");

/** The name without its package */
export const simple = (type: string) => erased(type).replace(/^(?:[a-z_][\w]*\.)+(?=[A-Z])/, "");

export const parts = (node: Node): Node[] =>
  Object.entries(node).flatMap(([key, it]) =>
    key === "interfaces" || key === "generics" || key === "loops" || key === "handled" || key === "sig" || key === "overrides" || it === null || typeof it !== "object" ? [] : Array.isArray(it) ? it : [it as Node]);

/** Everything in a tree, what is outside first */
export function* walk(node: Node): Generator<Node> {
  yield node;
  for (const part of parts(node)) yield* walk(part);
}

export class Program {
  readonly classes = new Map<string, Class>();

  constructor(lines: string) {
    for (const line of lines.split("\n")) {
      if (line === "") continue;
      const { file, class: node } = JSON.parse(line) as { file: string; class: Node };
      this.add(node, file, null);
    }
    for (const it of this.classes.values()) this.flatten(it);
  }

  /**
   * An object that is kept for a connection gets the fields and methods of the class above it, as if they stood in its own: we have no
   * classes below others.
   */
  private flatten(it: Class) {
    const above = this.above(it);
    if (it.isFlat || it.node.kind !== "class" || !above || above.name.endsWith("Base") || !this.is(it.name, STORABLE) || it.name.includes("Rewriter")) return;
    this.flatten(above);
    it.isFlat = true;
    const names = new Set([...this.family(above.name)].filter((one) => one.node.kind === "class").map((one) => one.name));
    const own = (node: Node) => {
      for (const one of walk(node)) {
        const isOurs = !one.of || one.of.n === "this" || erased(one.of.t ?? "") === it.name;
        if (one.o && names.has(erased(one.o)) && isOurs) one.o = it.name;
        if (one.n === "this" && names.has(erased(one.t ?? ""))) one.t = it.name;
      }
    };
    for (const [name, field] of above.fields) if (!field.static && !it.fields.has(name)) it.fields.set(name, structuredClone(field));
    for (const method of above.methods) {
      if (method.name === "<init>" || method.node.static || it.methods.some((one) => one.name === method.name && one.sig.join() === method.sig.join())) continue;
      it.methods.push({ id: `${it.name}.${method.name}(${method.sig.join(",")})`, of: it, node: structuredClone(method.node), name: method.name, sig: method.sig });
    }
    const folder = it.file.replace(/[^/]*\/[^/]*$/, "");
    for (const one of this.classes.values()) if (one.file.startsWith(folder) && !one.outer) for (const member of one.node.members as Node[]) own(member);
    for (const method of it.methods) own(method.node);
  }

  private add(node: Node, file: string, outer: Class | null) {
    const it: Class = { name: node.n!, simple: simple(node.n!), file, node, outer, methods: [], fields: new Map() };
    this.classes.set(it.name, it);
    for (const member of node.members as Node[]) {
      if (member.k === "class") this.add(member, file, it);
      if (member.k === "method") it.methods.push({ id: `${it.name}.${member.n}(${member.sig!.join(",")})`, of: it, node: member, name: member.n!, sig: member.sig! });
      if (member.k === "var") it.fields.set(member.n!, member);
      if (member.k !== "class") this.name(member, file, it);
    }
  }

  /** Gives a class without a name one, so that it can be found like all others */
  private name(node: Node, file: string, outer: Class) {
    for (const it of walk(node)) {
      if (it.k !== "new" || !it.body || it.body.n !== "") continue;
      it.body.n = `${outer.name}.At${it.l}`;
      it.t = it.o = it.body.n;
      this.add(it.body, file, outer);
    }
  }

  /** The class above, if we have its source */
  above(it: Class): Class | null {
    return this.classes.get(erased(it.node.super ?? "")) ?? null;
  }

  /** Whether a type is a class or below it */
  is(type: string, wanted: string): boolean {
    for (let it: string | undefined = erased(type); it !== undefined;) {
      if (it === wanted) return true;
      const known: Class | undefined = this.classes.get(it);
      if (known?.node.interfaces?.some((above: string) => this.is(above, wanted))) return true;
      it = known?.node.super === undefined ? undefined : erased(known.node.super);
    }
    return false;
  }

  /** All above a class whose source we have, with itself and the interfaces, in the order in which Java looks for a method */
  *family(name: string): Generator<Class> {
    const interfaces: string[] = [];
    for (let it = this.classes.get(erased(name)) ?? null; it !== null; it = this.above(it)) {
      yield it;
      interfaces.push(...it.node.interfaces);
    }
    for (const it of interfaces) yield* this.family(it);
  }

  method(owner: string, name: string, sig: string[]): Method | null {
    let abstract: Method | null = null;
    for (const it of this.family(owner)) {
      const found = it.methods.find((method) => method.name === name && method.sig.join() === sig.join()) ??
        // Something more exact stands for a parameter of a type
        this.only(it.methods.filter((method) => method.name === name && method.sig.length === sig.length && method.node.overrides?.length > 0));
      if (found?.node.body) return found;
      abstract ??= found ?? null;
    }
    return abstract;
  }

  private only<T>(all: T[]): T | undefined {
    return all.length === 1 ? all[0] : undefined;
  }

  private readonly lower = new Map<string, Class[]>();

  /** The classes right below one */
  below(name: string): Class[] {
    if (this.lower.size === 0) {
      for (const it of this.classes.values()) for (const above of [it.node.super, ...it.node.interfaces]) {
        if (above) this.lower.set(erased(above), [...(this.lower.get(erased(above)) ?? []), it]);
      }
    }
    return this.lower.get(name) ?? [];
  }

  /** Whether a class below has its own idea of a method */
  isOverridden(method: Method): boolean {
    const open = [...this.below(method.of.name)];
    for (const it of open) {
      if (it.methods.some((other) => other.name === method.name && other.sig.length === method.sig.length)) return true;
      open.push(...this.below(it.name));
    }
    return false;
  }

  /** What stands for `name` of a class above when it is seen from a type, `Type<Integer>` for `VarIntType` */
  argumentsOf(type: string, name: string): string[] | null {
    const given = typeArguments(type);
    if (erased(type) === name) return given;
    const it = this.classes.get(erased(type));
    if (!it) return null;
    const parameters = (it.node.generics ?? []) as string[];
    for (const above of [it.node.super, ...it.node.interfaces]) {
      if (!above) continue;
      const found = this.argumentsOf(above, name);
      // A parameter can be inside of another type, `Holder<T>`
      if (found) return found.map((one) => one.replace(/(?<![\w.])[A-Z]\w*(?![\w.])/g, (name) => (parameters.includes(name) ? (given[parameters.indexOf(name)] ?? name) : name)));
    }
    return null;
  }
}

/** `Map<K,V>` gives `[K, V]` */
export const typeArguments = (type: string): string[] => {
  const inside = /<(.*)>$/.exec(type)?.[1];
  if (inside === undefined) return [];
  const all: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i <= inside.length; i++) {
    const it = inside[i];
    if (it === "<") depth++;
    else if (it === ">") depth--;
    else if ((it === "," && depth === 0) || it === undefined) {
      all.push(inside.slice(start, i));
      start = i + 1;
    }
  }
  return all.map((it) => it.trim().replace(/^capture\s*of\s*/, "").replace(/^\?\s*(extends|super)\s*/, "").replace(/^\?$/, "java.lang.Object"));
};
