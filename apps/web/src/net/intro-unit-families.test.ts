// R5834000–R5834004: the card intros of the Units no tag gives a family (issue #5834).
// Each family's style is checked in the built notes, not only in its descriptors.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { beforeAll, describe, expect, it } from "vitest";

import {
  MUSIC_INTRO_LEGENDARY_MAX_S,
  MUSIC_INTRO_MAX_S,
  MUSIC_INTRO_MIN_S,
} from "../audio/constants.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const INTROS = join(HERE, "../../scripts/music/intros");

/** Opening and ending lengths, in beats. */
const OPEN_BEATS = 1;
const END_BEATS = 3;
/** Onset drift allowed, in beats. */
const SLACK_BEATS = 0.05;
/** Onsets closer than this, in beats, form one chord. */
const CHORD_SPREAD_BEATS = 0.03;
/** The orchestral riser's strokes, in beats. */
const RISER_STROKES = [0, 0.125, 0.25, 0.375];
const MOTIF_NOTES = 6;
/** Most channels a Mythic of these families plays. */
const MYTHIC_CHANNELS_MAX = 8;
const LEAD = 0;
const BASS = 2;
const COLOR = 3;
const EXTRA = 4;

interface IntroRow {
  card: string;
  name: string;
  set: string;
  type: string;
  tags: string[];
  rarity: string;
  family: string;
  tune?: {
    palette?: Record<string, unknown>;
    tonic?: string;
    mode?: string;
    bpm?: number;
    beatsPerBar?: number;
    bars?: number;
    prog?: unknown[];
    melody?: [number, number][];
    extra?: unknown;
  };
}

interface Descriptors {
  opening: string;
  ending: string;
  accompaniment: string;
  meters: number[];
  forces: string;
}

interface Family {
  id: string;
  palette: Palette;
  paletteOf?: (card: IntroRow) => Palette;
  descriptors: Descriptors;
  build: (s: Spec) => { song: Song };
}

interface Palette {
  modes: string[];
  feel: "slow" | "mid" | "fast";
  style: string;
  center: number;
  alts?: Record<string, number[]>;
  [part: string]: unknown;
}

interface Spec {
  card: IntroRow;
  family: string;
  track: string;
  palette: Palette;
  tonic: string;
  mode: string;
  bpm: number;
  bpb: number;
  bars: number;
  prog: unknown[];
  melody: [number, number][];
  mythic: boolean;
  glint: number;
  extra: unknown;
  limits: unknown;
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
  parts: {
    intro: {
      notes: Note[];
      ccs: { t: number; ch: number; cc: number; value: number }[];
      bends: { t: number; ch: number; value: number }[];
      beats: number;
    };
    body: { notes: Note[]; beats: number };
  };
  post: { fadeOutS?: number; loudnessOverFile?: boolean };
}

interface IntrosIndex {
  INTRO_CARDS: IntroRow[];
  INTRO_FAMILIES: Record<string, Family>;
  INTRO_CONTOURS: number[][];
  INTRO_TAIL_S: number;
  INTRO_MYTHIC_MIN_S: number;
  cardIntro: (card: IntroRow) => { song: Song; tail: number };
}

interface World {
  rows: IntroRow[];
  all: IntroRow[];
  families: Record<string, Family>;
  novel: string[];
  songs: Map<string, Song>;
  drums: number;
  dr: Record<string, number>;
  gm: Record<string, number>;
  kit: Record<string, number>;
  pitch: (key: Song["key"], degree: number) => number;
  riserOpening: string;
  tuttiEnding: string;
  contours: number[][];
  probe: (row: IntroRow) => Song;
}

/** The families this part's rows name, in ruling order. */
const NOVEL = ["heist", "hymn", "monster", "robot", "anthem"];
/** Units filed under another part's family. */
const FILED_ELSEWHERE: Record<string, string> = {
  "core-100": "terminus",
  "felinorsvshumans-046": "human",
  "felinorsvshumans-099": "human",
  "stinkyscape-t-dormant-starship": "starship",
  "stinkyscape-t-meltdown-layer": "drone",
  "stinkyscape-t-propagation-layer": "drone",
  "stinkyscape-t-shield-layer": "drone",
  "stinkyscapeplus-156": "starship",
  "stinkyscapeplus-157": "starship",
};

