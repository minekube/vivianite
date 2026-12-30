/**
 * What is ported, by content.
 *
 * Two things have to agree: the header `Ported from:` in the Rust file that has the behaviour, and data/ported.json, which has the
 * id of the Java content that was read for it. If upstream changes the file, the id no longer fits and the file is open again.
 *
 * What tools/transpiler writes needs no entry there: its own check compares it with the Java of the pins.
 */

export interface State {
  /** Path from upstream/ on -> id of its content at the pin */
  java: Map<string, string>;
  /** Path of the Java file -> Rust files that name it */
  headers: Map<string, string[]>;
  /** Path of the Java file -> id of the content that was ported */
  ported: Record<string, string>;
  /** Beginning of a path -> why it is not ported */
  outOfScope: Record<string, string>;
}

const HEADER = /^\s*\/\/[/!]?\s*Ported from:\s*(.*)$/;
const PATH = /^\S+\.java$/;

/** The Java files that a Rust file names. Anything else after `Ported from:` is a mistake and is returned as it is. */
export const readHeaders = (rust: string) =>
  rust.split("\n").flatMap((line) => HEADER.exec(line)?.[1]?.trim() ?? []);

/** Whether tools/transpiler has written all Rust that names a Java file */
const isGenerated = (path: string, state: State) => state.headers.get(path)?.every((it) => it.includes("/generated/")) ?? false;

export const isInScope = (path: string, outOfScope: State["outOfScope"]) =>
  !Object.keys(outOfScope).some((it) => path.startsWith(it));

export type Status = "ported" | "changed" | "open";

export const statusOf = (path: string, state: State): Status =>
  isGenerated(path, state) ? "ported" : !state.headers.has(path) || !(path in state.ported) ? "open" : state.ported[path] === state.java.get(path) ? "ported" : "changed";

/** Everything that is wrong in the bookkeeping itself. An open file is not wrong, it is just not ported yet. */
export const findProblems = (state: State): string[] => {
  const problems: string[] = [];
  for (const [path, files] of state.headers) {
    if (!PATH.test(path)) problems.push(`${files.join(", ")}: "${path}" is no path of a Java file`);
    else if (!state.java.has(path)) problems.push(`${files.join(", ")}: there is no upstream/${path} at the pin`);
    else if (!isInScope(path, state.outOfScope)) problems.push(`${files.join(", ")}: ${path} is out of scope`);
    else if (isGenerated(path, state)) {
      if (path in state.ported) problems.push(`${path} is in ported.json, but generated`);
    } else if (!(path in state.ported)) problems.push(`${files.join(", ")}: ${path} is missing in ported.json (bun run port done)`);
    else if (state.ported[path] !== state.java.get(path)) problems.push(`${path} has changed since it was ported`);
  }
  for (const path of Object.keys(state.ported)) {
    if (!state.headers.has(path)) problems.push(`${path} is in ported.json, but no Rust file says "Ported from:" it`);
  }
  for (const start of Object.keys(state.outOfScope)) {
    if (![...state.java.keys()].some((it) => it.startsWith(start))) problems.push(`out-of-scope.json: nothing begins with ${start}`);
  }
  return problems;
};
