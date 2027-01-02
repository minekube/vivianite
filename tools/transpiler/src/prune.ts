/** Takes out of the Java what never happens here: we are always at the side of the client, and nobody has changed the settings */

import { type Node, simple, walk } from "./tree.ts";

/** Whether nothing that stands behind this happens */
export const leaves = (node: Node | undefined): boolean => {
  if (!node) return false;
  if (node.k === "block") return node.all.length > 0 && leaves(node.all.at(-1));
  if (node.k === "if") return !!node.else && leaves(node.then) && leaves(node.else);
  return ["return", "throw", "break", "continue"].includes(node.k);
};

const isLog = (it: Node) => it.k === "do" && it.a.k === "call" && /^(Protocol)?Logger$/.test(simple(it.a.o ?? "")) && /^(log|info|warning|severe|fine)$/.test(it.a.n!);

/** `undefined` is Java's null, and `null` something else than a setting */
type Setting = (node: Node) => string | number | boolean | undefined | null;

/**
 * What only a program at the side of the player has, which signs messages with the account it is logged in with, and what it gives the
 * steps for that, and names of worlds that another plugin chooses. We never have one.
 */
const isNeverThere = (node: Node | undefined): boolean =>
  node?.k === "call" && node.n === "get" && /^(UserConnection|ViaProviders)$/.test(simple(node.o ?? "")) && /^(ChatSession1_\w+|SignableCommandArgumentsProvider|WorldIdentifiers)$/.test(simple(node.t ?? ""));

const isNull = (it: Node): boolean => it.k === "lit" && it.c === undefined;

const isConstant = (node: Node): node is Node & { c: boolean } => typeof node.c === "boolean";

const NOT_NODES = new Set(["sig", "generics", "interfaces", "overrides"]);

/** `if (it != null || (it = something) != null)`, where it gets the other value only if it has none */
const otherwise = (test: Node): { name: Node; to: Node } | null => {
  if (test.k !== "bin" || test.op !== "||") return null;
  const [first, last] = [test.a as Node, test.b as Node];
  const isThere = (it: Node) => it.k === "bin" && it.op === "!=" && isNull(it.b);
  if (!isThere(first) || !isThere(last) || first.a.k !== "id" || last.a.k !== "assign" || last.a.op || last.a.a.k !== "id" || last.a.a.n !== first.a.n) return null;
  return { name: first.a, to: last.a };
};

/** `T it; if (other || (it = something) == null) return;` is a check for each, and in between it gets its value */
export const splitChecks = (root: Node) => {
  for (const block of walk(root)) {
    if (!Array.isArray(block.all) || (block.k !== "block" && block.k !== "case")) continue;
    for (let index = 1; index < block.all.length; index++) {
      const [before, it] = [block.all[index - 1], block.all[index]] as [Node, Node];
      const again = it.k === "if" ? otherwise(it.if) : null;
      if (again) {
        const { name, to } = again;
        block.all.splice(index, 1, { k: "if", l: it.l, if: { ...it.if.a, op: "==" }, then: { k: "do", l: it.l, a: to } } as unknown as Node, { ...it, if: { ...it.if.b, a: name } } as Node);
        index++;
        continue;
      }
      if (before.k !== "var" || before.init || it.k !== "if" || it.else || !leaves(it.then) || it.if.k !== "bin" || it.if.op !== "||") continue;
      const last = it.if.b as Node;
      const given = last.k === "bin" && last.op === "==" && isNull(last.b) && last.a.k === "assign" && !last.a.op && last.a.a.k === "id" && last.a.a.n === before.n ? (last.a as Node) : null;
      if (!given) continue;
      const first = { ...it, if: it.if.a } as Node;
      const second = { ...it, if: { ...last, a: given.a }, then: structuredClone(it.then) } as Node;
      block.all.splice(index - 1, 2, first, { ...before, init: given.b }, second);
      index++;
    }
  }
};