let world: World | undefined;
let INTRO_TAIL_S = 0;
let INTRO_MYTHIC_MIN_S = 0;

const importMjs = async <T>(...parts: string[]): Promise<T> =>
  (await import(pathToFileURL(join(INTROS, ...parts)).href)) as unknown as T;

async function load(): Promise<World> {
  if (world !== undefined) return world;
  const compose = await importMjs<{
    DR: Record<string, number>;
    DRUMS: number;
    GM: Record<string, number>;
    KIT: Record<string, number>;
  }>("..", "compose.mjs");
  const theory = await importMjs<{ pitch: World["pitch"] }>("..", "theory.mjs");
  const gestures = await importMjs<{ RISER_OPENING: string; TUTTI_ENDING: string }>("gestures.mjs");
  const index = await importMjs<IntrosIndex>("index.mjs");
  INTRO_TAIL_S = index.INTRO_TAIL_S;
  INTRO_MYTHIC_MIN_S = index.INTRO_MYTHIC_MIN_S;
  const filed = new Set((await importMjs<{ CARDS: IntroRow[] }>("cards", "unit.mjs")).CARDS.map((row) => row.card));
  const rows = index.INTRO_CARDS.filter((row) => filed.has(row.card));
  const songs = new Map<string, Song>();
  for (const row of index.INTRO_CARDS) songs.set(row.card, index.cardIntro(row).song);
  world = {
    rows,
    all: index.INTRO_CARDS,
    families: index.INTRO_FAMILIES,
    novel: NOVEL,
    songs,
    drums: compose.DRUMS,
    dr: compose.DR,
    gm: compose.GM,
    kit: compose.KIT,
    pitch: theory.pitch,
    riserOpening: gestures.RISER_OPENING,
    tuttiEnding: gestures.TUTTI_ENDING,
    contours: index.INTRO_CONTOURS,
    probe: (row) => index.cardIntro(row).song,
  };
  return world;
}

/** A probe score of a row under another rarity. */
const probeOf = (seen: World, row: IntroRow, rarity: string): Song =>
  seen.probe({ ...row, card: `${row.card}-${rarity.toLowerCase()}-probe`, rarity });

const intro = (song: Song): Note[] => song.parts.intro.notes;
const fileSeconds = (song: Song): number => (song.parts.intro.beats * 60) / song.bpm + INTRO_TAIL_S;
const programOf = (song: Song, ch: number): number | undefined => song.channels[String(ch)]?.program;

function onProgram(song: Song, program: number): Set<number> {
  return new Set(
    Object.entries(song.channels)
      .filter(([, channel]) => channel.program === program)
      .map(([ch]) => Number(ch)),
  );
}

const endingAt = (song: Song): number => song.parts.intro.beats - END_BEATS;

/** Notes starting in [from, to) beats. */
function within(song: Song, world: World, from: number, to: number, drumsToo = true): Note[] {
  return intro(song).filter((n) => n.t >= from - SLACK_BEATS && n.t < to - SLACK_BEATS && (drumsToo || n.ch !== world.drums));
}

/** Each riser stroke has a crash-2 and a timpani note. */
function opensWithRiser(song: Song, seen: World): boolean {
  const hits = intro(song).filter((n) => n.ch === seen.drums && n.note === seen.dr.crash2);
  const timpani = onProgram(song, seen.gm.timpani as number);
  return RISER_STROKES.every(
    (at) =>
      hits.some((n) => Math.abs(n.t - at) < 1e-6) &&
      intro(song).some((n) => timpani.has(n.ch) && Math.abs(n.t - at) < 1e-6),
  );
}

