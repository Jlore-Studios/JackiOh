// R5830000: the Starship card intros' own style (issue #5830).
//
// Builds every Starship intro's score from `scripts/music/intros/` and checks the style the
// ruling claims: an arpeggiated launch over gated toms, a hard cut at the bar line, a Mythic's
// second stage, and none of the orchestral wrapper. It imports the scripts the way
// `intro-scores.test.ts` does, through `pathToFileURL`.

import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { beforeAll, describe, expect, it } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const INTROS = join(HERE, "../../scripts/music/intros");
const FAMILY = "starship";
/** Rows the ruling's family holds today: its ten, and the three Units #5834 filed under it (R5834000). */
const ROWS = 15;
/** Slack past a bar line that a humanized start may put a note's end at, in beats. */
const END_SLACK = 0.05;
/** The launch's arpeggio is at least this many notes on its channel in bar 0, its first this many climbing. */
const ARP_MIN_NOTES = 8;
/** The launch's toms, at least. */
const TOM_MIN_HITS = 4;
/** The whoosh climbs at least an octave over the jump bar. */
const WHOOSH_MIN_SEMITONES = 12;
/** The channels the family names: the arpeggio, the whoosh, a Mythic's double and halo. */
const CH_ARP = 3;
const CH_WHOOSH = 6;
const CH_DOUBLE = 5;
const CH_HALO = 8;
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
interface Descriptors {
  opening: string;
  ending: string;
  accompaniment: string;
}
interface IntrosIndex {
  INTRO_CARDS: IntroRow[];
  INTRO_FAMILIES: Record<string, { build: unknown; descriptors: Descriptors }>;
  INTRO_CONTOURS: number[][];
  INTRO_TAIL_S: number;
  INTRO_LEGENDARY_MAX_S: number;
  INTRO_MYTHIC_MIN_S: number;
  INTRO_MAX_S: number;
  cardIntro: (card: IntroRow) => { song: Song };
}

