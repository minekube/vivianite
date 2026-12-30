/** Takes out of the Java what never happens here: we are always at the side of the client, and nobody has changed the settings */

import { type Node, simple } from "./tree.ts";

/** Whether nothing that stands behind this happens */
export const leaves = (node: Node | undefined): boolean => {
  if (!node) return false;
  if (node.k === "block") return node.all.length > 0 && leaves(node.all.at(-1));
  if (node.k === "if") return !!node.else && leaves(node.then) && leaves(node.else);
  return ["return", "throw", "break", "continue"].includes(node.k);
};

type Setting = (node: Node) => string | number | boolean | null;

const isConstant = (node: Node): node is Node & { c: boolean } => typeof node.c === "boolean";

const NOT_NODES = new Set(["sig", "generics", "interfaces", "overrides"]);

/** Changes a method in its place. `setting` gives the value of a call that asks for one, and `null` for all others. */
export const prune = (root: Node, setting: Setting) => {
  const literal = (at: Node, c: string | number | boolean): Node => ({ k: "lit", l: at.l, t: at.t ?? "boolean", c });

  const expression = (node: Node): Node => {
    if (node.k === "call") {
      const of = simple(node.o ?? "");
      if (of === "UserConnection" && node.n === "isClientSide") return literal(node, true);
      if (of === "UserConnection" && node.n === "isServerSide") return literal(node, false);
      const it = setting(node);
      return it === null ? node : literal(node, it);
    }
    if (node.c !== undefined) return node;
    if (node.k === "un" && node.op === "!" && isConstant(node.a)) return literal(node, !node.a.c);
    if (node.k === "bin" && (node.op === "&&" || node.op === "||")) {
      const wins = node.op === "||";
      if (isConstant(node.a)) return node.a.c === wins ? node.a : node.b;
      // What is in front still has to happen if the other one decides
      if (isConstant(node.b) && node.b.c !== wins) return node.a;
    }
    if (node.k === "cond" && isConstant(node.if)) return node.if.c ? node.a : node.b;
    return node;
  };

  const chosen = (it: Node): Node | undefined => (it.k === "if" && isConstant(it.if) ? (it.if.c ? it.then : it.else) : it);

  const statements = (all: Node[]): Node[] => {
    const out: Node[] = [];
    for (const it of all) {
      const flat = chosen(it);
      if (!flat || flat.k === "nothing") continue;
      out.push(...(flat !== it && flat.k === "block" ? statements(flat.all) : [flat]));
      if (leaves(out.at(-1))) break;
    }
    return out;
  };

  const visit = (node: Node): Node => {
    for (const [key, it] of Object.entries(node)) {
      if (it === null || typeof it !== "object" || NOT_NODES.has(key)) continue;
      node[key] = Array.isArray(it) ? it.map((one: unknown) => (one !== null && typeof one === "object" ? visit(one as Node) : one)) : visit(it as Node);
    }
    if (Array.isArray(node.all)) node.all = statements(node.all as Node[]);
    for (const key of ["then", "else", "body"]) {
      const it = node[key] as Node | undefined;
      if (it && chosen(it) !== it) node[key] = chosen(it) ?? { k: "block", l: it.l, all: [] };
    }
    if (node.k === "if" && node.else?.k === "block" && node.else.all.length === 0) node.else = undefined;
    return expression(node);
  };
  visit(root);
};
