// `cy.task("legibilityClip", …)` reads a recorded scenario (#8518) and heads its two steps as a replay file
// of this build; `cy.task("legibilityReport", …)` writes the benchmark's report under the artifacts folder.

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

import { VERSIONS_SCHEME } from "../../../apps/web/src/wire/engineConfig.ts";

export type LegibilityReport = { json: unknown; markdown: string };

/** A fixture of `cargo jackioh legibility record`, as far as the spec reads it. */
type Fixture = { name: string; seed: number; step: number; steps: unknown[]; tree: unknown[] };

export function legibilityClip(projectRoot: string, name: string): unknown {
  const fixture = JSON.parse(readFileSync(path.join(projectRoot, "fixtures", "legibility", `${name}.json`), "utf8")) as Fixture;
  // `/replays` opens only a file of its own catalog version, the newest patch's (apps/web/patch-meta.ts).
  const patches = JSON.parse(readFileSync(path.join(projectRoot, "..", "crates", "cards", "patches", "patches.json"), "utf8")) as { version: string }[];
  const replay = { format: "jackioh-replay", version: VERSIONS_SCHEME, catalogVersion: patches.at(-1)?.version, steps: fixture.steps };
  return { name: fixture.name, seed: fixture.seed, step: fixture.step, replay, tree: fixture.tree };
}

export function legibilityReport(projectRoot: string, report: LegibilityReport): string {
  const artifacts = path.join(projectRoot, process.env.E2E_ARTIFACTS ?? "artifacts");
  mkdirSync(artifacts, { recursive: true });
  const file = path.join(artifacts, "legibility");
  writeFileSync(`${file}.json`, `${JSON.stringify(report.json, null, 2)}\n`, "utf8");
  writeFileSync(`${file}.md`, report.markdown, "utf8");
  return `${file}.md`;
}