describe("R5830000 the Starship card intros", () => {
  let index: IntrosIndex;
  let rows: IntroRow[];
  let orchestral: unknown;
  let gestures: { RISER_OPENING: string; TUTTI_ENDING: string };
  let compose: { DR: { crash2: number; tomLo: number; tomMid: number; tomHi: number; floorTom: number }; DRUMS: number; GM: { timpani: number; orchHit: number } };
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
  const programsOf = (song: Song): Set<number> => new Set(Object.values(song.channels).map((c) => c.program));
  const onChannel = (song: Song, ch: number): Note[] => song.parts.intro.notes.filter((n) => n.ch === ch);

  /** The synthetic Mythic and the real rows, so that both branches of the build are held to the ruling. */
  const everyBuild = (): { label: string; song: Song }[] =>
    rows.flatMap((row) => [
      { label: `${row.card} (${row.rarity})`, song: built(row) },
      { label: `${row.card} (Mythic)`, song: built(row, "Mythic") },
    ]);

  it("R5830000 builds every Starship intro with its own style, not the orchestral wrapper", () => {
    expect(rows.length).toBe(ROWS);
    const family = index.INTRO_FAMILIES[FAMILY] as IntrosIndex["INTRO_FAMILIES"][string];
    expect(family.build).not.toBe(orchestral);
    expect(family.descriptors.opening).not.toBe(gestures.RISER_OPENING);
    expect(family.descriptors.ending).not.toBe(gestures.TUTTI_ENDING);
    for (const { label, song } of everyBuild()) {
      const programs = programsOf(song);
      expect(programs.has(compose.GM.timpani), label).toBe(false);
      expect(programs.has(compose.GM.orchHit), label).toBe(false);
      const crash2 = song.parts.intro.notes.filter((n) => n.ch === compose.DRUMS && n.note === compose.DR.crash2);
      expect(crash2, label).toEqual([]);
    }
  });

  it("R5830000 opens on an arpeggiated launch with gated toms and ends on a hard cut", () => {
    const toms = new Set([compose.DR.floorTom, compose.DR.tomLo, compose.DR.tomMid, compose.DR.tomHi]);
    for (const { label, song } of everyBuild()) {
      const bar = song.beatsPerBar;
      const notes = song.parts.intro.notes;
      const arp = onChannel(song, CH_ARP)
        .filter((n) => n.t < bar)
        .sort((a, b) => a.t - b.t);
      expect(arp.length, label).toBeGreaterThanOrEqual(ARP_MIN_NOTES);
      expect((arp[arp.length - 1] as Note).note, label).toBeGreaterThan((arp[0] as Note).note);
      for (let i = 1; i < ARP_MIN_NOTES; i += 1) expect((arp[i] as Note).note, label).toBeGreaterThan((arp[i - 1] as Note).note);
      const tomHits = notes.filter((n) => n.ch === compose.DRUMS && n.t < bar && toms.has(n.note));
      expect(tomHits.length, label).toBeGreaterThanOrEqual(TOM_MIN_HITS);
      const end = song.parts.intro.beats;
      for (const n of notes) expect(n.t + n.dur, `${label} ch ${n.ch}`).toBeLessThanOrEqual(end + END_SLACK);
      const run = onChannel(song, CH_WHOOSH)
        .filter((n) => n.t >= end - bar)
        .sort((a, b) => a.t - b.t);
      expect(run.length, label).toBeGreaterThan(1);
      expect((run[run.length - 1] as Note).note - (run[0] as Note).note, label).toBeGreaterThanOrEqual(WHOOSH_MIN_SEMITONES);
    }
  });

  it("R5830000 keeps every Legendary file within INTRO_LEGENDARY_MAX_S and grows a Mythic by a second stage", () => {
    for (const row of rows) {
      const legendary = built(row, "Legendary");
      expect(fileS(legendary), row.card).toBeLessThanOrEqual(index.INTRO_LEGENDARY_MAX_S + 1e-9);
      const mythic = built(row, "Mythic");
      expect(fileS(mythic), row.card).toBeGreaterThanOrEqual(index.INTRO_MYTHIC_MIN_S - 1e-9);
      expect(fileS(mythic), row.card).toBeLessThanOrEqual(index.INTRO_MAX_S + 1e-9);
      expect(mythic.parts.intro.notes.length, row.card).toBeGreaterThan(legendary.parts.intro.notes.length);
      expect(mythic.parts.intro.beats, row.card).toBeGreaterThan(legendary.parts.intro.beats);
      for (const ch of [CH_DOUBLE, CH_HALO]) {
        expect(onChannel(mythic, ch).length, `${row.card} ch ${ch}`).toBeGreaterThan(0);
        expect(onChannel(legendary, ch).length, `${row.card} ch ${ch}`).toBe(0);
      }
      // The second stage is the launch again, an octave higher, in bar 1.
      const first = onChannel(mythic, CH_ARP).filter((n) => n.t < mythic.beatsPerBar);
      const second = onChannel(mythic, CH_ARP).filter((n) => n.t >= mythic.beatsPerBar && n.t < 2 * mythic.beatsPerBar);
      expect(Math.min(...second.map((n) => n.note)), row.card).toBeGreaterThan(Math.min(...first.map((n) => n.note)));
    }
  });

  it("R5830000 gives each Starship intro a score of its own and quotes no motif", () => {
    const scores = rows.map((row) => JSON.stringify(built(row).parts.intro.notes.map((n) => [n.ch, n.note, Math.round(n.t * 100)])));
    expect(new Set(scores).size).toBe(rows.length);
    for (const { label, song } of everyBuild()) {
      const perChannel = new Map<number, Note[]>();
      for (const n of song.parts.intro.notes) {
        if (n.ch === compose.DRUMS) continue;
        perChannel.set(n.ch, [...(perChannel.get(n.ch) ?? []), n]);
      }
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
