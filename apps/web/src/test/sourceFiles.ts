// The source tree as the stylesheet and token tests walk it.

import { readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";

export function files(
  dir: string,
  ending: string,
  options: { excludeTests?: boolean; excludeWireGenerated?: boolean } = {},
): string[] {
  const root = dir;
  const walk = (current: string): string[] =>
    readdirSync(current).flatMap((name) => {
      const path = join(current, name);
      if (statSync(path).isDirectory()) {
        if (name === "test") return [];
        if (options.excludeWireGenerated && relative(root, path) === join("wire", "generated")) return [];
        return walk(path);
      }
      if (!name.endsWith(ending)) return [];
      if (options.excludeTests === true && /\.test\.tsx?$/u.test(name)) return [];
      return [path];
    });
  return walk(dir);
}

export function cssFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "test" ? [] : cssFiles(path);
    return name.endsWith(".css") ? [path] : [];
  });
}

export function tokenLines(text: string, pattern: RegExp): [string, string][] {
  const out: [string, string][] = [];
  for (const line of text.split("\n")) {
    const match = pattern.exec(line);
    if (match !== null) out.push([match[1] ?? "", match[2] ?? ""]);
  }
  return out;
}
