// R5832000–R5832004: the quickdraw, felinor, pancake, fruit and chaos families' card
// intros, built without rendering (issue #5832).
//
// The five playful families are each a joke you can hear, not the orchestral fanfare:
// this file builds every one of their 43 intros and checks the style each ruling claims,
// and that each hands off on a bar line (R631).
// It imports the scripts the way `intro-scores.test.ts` does, through `pathToFileURL`.

import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { beforeAll, describe, expect, it } from "vitest";

import { MUSIC_INTRO_LEGENDARY_MAX_S, MUSIC_INTRO_MAX_S, MUSIC_INTRO_MIN_S } from "../audio/constants.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const INTROS = join(HERE, "../../scripts/music/intros");

/** Onsets closer than this, in beats, merge into one (a chord's spread). */
const CHORD_SPREAD_BEATS = 0.03;
/** The notes of a motif quote. */
const MOTIF_NOTES = 6;

interface IntroRow {
  card: string;
  set: string;
  tags: string[];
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
  id: string;
  bpm: number;
  beatsPerBar: number;
  key: { tonic: number; steps: number[]; mode: string };
  channels: Record<string, { program: number }>;
  parts: { intro: { notes: Note[]; beats: number }; body: { notes: number; beats: number } };
  post: { fadeOutS?: number; loudnessOverFile?: boolean };
}

interface Family {
  id: string;
  descriptors: { opening: string; ending: string; accompaniment: string; meters: number[]; forces: string };
  build: unknown;
}

interface IntrosIndex {
  INTRO_CARDS: IntroRow[];
  INTRO_FAMILIES: Record<string, Family>;
  INTRO_CONTOURS: number[][];
  INTRO_MYTHIC_MIN_S: number;
  INTRO_TAIL_S: number;
  cardIntro: (card: IntroRow) => { song: Song; tail: number };
}

interface FamilyModule {
  QUICKDRAW_OPENING?: string;
  QUICKDRAW_ENDING?: string;
  QUICKDRAW_ACCOMPANIMENT?: string;
  FELINOR_OPENING?: string;
  FELINOR_ENDING?: string;
  FELINOR_ACCOMPANIMENT?: string;
  PANCAKE_OPENING?: string;
  PANCAKE_ENDING?: string;
  PANCAKE_ACCOMPANIMENT?: string;
  FRUIT_OPENING?: string;
  FRUIT_ENDING?: string;
  FRUIT_ACCOMPANIMENT?: string;
  CHAOS_OPENING?: string;
  CHAOS_ENDING?: string;
  CHAOS_ACCOMPANIMENT?: string;
}

interface World {
  index: IntrosIndex;
  families: Record<string, FamilyModule>;
  orchestral: { orchestralIntro: unknown };
  gestures: { RISER_OPENING: string; TUTTI_ENDING: string };
  cards: IntroRow[];
  songs: Map<string, { song: Song; tail: number }>;
  drums: number;
  crash2: number;
  gm: Record<string, number>;
  programs: number[];
  pitch: (key: Song["key"], degree: number) => number;
}

let world: World | undefined;

async function load(): Promise<World> {
  if (world !== undefined) return world;
  const index = (await import(pathToFileURL(join(INTROS, "index.mjs")).href)) as unknown as IntrosIndex;
  const families: Record<string, FamilyModule> = {};
  for (const id of ["quickdraw", "felinor", "pancake", "fruit", "chaos"]) {
    families[id] = (await import(pathToFileURL(join(INTROS, "families", `${id}.mjs`)).href)) as unknown as FamilyModule;
  }
  const orchestral = (await import(pathToFileURL(join(INTROS, "orchestral.mjs")).href)) as unknown as World["orchestral"];
  const gestures = (await import(pathToFileURL(join(INTROS, "gestures.mjs")).href)) as unknown as World["gestures"];
  const compose = (await import(pathToFileURL(join(INTROS, "..", "compose.mjs")).href)) as unknown as {
    DR: { crash2: number };
    DRUMS: number;
    GM: Record<string, number>;
  };
  const theory = (await import(pathToFileURL(join(INTROS, "..", "theory.mjs")).href)) as unknown as {
    pitch: World["pitch"];
  };
  const cards = index.INTRO_CARDS.filter((card) =>
    ["quickdraw", "felinor", "pancake", "fruit", "chaos"].includes(card.family),
  );
  const next: World = {
    index,
    families,
    orchestral,
    gestures,
    cards,
    songs: new Map(cards.map((card) => [card.card, index.cardIntro(card)])),
    drums: compose.DRUMS,
    crash2: compose.DR.crash2,
    gm: compose.GM as Record<string, number>,
    programs: (["timpani", "orchHit"] as const).map((name) => compose.GM[name] as number),
    pitch: theory.pitch,
  };
  world = next;
  return next;
}

