// R8519001: the links from a cause to what it reached: which an entry draws, and where each line runs.

import { afterEach, describe, expect, it } from "vitest";

import { legibilityBatch, playBatch } from "../../test/legibilityClip.ts";
import { FX_LINK_CAST_DELAY_MS, FX_LINK_MIN_PX, FX_LINK_TAIL_MS, FX_MAX_TAIL_MS } from "../constants.ts";
import { mountDomEffect } from "../dom.ts";
import type { FxBox } from "../types.ts";
import { linkSpan, planCauseLinks } from "./causeLink.ts";

const SCENARIOS = ["joggs-box", "death-chain", "worst-2"] as const;
const box = (x: number, y: number): FxBox => ({ x, y, width: 80, height: 110 });

afterEach(() => {
  document.body.innerHTML = "";
});

describe("R8519001 a cause's links", () => {
  it("R8519001 every caused effect links its source to its target", () => {
    for (const name of SCENARIOS) {
      let drawn = 0;
      for (const entry of playBatch(legibilityBatch(name)).entries) {
        const links = planCauseLinks(entry, 1);
        const cause = entry.cause;
        if (entry.events.length === 0 || cause === undefined || cause.instanceId === null) {
          expect(links, entry.type).toEqual([]);
          continue;
        }
        if (entry.cast !== undefined) {
          for (const cue of links) expect(cue.link.to).toBe("showcase-face");
          continue;
        }
        expect(links.map((cue) => cue.link)).toEqual(cause.targets.map((to) => ({ from: cause.at ?? "showcase-face", to })));
        drawn += links.length;
        for (const cue of links) {
          expect(cue.from).toEqual({ kind: "testid", testid: cue.link.from });
          expect(cue.to).toEqual({ kind: "testid", testid: cue.link.to });
          expect(cue.delayMs + cue.durationMs - entry.durationMs, "gone within the layer's tail").toBeLessThanOrEqual(FX_MAX_TAIL_MS);
        }
      }
      expect(drawn, name).toBeGreaterThan(0);
    }
  });

  it("R8519001 a card another card casts is linked once its face is up", () => {
    const { entries } = playBatch(legibilityBatch("worst-2"));
    const linked = entries.flatMap((entry) => (entry.cast === undefined ? [] : planCauseLinks({ ...entry, cause: entry.cause && { ...entry.cause, links: [{ from: "card-x", to: "showcase-face" }] } }, 1)));
    expect(linked.length).toBeGreaterThan(0);
    for (const cue of linked) expect(cue.delayMs).toBe(FX_LINK_CAST_DELAY_MS);
  });

  it("R8519001 no link with effects Off, under reduced motion or for a hidden source", () => {
    const batch = legibilityBatch("joggs-box");
    const { entries } = playBatch(batch);
    expect(entries.flatMap((entry) => planCauseLinks(entry, 0))).toEqual([]);
    const still = playBatch(batch, { reduced: true }).signals.flatMap((signal) => (signal.kind === "still" ? [signal.entry] : []));
    expect(still.length).toBeGreaterThan(0);
    expect(still.flatMap((entry) => planCauseLinks(entry, 1))).toEqual([]);
    const hidden = entries.filter((entry) => entry.cause?.instanceId === null);
    expect(hidden.length).toBeGreaterThan(0);
    expect(hidden.flatMap((entry) => planCauseLinks(entry, 1))).toEqual([]);
  });

  it("R8519001 a line runs from edge to edge, and touching cards still get one", () => {
    const span = linkSpan(box(0, 0), box(300, 0));
    expect(span.x).toBeCloseTo(80);
    expect(span.x + span.length * Math.cos((span.turnDeg * Math.PI) / 180)).toBeCloseTo(300);
    expect(linkSpan(box(0, 0), box(82, 0)).length).toBe(FX_LINK_MIN_PX);
    expect(linkSpan(box(0, 0), box(0, 0)).length).toBe(FX_LINK_MIN_PX);
    const down = linkSpan(box(0, 0), box(0, 400));
    expect(down.y).toBeCloseTo(110);
    expect(down.turnDeg).toBeCloseTo(90);
  });

  it("R8519001 the lines to a row of cards fan out, each clear of the centers it passes", () => {
    const near = linkSpan(box(0, 0), box(100, 0));
    const far = linkSpan(box(0, 0), box(300, 0));
    expect(near.turnDeg).toBeLessThan(far.turnDeg);
    const centerY = 55;
    const passing = far.y + Math.tan((far.turnDeg * Math.PI) / 180) * (140 - far.x);
    expect(centerY - passing, "off the middle of the card it passes").toBeGreaterThan(4);
  });

  it("R8519001 the drawn line names both its ends, and an end not on screen draws none", () => {
    const root = document.createElement("div");
    const link = { from: "card-a", to: "card-b" };
    const cue = { kind: "link" as const, link, from: { kind: "testid" as const, testid: "card-a" }, to: { kind: "testid" as const, testid: "card-b" }, delayMs: 0, durationMs: 300 + FX_LINK_TAIL_MS };
    const drawn = mountDomEffect(root, cue, { from: box(0, 0), to: box(300, 0) });
    expect(drawn?.el.getAttribute("data-link-from")).toBe("card-a");
    expect(drawn?.el.getAttribute("data-link-to")).toBe("card-b");
    expect(mountDomEffect(root, cue, { from: box(0, 0), to: null })).toBeNull();
  });
});
