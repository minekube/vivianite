import { describe, expect, test } from "bun:test";
import { findProblems, isInScope, readHeaders, statusOf, type State } from "../src/ledger.ts";

const state = (it: Partial<State> = {}): State => ({
  java: new Map([["Via/a/A.java", "1"], ["Via/a/B.java", "2"], ["Via/commands/C.java", "3"]]),
  headers: new Map([["Via/a/A.java", ["a.rs"]]]),
  ported: { "Via/a/A.java": "1" },
  outOfScope: { "Via/commands/": "no" },
  ...it,
});

describe("headers", () => {
  test("stand in comments of a file or of an item", () => {
    expect(readHeaders("//! Ported from: Via/a/A.java\nfn a() {}\n    /// Ported from: Via/a/B.java\n// Ported from: Via/a/C.java")).toEqual(["Via/a/A.java", "Via/a/B.java", "Via/a/C.java"]);
  });
  test("don't count in code or in the middle of a text", () => {
    expect(readHeaders('let a = "Ported from: Via/a/A.java";\n/// See Ported from: Via/a/A.java')).toEqual([]);
  });
});

describe("status", () => {
  test("needs the header and the content", () => {
    expect(statusOf("Via/a/A.java", state())).toBe("ported");
    expect(statusOf("Via/a/A.java", state({ headers: new Map() }))).toBe("open");
    expect(statusOf("Via/a/A.java", state({ ported: {} }))).toBe("open");
    expect(statusOf("Via/a/B.java", state())).toBe("open");
  });
  test("a file that upstream changed is not ported any more", () => {
    const changed = state({ java: new Map([["Via/a/A.java", "9"], ["Via/commands/C.java", "3"]]) });
    expect(statusOf("Via/a/A.java", changed)).toBe("changed");
    expect(findProblems(changed)).toEqual(["Via/a/A.java has changed since it was ported"]);
  });
  test("generated files need no entry, and must not have one", () => {
    const generated = state({ headers: new Map([["Via/a/B.java", ["src/generated/b.rs"]]]), ported: {} });
    expect(statusOf("Via/a/B.java", generated)).toBe("ported");
    expect(findProblems(generated)).toEqual([]);
    expect(findProblems({ ...generated, ported: { "Via/a/B.java": "2" } })).toHaveLength(1);
  });
  test("scope goes by the beginning of the path", () => {
    expect(isInScope("Via/commands/C.java", state().outOfScope)).toBe(false);
    expect(isInScope("Via/a/commands/C.java", state().outOfScope)).toBe(true);
  });
});

describe("check", () => {
  test("is fine with files that aren't ported yet", () => expect(findProblems(state())).toEqual([]));
  test.each([
    ["a header without an entry", { ported: {} }],
    ["an entry without a header", { headers: new Map() }],
    ["a file that doesn't exist", { headers: new Map([["Via/a/A.java", ["a.rs"]], ["Via/a/X.java", ["x.rs"]]]) }],
    ["a header that is no path", { headers: new Map([["Via/a/A.java", ["a.rs"]], ["the class A", ["x.rs"]]]) }],
    ["a file that is out of scope", { headers: new Map([["Via/a/A.java", ["a.rs"]], ["Via/commands/C.java", ["x.rs"]]]) }],
    ["a scope that fits to nothing", { outOfScope: { "Via/gone/": "no" } }],
  ] as [string, Partial<State>][])("finds %s", (_, change) => expect(findProblems(state(change))).toHaveLength(1));
});