/** The last crash lands with an orchestra hit, and nothing else starts after it. */
function endsWithTuttiHold(song: Song, seen: World): boolean {
  const notes = intro(song);
  const crashes = notes.filter((n) => n.ch === seen.drums && n.note === seen.dr.crash2);
  if (crashes.length === 0) return false;
  const last = Math.max(...crashes.map((n) => n.t));
  const struck = notes.some((n) => onProgram(song, seen.gm.orchHit as number).has(n.ch) && Math.abs(n.t - last) <= SLACK_BEATS);
  const timpani = onProgram(song, seen.gm.timpani as number);
  const after = notes.some((n) => n.ch !== seen.drums && !timpani.has(n.ch) && n.t > last + SLACK_BEATS);
  return struck && !after;
}

/** Six notes in a row on one channel step out a contour from their first. */
function quotesMotif(song: Song, seen: World): boolean {
  const perChannel = new Map<number, Note[]>();
  for (const n of intro(song)) {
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
      if (seen.contours.some((contour) => contour.every((s, j) => s === steps[j]))) return true;
    }
  }
  return false;
}

/** A family's cards plus a Legendary and a Mythic probe. */
function scoresOf(seen: World, id: string): { card: IntroRow; rarity: string; song: Song }[] {
  const rows = seen.rows.filter((row) => row.family === id);
  const first = rows[0] as IntroRow;
  return [
    ...rows.map((card) => ({ card, rarity: card.rarity, song: seen.songs.get(card.card) as Song })),
    ...["Legendary", "Mythic"].map((rarity) => ({ card: first, rarity, song: probeOf(seen, first, rarity) })),
  ];
}

/** The limits and bans every family of this part is held to. */
function expectFamily(seen: World, id: string): void {
  const family = seen.families[id] as Family;
  const scores = scoresOf(seen, id);
  expect(scores.length, id).toBeGreaterThan(2);
  for (const { card, rarity, song } of scores) {
    const label = `${id} ${card.card} ${rarity}`;
    const music = (song.parts.intro.beats * 60) / song.bpm;
    expect(music, label).toBeGreaterThanOrEqual(MUSIC_INTRO_MIN_S - 1e-9);
    if (rarity === "Mythic") {
      expect(fileSeconds(song), label).toBeGreaterThanOrEqual(INTRO_MYTHIC_MIN_S - 1e-9);
      expect(fileSeconds(song), label).toBeLessThanOrEqual(MUSIC_INTRO_MAX_S + 1e-9);
    } else {
      expect(fileSeconds(song), label).toBeLessThanOrEqual(MUSIC_INTRO_LEGENDARY_MAX_S + 1e-9);
    }
    expect(family.descriptors.meters, label).toContain(song.beatsPerBar);
    expect(opensWithRiser(song, seen), label).toBe(false);
    expect(endsWithTuttiHold(song, seen), label).toBe(false);
    expect(quotesMotif(song, seen), label).toBe(false);
    expect(intro(song).some((n) => n.ch === seen.drums && n.note === seen.dr.crash2), label).toBe(false);
    expect(onProgram(song, seen.gm.timpani as number).size, label).toBe(0);
    expect(onProgram(song, seen.gm.orchHit as number).size, label).toBe(0);
    expect(song.parts.intro.beats, label).toBeGreaterThan(OPEN_BEATS + END_BEATS);
    expect((song.parts.intro.beats - OPEN_BEATS - END_BEATS) % song.beatsPerBar, label).toBe(0);
  }
  const legendary = scores.filter((score) => score.rarity !== "Mythic");
  const mythic = scores.filter((score) => score.rarity === "Mythic");
  for (const long of mythic) for (const short of legendary) expect(fileSeconds(long.song), `${id} ${long.card.card}`).toBeGreaterThan(fileSeconds(short.song));
  // A Mythic adds a voice or two, not an orchestra.
  for (const { card, song } of mythic) expect(Object.keys(song.channels).length, `${id} ${card.card}`).toBeLessThanOrEqual(MYTHIC_CHANNELS_MAX);
}