function songOf(seen: World, card: IntroRow): Song {
  const built = seen.songs.get(card.card);
  if (built === undefined) throw new Error(`no score for ${card.card}`);
  return built.song;
}

/** Six single-pitched onsets in a row on one channel that step out one of the motif's contours. */
function quotesMotif(song: Song, seen: World): boolean {
  const perChannel = new Map<number, Note[]>();
  for (const n of song.parts.intro.notes) {
    if (n.ch === seen.drums) continue;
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
      for (let d = -40; d <= 70; d += 1) if (seen.pitch(song.key, d) === onset.midis[0]) return d;
      return null;
    });
    for (let i = 0; i + MOTIF_NOTES <= degrees.length; i += 1) {
      const window = degrees.slice(i, i + MOTIF_NOTES);
      if (window.some((d) => d === null)) continue;
      const first = window[0] as number;
      const steps = window.map((d) => (d as number) - first);
      if (seen.index.INTRO_CONTOURS.some((contour) => contour.every((s, j) => s === steps[j]))) return true;
    }
  }
  return false;
}

/** What each of the five families declares: its opening, ending, accompaniment, meters and forces. */
const EXPECTED: Record<string, { opening: string; ending: string; accompaniment: string; meters: number[]; forces: string; lead: string }> = {
  quickdraw: { opening: "whistle-call-and-whip-crack", ending: "showdown-unison", accompaniment: "trot", meters: [4], forces: "western folk", lead: "whistle" },
  felinor: { opening: "pizz-sneak-in", ending: "cheeky-tag", accompaniment: "sneak-and-pounce", meters: [4], forces: "pizzicato strings", lead: "pizz" },
  pancake: { opening: "brass-diner-hit", ending: "shout-hold", accompaniment: "diner-swing", meters: [4], forces: "brass band", lead: "trumpet" },
  fruit: { opening: "marimba-roll-in", ending: "sunset-ring", accompaniment: "calypso", meters: [4], forces: "marimba and kalimba calypso", lead: "marimba" },
  chaos: { opening: "calliope-tune-up", ending: "fall-apart", accompaniment: "wobbly-march", meters: [5], forces: "out-of-tune fairground", lead: "calliope" },
};

