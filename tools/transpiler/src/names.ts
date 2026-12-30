/** Names and small pieces of Rust */

const KEYWORDS = new Set(["as", "async", "await", "box", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "gen", "if",
  "impl", "in", "let", "loop", "macro", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true", "try",
  "type", "union", "unsafe", "use", "where", "while", "yield", "final", "override", "virtual", "abstract", "do", "priv", "become"]);
/** What handlers call their own things */
const TAKEN = new Set(["context", "wrapper", "registry", "event", "this", "input", "output"]);

/** `registerSetSlot1_21_2` gives `register_set_slot1_21_2` */
export const snake = (name: string) => {
  const it = name.replace(/([a-z\d])([A-Z])/g, "$1_$2").replace(/([A-Z])([A-Z][a-z])/g, "$1_$2").toLowerCase();
  return KEYWORDS.has(it) ? `${it}_` : it;
};

export const variable = (name: string) => {
  const it = snake(name.replace(/^\$$/, "unused"));
  return TAKEN.has(it) ? `${it}_` : it;
};

/** `v1_21_9to1_21_11` gives `v1_21_9_to_1_21_11` */
export const stepModule = (name: string) => name.replace(/to(?=\d)/, "_to_");

export const string = (text: string) => {
  let out = '"';
  for (const it of text) {
    const code = it.codePointAt(0)!;
    if (it === '"' || it === "\\") out += `\\${it}`;
    else if (code < 32 || code > 126) out += `\\u{${code.toString(16)}}`;
    else out += it;
  }
  return `${out}"`;
};

/** Whether a piece can stand in front of a dot or an operator as it is */
export const isSimple = (code: string) => {
  if (/^[\w.:]+$/.test(code)) return true;
  let depth = 0;
  for (let i = 0; i < code.length; i++) {
    const it = code[i]!;
    if (it === '"') {
      for (i++; i < code.length && code[i] !== '"'; i++) if (code[i] === "\\") i++;
      continue;
    }
    if ("([{".includes(it)) depth++;
    else if (")]}".includes(it)) depth--;
    else if (depth === 0 && !/[\w.:?!]/.test(it)) return false;
  }
  return depth === 0;
};

export const paren = (code: string) => (isSimple(code) ? code : `(${code})`);
