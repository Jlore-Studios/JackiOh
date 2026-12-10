// R5830001: the Terminus card intros' own style (issue #5830).
//
// Builds every Terminus intro's score from `scripts/music/intros/` and checks the style the
// ruling claims: an organ drone alone at the top, a cluster over it, everything dying away and
// one bell struck alone at the end with no cadence, no drums and no orchestra. A Mythic runs
// longer than a Legendary's variant. It imports the scripts the way `intro-scores.test.ts` does,
// through `pathToFileURL`.

import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { beforeAll, describe, expect, it } from "vitest";

import { MUSIC_INTRO_MIN_S } from "../audio/constants.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const INTROS = join(HERE, "../../scripts/music/intros");
const FAMILY = "terminus";
/** Rows the ruling's family holds today: its fifteen, and Ceaseless Void, which #5834 filed under it (R5834000). */
const ROWS = 17;
/** Slack past a note's end that a humanized start may add, in beats. */
const END_SLACK = 0.05;
/** The drone is alone before this beat. */
const DRONE_ALONE_BEATS = 1;
const CH_DRONE = 0;
/** A cluster has two notes this close, at most, in semitones. */
const CLUSTER_MAX_GAP = 2;
/** The notes of a motif quote, and the spread within which onsets are one chord. */
const MOTIF_NOTES = 6;
const CHORD_SPREAD_BEATS = 0.03;

interface IntroRow {
  card: string;
  rarity: string;
  family: string;
}
interface Note {
  t: number;
  dur: number;
  ch: number;
  note: number;
  vel: number;
}
interface Song {
  bpm: number;
  beatsPerBar: number;
  key: unknown;
  channels: Record<string, { program: number }>;
  parts: { intro: { notes: Note[]; beats: number } };
}
interface IntrosIndex {
  INTRO_CARDS: IntroRow[];
  INTRO_FAMILIES: Record<string, { build: unknown; descriptors: { opening: string; ending: string } }>;
  INTRO_CONTOURS: number[][];
  INTRO_TAIL_S: number;
  INTRO_LEGENDARY_MAX_S: number;
  INTRO_MYTHIC_MIN_S: number;
  INTRO_MAX_S: number;
  cardIntro: (card: IntroRow) => { song: Song };
}