function checkFamily(seen: World, family: string, ruling: string): void {
  const expected = EXPECTED[family];
  if (expected === undefined) throw new Error(`no expectations for ${family}`);
  const rows = seen.cards.filter((card) => card.family === family);
  const declared = seen.index.INTRO_FAMILIES[family] as Family;
  expect(declared.descriptors, family).toEqual({
    opening: expected.opening,
    ending: expected.ending,
    accompaniment: expected.accompaniment,
    meters: expected.meters,
    forces: expected.forces,
  });
  expect(declared.descriptors.opening, family).not.toBe(seen.gestures.RISER_OPENING);
  expect(declared.descriptors.ending, family).not.toBe(seen.gestures.TUTTI_ENDING);
  expect(declared.build, family).not.toBe(seen.orchestral.orchestralIntro);
  const triple = [expected.opening, expected.ending, expected.accompaniment].join(" / ");
  for (const other of Object.values(seen.index.INTRO_FAMILIES)) {
    if (other.id === family) continue;
    const d = other.descriptors;
    expect([d.opening, d.ending, d.accompaniment].join(" / "), `${family} vs ${other.id}`).not.toBe(triple);
  }
  for (const card of rows) {
    const song = songOf(seen, card);
    expect(song.beatsPerBar, card.card).toBe(expected.meters[0]);
    expect(song.id, card.card).toBe(`intro-${card.card}`);
    expect(song.parts.body.beats, card.card).toBe(0);
    expect(song.parts.intro.notes.filter((n) => n.ch === seen.drums && n.note === seen.crash2), card.card).toEqual([]);
    expect((song.channels[0] as { program: number }).program, card.card).toBe(seen.gm[expected.lead]);
    const used = new Set(Object.values(song.channels).map((channel) => channel.program));
    for (const program of seen.programs) expect(used.has(program), `${card.card} program ${program}`).toBe(false);
    expect(quotesMotif(song, seen), card.card).toBe(false);
    const music = (song.parts.intro.beats * 60) / song.bpm;
    const built = seen.songs.get(card.card) as { song: Song; tail: number };
    const file = music + built.tail;
    expect(music, card.card).toBeGreaterThanOrEqual(MUSIC_INTRO_MIN_S - 1e-9);
    if (card.rarity === "Mythic") {
      expect(file, card.card).toBeGreaterThanOrEqual(seen.index.INTRO_MYTHIC_MIN_S - 1e-9);
      expect(file, card.card).toBeLessThanOrEqual(MUSIC_INTRO_MAX_S + 1e-9);
    } else {
      expect(file, card.card).toBeLessThanOrEqual(MUSIC_INTRO_LEGENDARY_MAX_S + 1e-9);
    }
  }
  // R631: every sting hands off on a bar line, so its music (`parts.intro.beats`) is a whole
  // number of bars: the family's own rows, and a Legendary and a Mythic probe of each row, held
  // to the same length limits (a family may print no Mythic, or no Legendary, yet).
  for (const card of rows) {
    const probes = ["Legendary", "Mythic"].map((rarity) => ({
      ...card,
      card: `${card.card}-${rarity.toLowerCase()}-probe`,
      rarity,
    }));
    for (const row of [card, ...probes]) {
      const built = row === card ? (seen.songs.get(card.card) as { song: Song; tail: number }) : seen.index.cardIntro(row);
      const { song } = built;
      const bars = song.parts.intro.beats / song.beatsPerBar;
      expect(Math.abs(bars - Math.round(bars)), `${row.card}: ${bars} bars`).toBeLessThan(1e-9);
      expect(Math.round(bars), row.card).toBeGreaterThan(0);
      const file = (song.parts.intro.beats * 60) / song.bpm + built.tail;
      expect((song.parts.intro.beats * 60) / song.bpm, row.card).toBeGreaterThanOrEqual(MUSIC_INTRO_MIN_S - 1e-9);
      if (row.rarity === "Mythic") {
        expect(file, row.card).toBeGreaterThanOrEqual(seen.index.INTRO_MYTHIC_MIN_S - 1e-9);
        expect(file, row.card).toBeLessThanOrEqual(MUSIC_INTRO_MAX_S + 1e-9);
      } else {
        expect(file, row.card).toBeLessThanOrEqual(MUSIC_INTRO_LEGENDARY_MAX_S + 1e-9);
      }
    }
  }
  const legendaries = rows.filter((card) => card.rarity === "Legendary");
  const mythics = rows.filter((card) => card.rarity === "Mythic");
  if (mythics.length > 0 && legendaries.length > 0) {
    const fileOf = (card: IntroRow): number => {
      const built = seen.songs.get(card.card) as { song: Song; tail: number };
      return (built.song.parts.intro.beats * 60) / built.song.bpm + built.tail;
    };
    const legendaryMax = Math.max(...legendaries.map(fileOf));
    const mythicMin = Math.min(...mythics.map(fileOf));
    expect(mythicMin, `${ruling} mythics outlast ${family} legendaries`).toBeGreaterThan(legendaryMax);
  }
  const again = rows.map((card) => seen.index.cardIntro(card).song.parts.intro.notes);
  rows.forEach((card, i) => {
    expect(again[i], `${card.card} deterministic`).toEqual(songOf(seen, card).parts.intro.notes);
  });
}

describe("R5832000–R5832004 the playful families' card intros are jokes you can hear", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5832000 the Quickdraw intros are a western showdown", () => {
    expect(seen.cards.filter((card) => card.family === "quickdraw").length).toBe(15);
    checkFamily(seen, "quickdraw", "R5832000");
  });

  it("R5832001 the Felinor intros are a sneaking pizzicato", () => {
    expect(seen.cards.filter((card) => card.family === "felinor").length).toBe(9);
    checkFamily(seen, "felinor", "R5832001");
  });

  it("R5832002 the Pancake intros are a diner swing", () => {
    expect(seen.cards.filter((card) => card.family === "pancake").length).toBe(10);
    checkFamily(seen, "pancake", "R5832002");
  });

  it("R5832003 the Fruit intros are a calypso", () => {
    expect(seen.cards.filter((card) => card.family === "fruit").length).toBe(2);
    checkFamily(seen, "fruit", "R5832003");
  });

  it("R5832004 the Chaos intros are an out-of-tune 5/4 calliope", () => {
    expect(seen.cards.filter((card) => card.family === "chaos").length).toBe(10);
    checkFamily(seen, "chaos", "R5832004");
  });
});
