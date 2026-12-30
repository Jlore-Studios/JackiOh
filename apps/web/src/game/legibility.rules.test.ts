// The per-PR legibility check of the animation plan (#8520): every committed stream, planned and played as
// the client does it, held to the three rules of test/legibilityRules.ts. A legibility regression found
// later lands with a stream or a hand-built batch here that fails on it (e2e/README.md).

import { describe, expect, it } from "vitest";

import { FX_SPEED_MAX, FX_SPEED_MIN } from "../fx/constants.ts";
import { legibilityStream, playBatch, streamNames } from "../test/legibilityClip.ts";
import {
  BOUNDED,
  LINKED,
  SHOWN,
  causesShown,
  effectsLinked,
  longChainCompressed,
  overlapBounded,
  timeline,
  type Checked,
} from "../test/legibilityRules.ts";
import { CAUSE_BEAT_MS, CHAIN_LONG_CAUSES } from "./causes.ts";

function checked(name: string, opts: { speed?: number; reduced?: boolean } = {}): Checked {
  const batch = legibilityStream(name);
  return { name, batch, cues: timeline(playBatch(batch, opts).all) };
}

/** A message names the fixture, the event's index and type, and the rule. */
const naming = (name: string, rule: string): RegExp => new RegExp(`^${name}: event \\d+ \\(\\w+\\): ${rule}: `);

describe("#8520 the animation plan stays legible", () => {
  it("every stream shows each cause, links each effect and bounds its overlap", () => {
    const names = streamNames();
    expect(names.length, "`cargo jackioh legibility streams` records them").toBeGreaterThan(0);
    for (const name of names) {
      for (const speed of [FX_SPEED_MIN, 1, FX_SPEED_MAX]) {
        const played = checked(name, { speed });
        const at = `at speed ${String(speed)}`;
        expect(causesShown(played), at).toEqual([]);
        const links = effectsLinked(played);
        expect(links.wrong, at).toEqual([]);
        expect(links.found, `${name}: ${LINKED}: no link to hold ${at}`).toBeGreaterThan(0);
        expect(overlapBounded(played), at).toEqual([]);
        if (speed === 1) expect(longChainCompressed(played), at).toEqual([]);
      }
      expect(causesShown(checked(name, { reduced: true })), "under reduced motion").toEqual([]);
    }
  });

  it("a cause shown too briefly fails, naming the event and the rule", () => {
    const played = checked("joggs-box");
    // The first cast that something follows from: its own entry is all the time its face has had.
    const cut = played.cues.findIndex(
      ({ entry }, i) => entry.cast !== undefined && played.cues.slice(i + 1).some((later) => later.entry.cause?.key === entry.cause?.key),
    );
    expect(cut).toBeGreaterThan(-1);
    const cues = timeline(played.cues.map(({ entry }, i) => (i === cut ? { ...entry, durationMs: 100 } : entry)));
    const wrong = causesShown({ ...played, cues });
    expect(wrong).toHaveLength(1);
    expect(wrong[0]).toMatch(naming("joggs-box", SHOWN));
  });

  it("a missing link fails, naming the event and the rule", () => {
    const played = checked("trap-chain");
    const cut = played.cues.findIndex((cue) => effectsLinked({ ...played, cues: [cue] }).found > 0);
    expect(cut).toBeGreaterThan(-1);
    const cues = played.cues.map((cue, i) =>
      i === cut && cue.entry.cause !== undefined ? { ...cue, entry: { ...cue.entry, cause: { ...cue.entry.cause, links: [] } } } : cue,
    );
    const { wrong } = effectsLinked({ ...played, cues });
    expect(wrong.length).toBeGreaterThan(0);
    expect(wrong[0]).toMatch(naming("trap-chain", LINKED));
  });

  it("too many cues at once fails, naming the event and the rule", () => {
    const played = checked("death-chain");
    const wrong = overlapBounded({ ...played, cues: played.cues.map((cue) => ({ ...cue, atMs: 0 })) });
    expect(wrong.length).toBeGreaterThan(0);
    expect(wrong[0]).toMatch(naming("death-chain", BOUNDED));
  });

  it("a long chain left uncompressed fails, naming the event and the rule", () => {
    const played = checked("joggs-box");
    expect(played.cues.filter((cue) => cue.entry.beat !== undefined).length).toBeGreaterThan(CHAIN_LONG_CAUSES);
    const cues = played.cues.map((cue) => (cue.entry.beat === undefined ? cue : { ...cue, entry: { ...cue.entry, durationMs: CAUSE_BEAT_MS } }));
    const wrong = longChainCompressed({ ...played, cues });
    expect(wrong.length).toBeGreaterThan(0);
    expect(wrong[0]).toMatch(naming("joggs-box", BOUNDED));
  });
});
