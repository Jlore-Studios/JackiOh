// A digest of each TypeScript or JavaScript file's tokens with comments and whitespace left out:
// `cargo jackioh comments diff` (crates/tools/src/comments.rs, #5312) compares the digest of a file's two
// sides, so equal digests mean the two differ in comments and whitespace only.
//
// Input, on stdin: a JSON array of `{"name": <path>, "text": <source>}`. Output, on stdout: a JSON array,
// one entry per file in order, the SHA-256 (hex) of the file's tokens, or `null` when the file does not parse.
//
// The tokens are the leaves of `typescript`'s syntax tree, each node's kind opening and closing its children
// (so a line break that moves a statement's end changes the digest), not the raw scanner's output, which
// cannot tell a regular expression or a template's text from code. JSDoc nodes are comments. `{/* note */}` in JSX is a
// comment, and so is JSX text that is whitespace across a line break.

import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import ts from "typescript";

function scriptKind(name) {
  if (name.endsWith(".tsx")) return ts.ScriptKind.TSX;
  if (name.endsWith(".jsx")) return ts.ScriptKind.JSX;
  if (/\.(js|mjs|cjs)$/.test(name)) return ts.ScriptKind.JS;
  return ts.ScriptKind.TS;
}

function isComment(node) {
  if (node.kind >= ts.SyntaxKind.FirstJSDocNode && node.kind <= ts.SyntaxKind.LastJSDocNode) return true;
  if (node.kind === ts.SyntaxKind.JsxExpression && !node.expression) return true;
  return false;
}

function tokens(source) {
  const out = [];
  const walk = (node) => {
    if (isComment(node)) return;
    const children = node.getChildren(source);
    if (children.length > 0) {
      // The tree's shape is part of the digest: a line break can move a statement's end (`return\n x`).
      out.push(`(${node.kind}`);
      for (const child of children) walk(child);
      out.push(")");
      return;
    }
    // `getText` skips leading whitespace, which is all there is to a JSX text: take its whole span.
    const text = node.kind === ts.SyntaxKind.JsxText ? source.text.slice(node.getFullStart(), node.end) : node.getText(source);
    if (node.kind === ts.SyntaxKind.JsxText && /^\s*$/.test(text) && text.includes("\n")) return;
    out.push(`${node.kind}:${text}`);
  };
  walk(source);
  return out;
}

function digest(name, text) {
  const source = ts.createSourceFile(name, text, ts.ScriptTarget.Latest, true, scriptKind(name));
  if (source.parseDiagnostics && source.parseDiagnostics.length > 0) return null;
  return createHash("sha256").update(tokens(source).join("\n")).digest("hex");
}

const files = JSON.parse(readFileSync(0, "utf8"));
process.stdout.write(JSON.stringify(files.map(({ name, text }) => digest(name, text))));