describe("R5830001 the Terminus card intros", () => {
  let index: IntrosIndex;
  let rows: IntroRow[];
  let orchestral: unknown;
  let gestures: { RISER_OPENING: string; TUTTI_ENDING: string };
  let compose: { DRUMS: number; GM: { timpani: number; orchHit: number; bells: number; trumpet: number; brass: number; synthBrass: number; horn: number; trombone: number; tuba: number } };
  let theory: { pitch: (key: unknown, degree: number) => number };

  beforeAll(async () => {
    index = (await import(pathToFileURL(join(INTROS, "index.mjs")).href)) as unknown as IntrosIndex;
    orchestral = ((await import(pathToFileURL(join(INTROS, "orchestral.mjs")).href)) as { orchestralIntro: unknown }).orchestralIntro;
    gestures = (await import(pathToFileURL(join(INTROS, "gestures.mjs")).href)) as typeof gestures;
    compose = (await import(pathToFileURL(join(INTROS, "..", "compose.mjs")).href)) as typeof compose;
    theory = (await import(pathToFileURL(join(INTROS, "..", "theory.mjs")).href)) as typeof theory;
    rows = index.INTRO_CARDS.filter((card) => card.family === FAMILY);
  });

  const built = (row: IntroRow, rarity = row.rarity): Song => index.cardIntro({ ...row, rarity }).song;
  const fileS = (song: Song): number => (song.parts.intro.beats * 60) / song.bpm + index.INTRO_TAIL_S;
  const musicS = (song: Song): number => (song.parts.intro.beats * 60) / song.bpm;

  /** The real rows and each one's Legendary variant, so that both branches of the build are held to the ruling. */
  const everyBuild = (): { label: string; song: Song }[] =>
    rows.flatMap((row) => [
      { label: `${row.card} (${row.rarity})`, song: built(row) },
      { label: `${row.card} (Legendary)`, song: built(row, "Legendary") },
    ]);

  it("R5830001 builds every Terminus intro with its own style, no drums and no orchestra", () => {
    expect(rows.length).toBe(ROWS);
    const family = index.INTRO_FAMILIES[FAMILY] as IntrosIndex["INTRO_FAMILIES"][string];
    expect(family.build).not.toBe(orchestral);
    expect(family.descriptors.opening).not.toBe(gestures.RISER_OPENING);
    expect(family.descriptors.ending).not.toBe(gestures.TUTTI_ENDING);
    const orchestra = [compose.GM.timpani, compose.GM.orchHit, compose.GM.trumpet, compose.GM.brass, compose.GM.synthBrass, compose.GM.horn, compose.GM.trombone, compose.GM.tuba];
    for (const { label, song } of everyBuild()) {
      expect(song.channels[compose.DRUMS], label).toBeUndefined();
      expect(song.parts.intro.notes.filter((n) => n.ch === compose.DRUMS), label).toEqual([]);
      for (const program of orchestra) {
        expect(Object.values(song.channels).some((c) => c.program === program), `${label} program ${program}`).toBe(false);
      }
    }
  });

  it("R5830001 opens on the organ drone alone and ends on one bell over silence, with no cadence", () => {
    for (const { label, song } of everyBuild()) {
      const notes = song.parts.intro.notes;
      const early = notes.filter((n) => n.t < DRONE_ALONE_BEATS);
      expect(early.length, label).toBeGreaterThan(0);
      expect(new Set(early.map((n) => n.ch)), label).toEqual(new Set([CH_DRONE]));
      const bellChannels = Object.entries(song.channels)
        .filter(([, c]) => c.program === compose.GM.bells)
        .map(([ch]) => Number(ch));
      const bells = notes.filter((n) => bellChannels.includes(n.ch));
      expect(bells.length, label).toBe(1);
      const bell = bells[0] as Note;
      const others = notes.filter((n) => n !== bell);
      for (const n of others) expect(n.t + n.dur, `${label} ch ${n.ch}`).toBeLessThanOrEqual(bell.t + END_SLACK);
      expect(bell.t + bell.dur, label).toBeLessThanOrEqual(song.parts.intro.beats + END_SLACK);
      expect(bell.t, label).toBeGreaterThan(Math.max(...others.map((n) => n.t)));
      const cluster = [...others]
        .filter((n) => n.ch !== CH_DRONE)
        .sort((a, b) => a.t - b.t);
      const together = cluster.some((a) => cluster.some((b) => a !== b && Math.abs(a.t - b.t) < END_SLACK && Math.abs(a.note - b.note) > 0 && Math.abs(a.note - b.note) <= CLUSTER_MAX_GAP));
      expect(together, label).toBe(true);
    }
  });

  it("R5830001 holds each Mythic from INTRO_MYTHIC_MIN_S to INTRO_MAX_S and a Legendary variant under INTRO_LEGENDARY_MAX_S", () => {
    for (const row of rows) {
      const mythic = built(row, "Mythic");
      expect(fileS(mythic), row.card).toBeGreaterThanOrEqual(index.INTRO_MYTHIC_MIN_S - 1e-9);
      expect(fileS(mythic), row.card).toBeLessThanOrEqual(index.INTRO_MAX_S + 1e-9);
      const legendary = built(row, "Legendary");
      expect(musicS(legendary), row.card).toBeGreaterThanOrEqual(MUSIC_INTRO_MIN_S - 1e-9);
      expect(fileS(legendary), row.card).toBeLessThanOrEqual(index.INTRO_LEGENDARY_MAX_S + 1e-9);
      expect(mythic.parts.intro.notes.length, row.card).toBeGreaterThan(legendary.parts.intro.notes.length);
    }
  });

  it("R5830001 gives each Terminus intro a score of its own and quotes no motif", () => {
    const scores = rows.map((row) => JSON.stringify(built(row).parts.intro.notes.map((n) => [n.ch, n.note, Math.round(n.t * 100)])));
    expect(new Set(scores).size).toBe(rows.length);
    for (const { label, song } of everyBuild()) {
      const perChannel = new Map<number, Note[]>();
      for (const n of song.parts.intro.notes) perChannel.set(n.ch, [...(perChannel.get(n.ch) ?? []), n]);
      for (const list of perChannel.values()) {
        const onsets: { at: number; midis: number[] }[] = [];
        for (const n of [...list].sort((a, b) => a.t - b.t)) {
          const open = onsets[onsets.length - 1];
          if (open === undefined || n.t - open.at >= CHORD_SPREAD_BEATS) onsets.push({ at: n.t, midis: [n.note] });
          else open.midis.push(n.note);
        }
        const degrees = onsets.map((onset) => {
          if (new Set(onset.midis).size !== 1) return null;
          for (let d = -40; d <= 70; d += 1) if (theory.pitch(song.key, d) === onset.midis[0]) return d;
          return null;
        });
        for (let i = 0; i + MOTIF_NOTES <= degrees.length; i += 1) {
          const window = degrees.slice(i, i + MOTIF_NOTES);
          if (window.some((d) => d === null)) continue;
          const steps = window.map((d) => (d as number) - (window[0] as number));
          const quoted = index.INTRO_CONTOURS.some((contour) => contour.every((s, j) => s === steps[j]));
          expect(quoted, label).toBe(false);
        }
      }
    }
  });
});
