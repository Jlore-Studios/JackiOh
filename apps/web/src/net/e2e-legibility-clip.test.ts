// @vitest-environment node
// e2e/support/tasks/legibility.ts names a recording's cards as today's catalog does (#9732): the client prints
// today's names, so a card renamed since the recording would never be read. Spec 64, which scores the
// recordings, runs in the daily super run only.

import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, beforeEach, describe, expect, it } from "vitest";

import type { Subject, TrueEvent } from "../perf/legibility.ts";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../../..");
const E2E = join(ROOT, "e2e");
const FIXTURES = join(E2E, "fixtures/legibility");

type Clip = { tree: TrueEvent[] };
// Loaded by path, so e2e's types stay out of the web's typecheck.
const { legibilityClip } = (await import(/* @vite-ignore */ join(E2E, "support/tasks/legibility.ts"))) as {
  legibilityClip: (projectRoot: string, name: string) => Clip;
};

const readJson = (file: string): unknown => JSON.parse(readFileSync(file, "utf8"));
const card = (instance: string, name: string): Subject => ({ instance, side: null, name });
const HERO: Subject = { instance: null, side: "you", name: null };
const shown = (instanceId: string, defId: string): { instanceId: string; defId: string } => ({ instanceId, defId });

type View = { field?: unknown[]; events?: unknown[] };

describe("the legibility clip's names (#9732)", () => {
  let root: string;

  beforeEach(() => {
    root = mkdtempSync(join(tmpdir(), "legibility-clip-"));
    mkdirSync(join(root, "e2e/fixtures/legibility"), { recursive: true });
    mkdirSync(join(root, "crates/cards/patches"), { recursive: true });
    writeFileSync(join(root, "crates/cards/patches/patches.json"), JSON.stringify([{ version: "v1" }]));
    const catalog = { "set-1": { name: "New One" }, "set-2": { name: "New Two" }, "set-3": { name: "New Three" } };
    writeFileSync(join(root, "crates/cards/catalog.json"), JSON.stringify(catalog));
  });

  afterEach(() => rmSync(root, { recursive: true, force: true }));

  /** The cause and target of a one-event recording's clip. */
  function named(before: View, after: View, cause: Subject, target: Subject): (Subject | null | undefined)[] {
    const event: TrueEvent = { at: 0, kind: "damage", depth: 0, parent: null, scored: true, cause, target };
    const steps = [before, after].map((view, step) => ({ step, turn: 1, view: { field: [], events: [], ...view } }));
    const fixture = { name: "test", seed: 1, step: 1, steps, tree: [event] };
    writeFileSync(join(root, "e2e/fixtures/legibility/test.json"), JSON.stringify(fixture));
    const [first] = legibilityClip(join(root, "e2e"), "test").tree;
    return [first?.cause, first?.target];
  }

  it("a card renamed since the recording is named as today's catalog names it, as a cause and as a target", () => {
    const after = { field: [shown("c1", "set-1"), shown("c2", "set-2")] };
    expect(named({}, after, card("c1", "Old One"), card("c2", "Old Two"))).toEqual([card("c1", "New One"), card("c2", "New Two")]);
  });

  it("a card's definition is read from the after view, then the before view, then the events", () => {
    const events = [shown("c1", "set-3"), shown("c2", "set-3"), shown("c3", "set-3")];
    const before = { field: [shown("c1", "set-2"), shown("c2", "set-2")], events };
    const after = { events, field: [shown("c1", "set-1")] };
    expect(named(before, after, card("c1", "Old"), card("c2", "Old"))).toEqual([card("c1", "New One"), card("c2", "New Two")]);
    expect(named(before, after, card("c3", "Old"), HERO)).toEqual([card("c3", "New Three"), HERO]);
  });

  it("a card outside the catalog keeps its recorded name, and a hero stays unnamed", () => {
    const after = { field: [shown("c1", "fused-1")] };
    expect(named({}, after, card("c1", "One + Two"), HERO)).toEqual([card("c1", "One + Two"), HERO]);
  });

  it("every committed recording names its cards as today's catalog does, and nothing else in its tree changes", () => {
    const unnamed = (tree: TrueEvent[]): unknown =>
      tree.map(({ cause, target, ...event }) => ({
        ...event,
        cause: cause && { ...cause, name: null },
        target: target && { ...target, name: null },
      }));
    // The streams of #8520 have a folder of their own here.
    const files = readdirSync(FIXTURES).filter((file) => file.endsWith(".json"));
    expect(files.length).toBeGreaterThan(0);
    for (const file of files) {
      const { tree } = readJson(join(FIXTURES, file)) as Clip;
      expect(unnamed(legibilityClip(E2E, file.replace(/\.json$/, "")).tree), file).toEqual(unnamed(tree));
    }
    // The Spell renamed after it was recorded, which cost worst-3 all it reads.
    const catalog = readJson(join(ROOT, "crates/cards/catalog.json")) as Record<string, { name: string }>;
    const names = legibilityClip(E2E, "worst-3").tree.flatMap(({ cause, target }) =>
      [cause, target].filter((subject) => subject?.instance === "c130").map((subject) => subject?.name),
    );
    expect(new Set(names)).toEqual(new Set([catalog["stinkyscapeplus-080"]?.name]));
  });
});
