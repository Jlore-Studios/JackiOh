// The source tree as the stylesheet and token tests walk it.

import { readdirSync, statSync } from "node:fs";
import { join } from "node:path";

export function files(dir: string, ending: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "test" ? [] : files(path, ending);
    return name.endsWith(ending) ? [path] : [];
  });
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
