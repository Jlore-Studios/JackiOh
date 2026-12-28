// `cy.task("legibilityClip", …)` reads a recorded scenario (#8518) and heads its two steps as a replay file
// of this build; `cy.task("legibilityReport", …)` writes the benchmark's report under the artifacts folder.

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

import type { Subject, TrueEvent } from "../../../apps/web/src/perf/legibility.ts";
import { VERSIONS_SCHEME } from "../../../apps/web/src/wire/engineConfig.ts";

export type LegibilityReport = { json: unknown; markdown: string };

type Step = { view: { events: unknown[] } & Record<string, unknown> };

/** A fixture of `cargo jackioh legibility record`, as far as the spec reads it. */
type Fixture = { name: string; seed: number; step: number; steps: Step[]; tree: TrueEvent[] };

/** Adds to `defs` the definition id of each instance `value` holds at any depth, the first found kept. */
function readDefs(value: unknown, defs: Map<string, string>): void {
  if (typeof value !== "object" || value === null) return;
  const { instanceId, defId } = value as Record<string, unknown>;
  if (typeof instanceId === "string" && typeof defId === "string" && !defs.has(instanceId)) defs.set(instanceId, defId);
  for (const inner of Object.values(value)) readDefs(inner, defs);
}

/**
 * `fixture`'s tree with each card named as `catalog` names it now, which is what the client prints: a card
 * renamed since the recording is still that card (#9732). A card's definition is the one the recorder named
 * it by: the after view's, else the before view's, else an event's, since a fused card had another earlier in
 * the action. A fused card's own definition is in no catalog, so it keeps its recorded name, as its view does.
 */
function treeNamedToday({ steps, tree }: Fixture, catalog: Readonly<Record<string, { name: string }>>): TrueEvent[] {
  const defs = new Map<string, string>();
  const views = steps.map((step) => step.view).reverse();
  for (const view of views) readDefs({ ...view, events: [] }, defs);
  for (const view of views) readDefs(view.events, defs);
  const named = (subject: Subject | null): Subject | null => {
    if (subject === null || subject.instance === null) return subject;
    return { ...subject, name: catalog[defs.get(subject.instance) ?? ""]?.name ?? subject.name };
  };
  return tree.map((event) => ({ ...event, cause: named(event.cause), target: named(event.target) }));
}

export function legibilityClip(projectRoot: string, name: string): unknown {
  const fixture = JSON.parse(readFileSync(path.join(projectRoot, "fixtures", "legibility", `${name}.json`), "utf8")) as Fixture;
  const cards = path.join(projectRoot, "..", "crates", "cards");
  const catalog = JSON.parse(readFileSync(path.join(cards, "catalog.json"), "utf8")) as Record<string, { name: string }>;
  // `/replays` opens only a file of its own catalog version, the newest patch's (apps/web/patch-meta.ts).
  const patches = JSON.parse(readFileSync(path.join(cards, "patches", "patches.json"), "utf8")) as { version: string }[];
  const replay = { format: "jackioh-replay", version: VERSIONS_SCHEME, catalogVersion: patches.at(-1)?.version, steps: fixture.steps };
  return { name: fixture.name, seed: fixture.seed, step: fixture.step, replay, tree: treeNamedToday(fixture, catalog) };
}

export function legibilityReport(projectRoot: string, report: LegibilityReport): string {
  const artifacts = path.join(projectRoot, process.env.E2E_ARTIFACTS ?? "artifacts");
  mkdirSync(artifacts, { recursive: true });
  const file = path.join(artifacts, "legibility");
  writeFileSync(`${file}.json`, `${JSON.stringify(report.json, null, 2)}\n`, "utf8");
  writeFileSync(`${file}.md`, report.markdown, "utf8");
  return `${file}.md`;
}