/** The drum channel's program, if any. */
const kitOf = (song: Song, seen: World): number | undefined => programOf(song, seen.drums);

describe("R5834000–R5834004 the units' families", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5834000 the Units that steal take the heist family's caper, held to what every family of this part is", () => {
    // intro-spell-themes.test.ts (R5835000) checks the heist gestures.
    expect(seen.rows.filter((row) => row.family === "heist").length).toBe(6);
    expectFamily(seen, "heist");
  });

  it("R5834001 the Units that sing take the hymn family's chorale, held to what every family of this part is", () => {
    // intro-spell-themes.test.ts (R5835001) checks the hymn gestures.
    expect(seen.rows.filter((row) => row.family === "hymn").length).toBe(4);
    expectFamily(seen, "hymn");
  });

  it("R5834002 the monster family's stings stomp in on a taiko and crush", () => {
    expectFamily(seen, "monster");
    for (const { card, song } of scoresOf(seen, "monster")) {
      const label = `monster ${card.card}`;
      expect(kitOf(song, seen), label).toBe(seen.kit.room);
      // Stomp: two taiko hits and a floor tom inside the first beat.
      const open = within(song, seen, 0, OPEN_BEATS);
      const taiko = onProgram(song, seen.gm.taiko as number);
      expect(taiko.size, label).toBeGreaterThan(0);
      expect(open.filter((n) => taiko.has(n.ch)).length, label).toBe(2);
      expect(open.some((n) => n.ch === seen.drums && n.note === seen.dr.floorTom), label).toBe(true);
      // Lurch: off-beat stabs over toms.
      const body = within(song, seen, OPEN_BEATS, endingAt(song));
      const stabs = body.filter((n) => n.ch === 1);
      expect(stabs.some((n) => Math.abs((n.t - OPEN_BEATS) % 1) > 0.2), label).toBe(true);
      expect(body.some((n) => n.ch === seen.drums && n.note === seen.dr.tomLo), label).toBe(true);
      // Crush: one unison hit, lead sagging, then silence.
      const crush = within(song, seen, endingAt(song), song.parts.intro.beats);
      expect(Math.max(...crush.map((n) => n.t)) - endingAt(song), label).toBeLessThan(SLACK_BEATS * 2);
      for (const ch of [LEAD, BASS, EXTRA]) expect(crush.some((n) => n.ch === ch), `${label} ch ${ch}`).toBe(true);
      expect(song.parts.intro.bends.some((b) => b.ch === LEAD && b.value < 0 && b.t >= endingAt(song) - 1e-9), label).toBe(true);
    }
  });

  it("R5834003 the robot family's stings boot up on crystal sixteenths and power down", () => {
    expectFamily(seen, "robot");
    for (const { card, song } of scoresOf(seen, "robot")) {
      const label = `robot ${card.card}`;
      expect(kitOf(song, seen), label).toBe(seen.kit.tr808);
      // Boot-up: a swelling arpeggio over a kick.
      const open = within(song, seen, 0, OPEN_BEATS);
      const blips = open.filter((n) => n.ch === COLOR).sort((a, b) => a.t - b.t);
      expect(blips.length, label).toBe(4);
      expect(blips[3]?.vel, label).toBeGreaterThan(blips[0]?.vel as number);
      expect(open.some((n) => n.ch === seen.drums && n.note === seen.dr.kick), label).toBe(true);
      // Servo: sixteenths, a pulse and four kicks a bar.
      const body = within(song, seen, OPEN_BEATS, endingAt(song));
      expect(body.filter((n) => n.ch === COLOR).length, label).toBeGreaterThanOrEqual(16);
      expect(body.filter((n) => n.ch === BASS).length, label).toBeGreaterThanOrEqual(8);
      expect(body.filter((n) => n.ch === seen.drums && n.note === seen.dr.kick).length, label).toBeGreaterThanOrEqual(8);
      // Power-down: eight falling blips, one stab, silence.
      const down = within(song, seen, endingAt(song), song.parts.intro.beats);
      const run = down.filter((n) => n.ch === COLOR).sort((a, b) => a.t - b.t);
      expect(run.length, label).toBe(8);
      for (let i = 1; i < run.length; i += 1) expect(run[i]?.note, label).toBeLessThan(run[i - 1]?.note as number);
      const stab = down.filter((n) => n.t - endingAt(song) > 1.9);
      expect(stab.some((n) => n.ch === LEAD), label).toBe(true);
      expect(stab.some((n) => n.ch === BASS), label).toBe(true);
      expect(Math.max(...down.map((n) => n.t)) - endingAt(song), label).toBeLessThan(2 + SLACK_BEATS);
    }
    const mythic = scoresOf(seen, "robot").filter((score) => score.rarity === "Mythic");
    expect(mythic.length).toBeGreaterThan(1);
    for (const { card, song } of mythic) {
      const grown = within(song, seen, OPEN_BEATS, OPEN_BEATS + song.beatsPerBar, false).filter((n) => n.ch === COLOR);
      expect(grown.length, `robot ${card.card}`).toBeGreaterThanOrEqual(32);
    }
  });

  it("R5834004 the anthem family's stings blow a whistle and chant", () => {
    expectFamily(seen, "anthem");
    for (const { card, song } of scoresOf(seen, "anthem")) {
      const label = `anthem ${card.card}`;
      expect(kitOf(song, seen), label).toBe(seen.kit.standard);
      const whistle = onProgram(song, seen.gm.whistle as number);
      expect(whistle.has(EXTRA), label).toBe(true);
      // Whistle-call: three blasts and a snare pickup.
      const open = within(song, seen, 0, OPEN_BEATS);
      expect(open.filter((n) => whistle.has(n.ch)).length, label).toBe(3);
      expect(open.filter((n) => n.ch === seen.drums && n.note === seen.dr.snare).length, label).toBe(2);
      // Terrace chant, last two bars: kick on one and three, snare on two and four.
      const body = within(song, seen, endingAt(song) - 2 * song.beatsPerBar, endingAt(song));
      const beat = (n: Note): number => (((Math.round(n.t - endingAt(song)) % song.beatsPerBar) + song.beatsPerBar) % song.beatsPerBar);
      const kicks = body.filter((n) => n.ch === seen.drums && n.note === seen.dr.kick);
      const snares = body.filter((n) => n.ch === seen.drums && n.note === seen.dr.snare);
      expect(kicks.every((n) => beat(n) % 2 === 0), label).toBe(true);
      expect(snares.every((n) => beat(n) % 2 === 1), label).toBe(true);
      expect(snares.length, label).toBeGreaterThanOrEqual(4);
      expect(body.filter((n) => n.ch === 1).every((n) => beat(n) % 2 === 1), label).toBe(true);
      // Full-time: whistle and one stab with a kick, then silence.
      const stab = within(song, seen, endingAt(song), song.parts.intro.beats);
      expect(Math.max(...stab.map((n) => n.t)) - endingAt(song), label).toBeLessThan(SLACK_BEATS * 2);
      expect(stab.some((n) => whistle.has(n.ch)), label).toBe(true);
      expect(stab.some((n) => n.ch === 1), label).toBe(true);
      expect(stab.some((n) => n.ch === seen.drums && n.note === seen.dr.kick), label).toBe(true);
    }
  });
});

