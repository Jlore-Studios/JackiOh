// scripts/comments-ts.mjs, the TypeScript half of `cargo jackioh comments diff` (#5312): a digest of a
// file's tokens with comments and whitespace left out, so two sides of a changed file are equal exactly
// when the change was comments and whitespace only. Each case runs the real script on stdin, as the
// command does; the Rust and Go halves are tested in crates/tools/src/comments.rs.

import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../../..");
const SCRIPT = join(ROOT, "scripts/comments-ts.mjs");

/** The digest of each `[name, text]`, in order; `null` for a file that does not parse. */
function digests(files: Array<[string, string]>): Array<string | null> {
  const input = JSON.stringify(files.map(([name, text]) => ({ name, text })));
  const run = spawnSync("node", [SCRIPT], { input, encoding: "utf8", cwd: ROOT });
  expect(run.status, run.stderr).toBe(0);
  return JSON.parse(run.stdout) as Array<string | null>;
}

const SOURCES: Array<[string, string, string]> = [
  [
    "a.ts",
    "export function f(a: number, b: string): string {\n  const c = a + 1;\n  return b + c;\n}\n",
    "export function f(a: number, b: string): string {\n  const d = a + 1;\n  return b + d;\n}\n",
  ],
  [
    "a.tsx",
    "export const A = ({ n }: { n: number }) => (\n  <div className=\"a\">\n    {n + 1}\n  </div>\n);\n",
    "export const A = ({ n }: { n: number }) => (\n  <div className=\"b\">\n    {n + 1}\n  </div>\n);\n",
  ],
  [
    "a.js",
    "export function f(a, b) {\n  const c = a + 1;\n  return b + c;\n}\n",
    "export function f(a, b) {\n  const d = a + 1;\n  return b + d;\n}\n",
  ],
];

describe("scripts/comments-ts.mjs", () => {
  for (const [name, text, renamed] of SOURCES) {
    it(`${name}: a comment edit leaves the digest, a code change does not`, () => {
      const commented = text
        .replace("export", "// A module.\n/** The doc. */\nexport")
        .replace("{\n", "{ // the body\n  /* a block\n     comment */\n")
        .replace(/\n$/, "\n\n// the end\n");
      const reflowed = text.replace(/\n {2}/g, "\n\n      ").replace(/ = /g, " =\n    ");
      const swapped = text.includes("const c")
        ? text.replace("const c = a + 1;\n  return b + c;", "return b + c;\n  const c = a + 1;")
        : text.replace("<div", "<span").replace("</div>", "</span>");
      const literal = text.replace("1", "2");
      const [base, withComments, withWhitespace, withRename, withSwap, withLiteral] = digests([
        [name, text],
        [name, commented],
        [name, reflowed],
        [name, renamed],
        [name, swapped],
        [name, literal],
      ]);
      expect(base).toMatch(/^[0-9a-f]{64}$/);
      expect(withComments).toBe(base);
      expect(withWhitespace).toBe(base);
      expect(withRename).not.toBe(base);
      expect(withSwap).not.toBe(base);
      expect(withLiteral).not.toBe(base);
    });
  }

  it("treats a JSX comment and the blank line it leaves as comments", () => {
    const [withComment, without, withText] = digests([
      ["a.tsx", "const a = (\n  <div>\n    {/* a note */}\n    <b />\n  </div>\n);\n"],
      ["a.tsx", "const a = (\n  <div>\n    <b />\n  </div>\n);\n"],
      ["a.tsx", "const a = (\n  <div>\n    note\n    <b />\n  </div>\n);\n"],
    ]);
    expect(withComment).toBe(without);
    expect(withText).not.toBe(without);
  });

  it("keeps a comment marker inside a string, a regular expression or a template as code", () => {
    const [a, b, c, d, e, f] = digests([
      ["a.ts", 'const s = "// a";\n'],
      ["a.ts", 'const s = "// b";\n'],
      ["a.ts", "const r = /a\\/\\/b/;\n"],
      ["a.ts", "const r = /a\\/\\/c/;\n"],
      ["a.ts", "const t = `x ${1 /* n */} // y`;\n"],
      ["a.ts", "const t = `x ${1} // z`;\n"],
    ]);
    expect(a).not.toBe(b);
    expect(c).not.toBe(d);
    expect(e).not.toBe(f);
  });

  it("tells a line break that moves a statement's end from plain whitespace", () => {
    const pairs: Array<[string, string]> = [
      ["function f(x) {\n  return x;\n}\n", "function f(x) {\n  return\n  x;\n}\n"],
      ["function f(x) {\n  return x;\n}\n", "function f(x) {\n  return /*\n */ x;\n}\n"],
      ["let b = a\n++b\n", "let b = a++\nb\n"],
      ["x\n++\ny\n", "x++\ny\n"],
    ];
    for (const [one, two] of pairs) {
      const [a, b] = digests([["a.ts", one], ["a.ts", two]]);
      expect(a, `${one} vs ${two}`).not.toBe(b);
    }
  });

  it("answers null for source that does not parse", () => {
    expect(digests([["a.ts", "const = ;\n"]])).toEqual([null]);
  });
});