/** Changes a method in its place. `setting` gives the value of a call that asks for one, and `null` for all others. */
export const prune = (root: Node, setting: Setting) => {
  const missing = new Set([...walk(root)].filter((it) => it.k === "var" && isNeverThere(it.init)).map((it) => it.n));
  const isMissing = (it: Node) => (it.k === "id" && missing.has(it.n)) || isNeverThere(it);

  /** `boolean isShown = config.isShown()`, for a setting that is known */
  const settled = new Map<string, string | number | boolean | undefined>();
  const isSettled = (it: Node) => it.k === "var" && it.t === "boolean" && !!it.init && isConstant(it.init) && !assigned.has(it.n);
  const assigned = new Set([...walk(root)].filter((it) => it.k === "assign" && it.a.k === "id").map((it) => it.a.n));

  const literal = (at: Node, c: string | number | boolean | undefined): Node => ({ k: "lit", l: at.l, t: at.t ?? "boolean", c });

  const expression = (node: Node): Node => {
    if (node.k === "call") {
      const of = simple(node.o ?? "");
      if (of === "UserConnection" && node.n === "isClientSide") return literal(node, true);
      if (of === "UserConnection" && node.n === "isServerSide") return literal(node, false);
      if (/^ViaManager/.test(of) && node.n === "isDebug") return literal(node, false);
      if (of === "ConnectionData" && node.n === "needStoreBlocks") return literal(node, true);
      if (of === "UserConnection" && node.n === "has" && /ChatSession1_/.test(JSON.stringify(node.args[0]))) return literal(node, false);
      const it = setting(node);
      return it === null ? node : literal(node, it);
    }
    // Blocks know their neighbours from the packets of the server, there is no other way to ask for them
    if (node.k === "is" && simple(node.type ?? "") === "PacketBlockConnectionProvider") return literal(node, true);
    if (node.c !== undefined) return node;
    if (node.k === "id" && node.s !== "field" && node.t === "boolean" && settled.has(node.n!)) return literal(node, settled.get(node.n!));
    // Whether something was logged already. We don't.
    if ((node.k === "id" || node.k === "sel") && node.n === "warned" && node.t === "boolean") return literal(node, true);
    if (node.k === "un" && node.op === "!" && isConstant(node.a)) return literal(node, !node.a.c);
    if (node.k === "bin" && (node.op === "==" || node.op === "!=") && ((isMissing(node.a) && isNull(node.b)) || (isMissing(node.b) && isNull(node.a)))) return literal(node, node.op === "==");
    if (node.k === "bin" && (node.op === "&&" || node.op === "||")) {
      const wins = node.op === "||";
      if (isConstant(node.a)) return node.a.c === wins ? node.a : node.b;
      // What is in front still has to happen if the other one decides
      if (isConstant(node.b) && node.b.c !== wins) return node.a;
      if (isConstant(node.b) && ![...walk(node.a)].some((it) => ["call", "assign", "new", "un"].includes(it.k))) return node.b;
    }
    if (node.k === "cond" && isConstant(node.if)) return node.if.c ? node.a : node.b;
    return node;
  };

  const chosen = (it: Node): Node | undefined => (it.k === "if" && isConstant(it.if) ? (it.if.c ? it.then : it.else) : it);

  /**
   * `wrapper.write(TYPE, items); for (...) items[i] = change(items[i]);`: Java writes the same list that it changes afterwards. As nothing
   * else happens to the packet in between, it is changed first here and written then.
   */
  const isChangeOf = (loop: Node, write: Node): boolean => {
    const [call, list] = [write.a as Node, write.a?.args?.[1] as Node | undefined];
    if (write.k !== "do" || call.k !== "call" || call.n !== "write" || simple(call.o ?? "") !== "PacketWrapper" || list?.k !== "id" || loop.k !== "for") return false;
    const all: Node[] = loop.body.k === "block" ? loop.body.all : [loop.body];
    const own = [...walk(loop)].filter((it) => it.k === "call" && simple(it.o ?? "") === "PacketWrapper");
    return own.every((it) => it.n === "user") && all.length > 0
      && all.every((it) => it.k === "do" && it.a.k === "assign" && it.a.a.k === "at" && it.a.a.a.k === "id" && it.a.a.a.n === list.n);
  };

  /** `items = wrapper.passthrough(TYPE); for (...) items[i] = change(items[i]);`: read, changed and written is the same */
  const isPassedAndChanged = (read: Node, loop: Node): boolean => {
    if (read.k !== "var" || read.init?.k !== "call" || read.init.n !== "passthrough" || simple(read.init.o ?? "") !== "PacketWrapper") return false;
    if (/^(int|long|byte|short|float|double|boolean)\[]$/.test(read.t ?? "")) return false;
    return isChangeOf(loop, { k: "do", l: read.l, a: { ...read.init, n: "write", args: [...read.init.args, { k: "id", l: read.l, n: read.n }] } });
  };

  /**
   * `a = wrapper.passthroughAndMap(..); b = wrapper.passthroughAndMap(..); change(a); change(b);`: two parts of a packet can't be changed
   * at the same time here, but one after the other is the same.
   */
  const isOfFirst = (first: Node, second: Node, change: Node): boolean => {
    const isPart = (it: Node) => it.k === "var" && it.init?.k === "call" && it.init.n === "passthroughAndMap" && simple(it.init.o ?? "") === "PacketWrapper";
    if (!isPart(first) || !isPart(second) || change.k !== "do" || change.a.k !== "call") return false;
    const names = [...walk(change)].filter((it) => it.k === "id").map((it) => it.n);
    return names.includes(first.n) && !names.includes(second.n) && [...walk(change)].every((it) => it.k !== "call" || simple(it.o ?? "") !== "PacketWrapper" || it.n === "user");
  };

  /**
   * `item = wrapper.passthroughAndMap(..); if (..) wrapper.set(..); change(item);`: what is set is another part, so it can also be set first.
   */
  const isSetBeside = (part: Node, set: Node): boolean => {
    if (part.k !== "var" || part.init?.k !== "call" || part.init.n !== "passthroughAndMap" || simple(part.init.o ?? "") !== "PacketWrapper" || set.k !== "if" || set.else) return false;
    const typeOf = (it: Node | undefined) => it?.k === "sel" ? it.n : undefined;
    const [written, inside] = [typeOf(part.init.args[1]), [...walk(set)]];
    return written !== undefined && inside.some((it) => it.k === "call") && inside.every((it) => !(it.k === "id" && it.n === part.n) && it.k !== "return" &&
      (it.k !== "call" || simple(it.o ?? "") !== "PacketWrapper" || (it.n === "set" && typeOf(it.args[0]) !== undefined && typeOf(it.args[0]) !== written)));
  };

  /**
   * `tag.put("list", list); for (it : list) change(it);`: Java puts a list into a tag and changes it there. As the loop doesn't look at
   * the tag, it can also be changed first.
   */
  const isPutOf = (put: Node, loop: Node): boolean => {
    const call = put.a as Node;
    if (put.k !== "do" || call.k !== "call" || call.n !== "put" || simple(call.o ?? "") !== "CompoundTag" || call.args[1]?.k !== "id" || !call.of) return false;
    if (loop.k !== "each" || loop.in.k !== "id" || !simple(loop.in.t ?? "").startsWith("ListTag")) return false;
    const used = new Set([...walk(call.of)].filter((it) => it.k === "id").map((it) => it.n));
    const inside = [...walk(loop.body)];
    return inside.some((it) => it.k === "call" && /^(put|remove|set)/.test(it.n!)) && inside.every((it) => it.k !== "return" && !(it.k === "id" && used.has(it.n)));
  };

  const statements = (all: Node[]): Node[] => {
    const out: Node[] = [];
    for (const it of all) {
      const flat = chosen(it);
      if (!flat || flat.k === "nothing" || isLog(flat) || (flat.k === "var" && isNeverThere(flat.init)) || isSettled(flat)) continue;
      const last = out.at(-1);
      if (last && isPassedAndChanged(last, flat)) {
        const write: Node = { k: "do", l: last.l, a: { ...last.init, n: "write", t: "void", sig: [...last.init.sig, "java.lang.Object"], args: [...last.init.args, { k: "id", l: last.l, n: last.n, t: last.t ?? last.init.t }] } };
        out.push({ ...last, init: { ...last.init, n: "read" } }, flat, write);
        out.splice(-4, 1);
        continue;
      }
      out.push(...(flat !== it && flat.k === "block" ? statements(flat.all) : [flat]));
      if (out.length > 1 && isChangeOf(out.at(-1)!, out.at(-2)!)) out.push(...out.splice(-2).reverse());
      if (out.length > 1 && isSetBeside(out.at(-2)!, out.at(-1)!)) out.push(...out.splice(-2).reverse());
      if (out.length > 1 && isPutOf(out.at(-2)!, out.at(-1)!)) out.push(...out.splice(-2).reverse());
      if (out.length > 2 && isOfFirst(out.at(-3)!, out.at(-2)!, out.at(-1)!)) out.push(...out.splice(-2).reverse());
      if (leaves(out.at(-1))) break;
    }
    return out;
  };

  /** `Wider name = user.get(Narrower.class)`: what is kept is told by its own class, so all that is done with it is done with that one */
  const narrow = (all: Node[]) => {
    for (const it of all) {
      if (it.k !== "var" || it.init?.k !== "call" || it.init.n !== "get" || simple(it.init.o ?? "") !== "UserConnection" || !it.t || it.t === it.init.t) continue;
      const [wider, own] = [it.t, it.init.t];
      it.t = own;
      for (const one of all.flatMap((other) => [...walk(other)])) {
        if (one.k === "id" && one.n === it.n && one.t === wider) one.t = own;
        if (one.k === "call" && one.o === wider && one.of?.k === "id" && one.of.n === it.n) one.o = own;
      }
    }
  };

  /**
   * `tag = item.tag(); if (tag == null) item.setTag(tag = new CompoundTag());`: what the variable has is always what the item has, so the
   * item is asked for it each time. Only where a method does this.
   */
  const share = (all: Node[]): Node[] => all.filter((it, index) => {
    const from = it.init as Node | undefined;
    if (it.k !== "var" || from?.k !== "call" || from.n !== "tag" || simple(from.o ?? "") !== "Item" || from.of?.k !== "id") return true;
    const rest = all.slice(index + 1).flatMap((one) => [...walk(one)]);
    const isTag = (one: Node | undefined) => one?.k === "id" && one.n === it.n;
    const isItem = (one: Node | undefined) => one?.k === "id" && one.n === from.of.n;
    const sets = rest.filter((one) => one.k === "call" && one.n === "setTag" && isItem(one.of));
    const isBoth = (one: Node) => one.args[0].k === "assign" && isTag(one.args[0].a);
    const both = sets.filter(isBoth);
    const assigned = rest.filter((one) => one.k === "assign" && (isTag(one.a) || isItem(one.a)));
    const last = rest.findLastIndex(isTag);
    if (both.length === 0 || assigned.length !== both.length || sets.some((one) => !isBoth(one) && rest.indexOf(one) < last)) return true;
    for (const one of both) one.args = [one.args[0].b];
    for (const one of rest.filter(isTag)) {
      const { l } = one;
      for (const key of Object.keys(one)) delete one[key];
      Object.assign(one, structuredClone(from), { l });
    }
    return false;
  });

  const visit = (node: Node): Node => {
    for (const [key, it] of Object.entries(node)) {
      if (it === null || typeof it !== "object" || NOT_NODES.has(key)) continue;
      node[key] = Array.isArray(it) ? it.map((one: unknown) => (one !== null && typeof one === "object" ? visit(one as Node) : one)) : visit(it as Node);
    }
    if (Array.isArray(node.all)) narrow(node.all = share(statements(node.all as Node[])));
    for (const key of ["then", "else", "body"]) {
      const it = node[key] as Node | undefined;
      if (it && chosen(it) !== it) node[key] = chosen(it) ?? { k: "block", l: it.l, all: [] };
    }
    if (node.k === "if" && node.else?.k === "block" && node.else.all.length === 0) node.else = undefined;
    // Two variables in one method can have the same name if they never see each other
    if (node.k === "var") {
      if (isSettled(node)) settled.set(node.n!, node.init.c);
      else settled.delete(node.n!);
    }
    return expression(node);
  };
  visit(root);
};