describe("R5834000 the units' rows", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5834000 names a themed family in every row and none the generic unit palette", () => {
    expect(seen.rows.length).toBe(50);
    for (const row of seen.rows) {
      expect(row.family, row.card).not.toBe("unit");
      expect(seen.novel, row.card).toContain(row.family);
      expect(["Legendary", "Mythic"], row.card).toContain(row.rarity);
    }
    for (const id of seen.novel) expect(seen.rows.some((row) => row.family === id), id).toBe(true);
    expect(new Set(seen.rows.map((row) => row.card)).size).toBe(seen.rows.length);
    // Every row says why in a comment above its family.
    const lines = readFileSync(join(INTROS, "cards", "unit.mjs"), "utf8").split("\n");
    lines.forEach((text, i) => {
      if (!text.includes('family: "')) return;
      expect(lines[i - 1]?.trimStart().startsWith("//"), `line ${i + 1}`).toBe(true);
    });
  });

  it("R5834002 R5834003 R5834004 keeps every monster, robot and anthem card in its family's forces: no row swaps its palette", () => {
    const own = seen.all.filter((row) => ["monster", "robot", "anthem"].includes(row.family));
    expect(own.length).toBeGreaterThan(0);
    for (const row of own) expect(row.tune?.palette, row.card).toBeUndefined();
  });

  it("R5834000 files the Units it gave another part's family in that family's file, inside the limits", () => {
    for (const [card, family] of Object.entries(FILED_ELSEWHERE)) {
      const row = seen.all.find((r) => r.card === card);
      expect(row, card).toBeDefined();
      expect(row?.family, card).toBe(family);
      expect(seen.rows.some((r) => r.card === card), card).toBe(false);
      const song = seen.songs.get(card) as Song;
      const music = (song.parts.intro.beats * 60) / song.bpm;
      expect(music, card).toBeGreaterThanOrEqual(MUSIC_INTRO_MIN_S - 1e-9);
      if (row?.rarity === "Mythic") {
        expect(fileSeconds(song), card).toBeGreaterThanOrEqual(INTRO_MYTHIC_MIN_S - 1e-9);
        expect(fileSeconds(song), card).toBeLessThanOrEqual(MUSIC_INTRO_MAX_S + 1e-9);
      } else {
        expect(fileSeconds(song), card).toBeLessThanOrEqual(MUSIC_INTRO_LEGENDARY_MAX_S + 1e-9);
      }
    }
  });

  it("R5834003 every Mythic of the units outlasts every Legendary of the units, and no two cards share a score", () => {
    const long = seen.rows.filter((row) => row.rarity === "Mythic").map((row) => fileSeconds(seen.songs.get(row.card) as Song));
    const short = seen.rows.filter((row) => row.rarity !== "Mythic").map((row) => fileSeconds(seen.songs.get(row.card) as Song));
    expect(Math.min(...long)).toBeGreaterThan(Math.max(...short));
    const scores = seen.rows.map((row) => JSON.stringify((seen.songs.get(row.card) as Song).parts.intro));
    expect(new Set(scores).size).toBe(scores.length);
  });

  it("R5834000 gives the five families of its rows an opening, an ending and an accompaniment no other family shares", () => {
    const triples = new Map<string, string[]>();
    for (const family of Object.values(seen.families)) {
      const triple = [family.descriptors.opening, family.descriptors.ending, family.descriptors.accompaniment].join(" / ");
      triples.set(triple, [...(triples.get(triple) ?? []), family.id]);
    }
    for (const id of seen.novel) {
      const family = seen.families[id] as Family;
      const triple = [family.descriptors.opening, family.descriptors.ending, family.descriptors.accompaniment].join(" / ");
      expect(triples.get(triple), id).toEqual([id]);
      expect(family.descriptors.opening, id).not.toBe(seen.riserOpening);
      expect(family.descriptors.ending, id).not.toBe(seen.tuttiEnding);
      expect(family.descriptors.forces, id).not.toBe("orchestral");
    }
    for (const a of seen.novel) {
      for (const b of seen.novel) {
        if (a === b) continue;
        const x = (seen.families[a] as Family).descriptors;
        const y = (seen.families[b] as Family).descriptors;
        expect(x.opening, `${a}/${b}`).not.toBe(y.opening);
        expect(x.ending, `${a}/${b}`).not.toBe(y.ending);
        expect(x.accompaniment, `${a}/${b}`).not.toBe(y.accompaniment);
      }
    }
  });
});
