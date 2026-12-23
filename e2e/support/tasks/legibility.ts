// `cy.task("legibilityClip", …)` folds a recorded scenario with `jackioh legibility clip` (#8518);
// `cy.task("legibilityReport", …)` writes the benchmark's report under the artifacts folder.

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";

export type LegibilityReport = { json: unknown; markdown: string };

export function legibilityClip(projectRoot: string, name: string): unknown {
  const repoRoot = path.join(projectRoot, "..");
  const target = process.env.CARGO_TARGET_DIR ?? path.join(repoRoot, "target");
  const cli = path.join(target, "release", process.platform === "win32" ? "jackioh.exe" : "jackioh");
  if (!existsSync(cli)) {
    throw new Error(`legibilityClip: ${cli} is missing. Build it from the repo root with \`cargo build --release -p jackioh-tools\`.`);
  }
  const fixture = path.join(projectRoot, "fixtures", "legibility", `${name}.json`);
  const stdout = execFileSync(cli, ["legibility", "clip", fixture], { encoding: "utf8", maxBuffer: 256 * 1024 * 1024 });
  return JSON.parse(stdout) as unknown;
}

export function legibilityReport(projectRoot: string, report: LegibilityReport): string {
  const artifacts = path.join(projectRoot, process.env.E2E_ARTIFACTS ?? "artifacts");
  mkdirSync(artifacts, { recursive: true });
  const file = path.join(artifacts, "legibility");
  writeFileSync(`${file}.json`, `${JSON.stringify(report.json, null, 2)}\n`, "utf8");
  writeFileSync(`${file}.md`, report.markdown, "utf8");
  return `${file}.md`;
}
