// R5834000–R5834004: the card intros of the Units no tag gives a family (issue #5834).
//
// Five families of this part's own (heist, hymn, monster, robot and anthem, under
// `scripts/music/intros/families/units/`) and the four families the other rows borrow. Each
// family's test builds its cards' scores and checks the style it claims: the opening, the
// ending and the accompaniment in the notes, not only in the descriptors.
//
// The foundation's `intro-scores` and `intro-sameness` suites go through `index.mjs`, which does
// not register these families until the tree's reconcile (issue #5825), so this file derives
// the intros itself and never imports `index.mjs`.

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

/** Reconcile: delete these limits once index.mjs registers the units/ families; copied from index.mjs. */
const INTRO_TAIL_S = 1.2;
const INTRO_MYTHIC_MIN_S = 9.25;
/** The opening and the ending every family of this part plays, in beats: together one bar. */
const OPEN_BEATS = 1;
const END_BEATS = 3;
/** How far an onset may drift from its beat, in beats (the humanize of a hand-played part). */
const SLACK_BEATS = 0.05;
/** Onsets closer than this, in beats, merge into one (a chord's spread). */
const CHORD_SPREAD_BEATS = 0.03;
/** The cymbal-roll strokes of the orchestral riser, in beats from the intro's top. */
const RISER_STROKES = [0, 0.125, 0.25, 0.375];
/** The notes of a motif quote. */
const MOTIF_NOTES = 6;
/** A Mythic of these families plays on this many channels at most (the orchestral wrapper's takes fifteen). */
const MYTHIC_CHANNELS_MAX = 8;
/** The main channels the families in this part share: the lead, the second, the bass and the color. */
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

interface Rng {
  next: () => number;
  pick: <T>(list: T[]) => T;
  chance: (p: number) => boolean;
}

interface World {
  rows: IntroRow[];
  families: Record<string, Family>;
  novel: string[];
  borrowed: string[];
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

/** The families this part defines, in ruling order, and the families its other rows borrow. */
const NOVEL = ["heist", "hymn", "monster", "robot", "anthem"];
const BORROWED = ["terminus", "human", "starship", "drone"];

let world: World | undefined;

const importMjs = async <T>(...parts: string[]): Promise<T> =>
  (await import(pathToFileURL(join(INTROS, ...parts)).href)) as unknown as T;

async function load(): Promise<World> {
  if (world !== undefined) return world;
  const compose = await importMjs<{
    DR: Record<string, number>;
    DRUMS: number;
    GM: Record<string, number>;
    KIT: Record<string, number>;
    MOTIF_CELL: [number, number][];
  }>("..", "compose.mjs");
  const theory = await importMjs<{
    TONIC: Record<string, number>;
    rng: (seed: number) => Rng;
    seedOf: (text: string) => number;
    pitch: World["pitch"];
  }>("..", "theory.mjs");
  const gestures = await importMjs<{ RISER_OPENING: string; TUTTI_ENDING: string; INTRO_SET_GLINT: Record<string, number> }>("gestures.mjs");
  const cards = await importMjs<{ CARDS: IntroRow[] }>("cards", "unit.mjs");
  const families: Record<string, Family> = {};
  for (const id of [...NOVEL.map((n) => `units/${n}`), ...BORROWED]) {
    const loaded = await importMjs<{ FAMILY: Family }>("families", `${id}.mjs`);
    families[loaded.FAMILY.id] = loaded.FAMILY;
  }
  const derive = makeDeriver(compose, theory, gestures.INTRO_SET_GLINT, families);
  const songs = new Map<string, Song>();
  for (const row of cards.CARDS) songs.set(row.card, derive.cardIntro(row).song);
  world = {
    rows: cards.CARDS,
    families,
    novel: NOVEL,
    borrowed: BORROWED,
    songs,
    drums: compose.DRUMS,
    dr: compose.DR,
    gm: compose.GM,
    kit: compose.KIT,
    pitch: theory.pitch,
    riserOpening: gestures.RISER_OPENING,
    tuttiEnding: gestures.TUTTI_ENDING,
    contours: derive.contours,
    probe: (row) => derive.cardIntro(row).song,
  };
  return world;
}

/** The score of a card that is not in the file: a row of the family under a rarity (a probe of its Mythic). */
const probeOf = (seen: World, row: IntroRow, rarity: string): Song =>
  seen.probe({ ...row, card: `${row.card}-${rarity.toLowerCase()}-probe`, rarity });

/**
 * Reconcile: delete this copy once index.mjs registers the units/ families; copied from index.mjs.
 * The derivation of an intro's spec from its card and its `tune`, and `cardIntro` over it.
 */
function makeDeriver(
  compose: { MOTIF_CELL: [number, number][] },
  theory: { TONIC: Record<string, number>; rng: (seed: number) => Rng; seedOf: (text: string) => number },
  setGlint: Record<string, number>,
  families: Record<string, Family>,
) {
  const { MOTIF_CELL } = compose;
  const { TONIC, rng, seedOf } = theory;
  const limits = { tailS: INTRO_TAIL_S, mythicMinS: INTRO_MYTHIC_MIN_S, spanS: [MUSIC_INTRO_MIN_S, 5] };
  const feels = { slow: [4.2, 4.95], mid: [3.7, 4.6], fast: [3.2, 4.1] };
  const tonics = Object.keys(TONIC);
  const sets = ["Core", "Classic", "Classic+", "Meditative", "Meditative+", "Stinkyscape", "Training Grounds", "Stinkyscape+", "Infinite Assault", "Felinors vs Humans"];
  const contours = [
    MOTIF_CELL.map(([step]) => step),
    [0, -1, -3, -2, -1, 0],
    [0, 2, 4, 3, 2, 0],
    [0, 1, 4, 3, 1, 0],
    [0, 1, 3, 4, 3, 2],
  ];
  const cells: Record<number, number[][]> = {
    4: [MOTIF_CELL.map(([, beats]) => beats), [0.75, 0.25, 1.5, 0.5, 0.5, 0.5], [0.5, 0.5, 1, 0.5, 0.5, 1], [0.25, 0.25, 2, 0.5, 0.5, 0.5]],
    3: [[0.5, 0.5, 1, 0.5, 0.25, 0.25], [0.25, 0.25, 1.5, 0.5, 0.25, 0.25], [0.5, 0.25, 0.25, 1, 0.5, 0.5]],
  };
  const answers: Record<number, [number, number][][]> = {
    4: [
      [[4, 0.5], [3, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
      [[2, 1], [1, 0.5], [-1, 0.5], [0, 2]],
      [[5, 0.5], [4, 0.5], [1, 1], [0, 2]],
      [[4, 1], [6, 0.5], [7, 2.5]],
      [[3, 0.5], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]],
      [[6, 0.5], [4, 0.5], [6, 1], [7, 2]],
    ],
    3: [
      [[1, 0.5], [-1, 0.5], [0, 2]],
      [[2, 1], [1, 0.5], [0, 1.5]],
      [[4, 0.5], [6, 0.5], [7, 2]],
    ],
  };
  type Progs = { 4: unknown; alt4: unknown[]; 3: unknown[] };
  const progressions: Record<string, Progs> = {
    major: { 4: ["I", ["V", "I"]], alt4: [[["I", "IV"], ["V", "I"]], [["I", "vi"], ["IV", "I"]], [["vi", "IV"], ["V", "I"]]], 3: [["I", "IV", ["V", "I"]], ["I", "vi", ["V", "I"]], ["I", "V", "I"]] },
    minor: { 4: ["i", ["V+", "i"]], alt4: [[["i", "VI"], ["V+", "i"]], [["i", "iv"], ["V+", "i"]], [["VI", "iv"], ["V+", "i"]]], 3: [["i", "iv", ["V+", "i"]], ["i", "VI", ["V+", "i"]], ["i", "VII", "i"]] },
    harmonic: { 4: ["i", ["V", "i"]], alt4: [[["i", "iv"], ["V", "i"]], [["i", "VI"], ["V", "i"]], [["iv", "VI"], ["V", "i"]]], 3: [["i", "iv", ["V", "i"]], ["i", "V", "i"], ["i", "VI", ["V", "i"]]] },
    dorian: { 4: ["i", ["IV", "i"]], alt4: [[["i", "VII"], ["IV", "i"]], [["i", "III"], ["IV", "i"]]], 3: [["i", "IV", "i"], ["i", "VII", ["IV", "i"]]] },
    mixolydian: { 4: ["I", ["VII", "I"]], alt4: [[["I", "IV"], ["VII", "I"]], [["I", "v"], ["IV", "I"]]], 3: [["I", "VII", "I"], ["I", "IV", ["VII", "I"]]] },
    lydian: { 4: ["I", ["II", "I"]], alt4: [[["I", "V"], ["II", "I"]], [["I", "vi"], ["II", "I"]]], 3: [["I", "II", "I"], ["I", "vi", ["II", "I"]]] },
    phrygian: { 4: ["i", ["II", "i"]], alt4: [[["i", "vii"], ["II", "i"]], [["i", "iv"], ["II", "i"]]], 3: [["i", "II", "i"], ["i", "iv", ["II", "i"]]] },
  };
  const waltzStyles = new Set(["pizz", "carnival", "sparkle", "swell", "baroque", "bounce", "chime"]);
  const waltzChance = 0.3;

  function melodyOf(r: Rng, bpb: number): [number, number][] {
    const anchor = r.pick([4, 4, 0, 2]);
    const contour = r.pick(contours);
    const cell = r.pick(cells[bpb] as number[][]);
    const motif = contour.map((step, i): [number, number] => [anchor + step, cell[i] as number]);
    const answer = r.pick(answers[bpb] as [number, number][][]);
    if (bpb === 4) return [...motif, ...answer];
    const lift = r.pick([1, 2, -1]);
    const again = r.pick(cells[3] as number[][]);
    return [...motif, ...contour.map((step, i): [number, number] => [anchor + lift + step, again[i] as number]), ...answer];
  }

  const beatsOf = (notes: [number, number][]) => notes.reduce((sum, [, beats]) => sum + beats, 0);

  function introSpec(card: IntroRow): Spec {
    const family = families[card.family];
    if (family === undefined) throw new Error(`intro ${card.card}: no family ${card.family}`);
    const r = rng(seedOf(`intro:${card.card}`));
    const tune = card.tune ?? {};
    const base = family.paletteOf?.(card) ?? family.palette;
    const palette: Palette = { ...base };
    for (const [part, options] of Object.entries(base.alts ?? {})) palette[part] = r.pick(options);
    Object.assign(palette, tune.palette ?? {});
    const tonic = tune.tonic ?? r.pick(tonics);
    const setAt = Math.max(0, sets.indexOf(card.set));
    const preferred = palette.modes[setAt % palette.modes.length] as string;
    const mode = tune.mode ?? (r.chance(0.65) ? preferred : r.pick(palette.modes));
    const waltz = waltzStyles.has(palette.style) && r.chance(waltzChance) && tune.bpm === undefined;
    const bpb = tune.beatsPerBar ?? (waltz ? 3 : 4);
    const bars = tune.bars ?? (bpb === 3 ? 3 : 2);
    const [lo, hi] = feels[palette.feel] as [number, number];
    const span = lo + r.next() * (hi - lo);
    const bpm = tune.bpm ?? Math.round((bars * bpb * 60) / span);
    const derived = bpb === 4 || bpb === 3 ? melodyOf(r, bpb) : null;
    const melody = tune.melody ?? derived;
    const progs = progressions[mode] as Progs;
    const prog = tune.prog ?? (bpb === 3 ? (r.pick(progs[3]) as unknown[]) : r.chance(0.4) ? (progs[4] as unknown[]) : (r.pick(progs.alt4) as unknown[]));
    const seconds = (bars * bpb * 60) / bpm;
    if (melody === null || Math.abs(beatsOf(melody) - bars * bpb) > 1e-9) throw new Error(`intro ${card.card}: its melody does not fill its bars`);
    if (prog.length !== bars) throw new Error(`intro ${card.card}: its progression has ${prog.length} bars, not ${bars}`);
    if (seconds < MUSIC_INTRO_MIN_S - 1e-9 || seconds > 5 + 1e-9) throw new Error(`intro ${card.card}: ${seconds.toFixed(2)} s is outside 3–5 s`);
    return {
      card, family: card.family, track: `intro-${card.card}`, palette, tonic, mode, bpm, bpb, bars, prog, melody,
      mythic: card.rarity === "Mythic", glint: setGlint[card.set] ?? (setGlint["Classic+"] as number), extra: tune.extra ?? null, limits,
    };
  }

  function cardIntro(card: IntroRow): { song: Song; tail: number } {
    const s = introSpec(card);
    const { song } = (families[card.family] as Family).build(s);
    if (song.id !== s.track) throw new Error(`intro ${card.card}: its build changed its id to ${song.id}`);
    if (song.parts.body.beats !== 0) throw new Error(`intro ${card.card}: its build left body beats`);
    return { song, tail: INTRO_TAIL_S };
  }

  return { cardIntro, contours };
}

/* ----- reading a score ----- */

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

/** Where the ending begins, in beats from the intro's top. */
const endingAt = (song: Song): number => song.parts.intro.beats - END_BEATS;

/** The notes that start inside [from, to) beats of the intro, drums included unless `drumsToo` is false. */
function within(song: Song, world: World, from: number, to: number, drumsToo = true): Note[] {
  return intro(song).filter((n) => n.t >= from - SLACK_BEATS && n.t < to - SLACK_BEATS && (drumsToo || n.ch !== world.drums));
}

/** At each riser stroke a crash-2 drum note and a timpani note land together. */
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

/** A family's cards from the file, and a Legendary and a Mythic probe of it (the family may print no Mythic yet). */
function scoresOf(seen: World, id: string): { card: IntroRow; rarity: string; song: Song }[] {
  const rows = seen.rows.filter((row) => row.family === id);
  const first = rows[0] as IntroRow;
  return [
    ...rows.map((card) => ({ card, rarity: card.rarity, song: seen.songs.get(card.card) as Song })),
    ...["Legendary", "Mythic"].map((rarity) => ({ card: first, rarity, song: probeOf(seen, first, rarity) })),
  ];
}

/** What every family of this part is held to: the limits, the meter, no orchestral fanfare, no motif, no timpani. */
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
  // A Mythic grows in the family's own style: it adds a voice or two, not an orchestra's twelve.
  for (const { card, song } of mythic) expect(Object.keys(song.channels).length, `${id} ${card.card}`).toBeLessThanOrEqual(MYTHIC_CHANNELS_MAX);
}

/** The kit a family plays its drums on (the program on the drum channel), or undefined when it plays none. */
const kitOf = (song: Song, seen: World): number | undefined => programOf(song, seen.drums);

describe("R5834000–R5834004 the units' families", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5834000 the heist family's stings sneak in on brushes and shut the vault", () => {
    expectFamily(seen, "heist");
    for (const { card, song } of scoresOf(seen, "heist")) {
      const label = `heist ${card.card}`;
      expect(kitOf(song, seen), label).toBe(seen.kit.brush);
      // Brush-roll: four brushed snares swelling inside the first beat, and a hat tick.
      const open = within(song, seen, 0, OPEN_BEATS);
      const snares = open.filter((n) => n.ch === seen.drums && n.note === seen.dr.snare);
      expect(snares.length, label).toBe(4);
      expect(snares[3]?.vel, label).toBeGreaterThan(snares[0]?.vel as number);
      expect(open.some((n) => n.ch === seen.drums && n.note === seen.dr.pedal), label).toBe(true);
      expect(open.some((n) => n.ch !== seen.drums), label).toBe(false);
      // Sneak: a walking bass of quarters under offbeat chicks.
      const bars = within(song, seen, OPEN_BEATS, endingAt(song));
      expect(bars.filter((n) => n.ch === BASS).length, label).toBeGreaterThanOrEqual(8);
      expect(bars.filter((n) => n.ch === 1).length, label).toBeGreaterThanOrEqual(8);
      // Vault-shut: a low thump, a chick and a hat tick together, then nothing starts.
      const shut = within(song, seen, endingAt(song), song.parts.intro.beats);
      const last = Math.max(...shut.map((n) => n.t));
      expect(last - endingAt(song), label).toBeLessThan(SLACK_BEATS * 2);
      expect(shut.some((n) => n.ch === BASS), label).toBe(true);
      expect(shut.some((n) => n.ch === 1), label).toBe(true);
      expect(shut.some((n) => n.ch === seen.drums && n.note === seen.dr.pedal), label).toBe(true);
      expect(shut.some((n) => n.ch === LEAD), label).toBe(false);
    }
  });

  it("R5834001 the hymn family's stings call on bells and sing to an amen, with no drums", () => {
    expectFamily(seen, "hymn");
    for (const { card, song } of scoresOf(seen, "hymn")) {
      const label = `hymn ${card.card}`;
      expect(song.channels[String(seen.drums)], label).toBeUndefined();
      expect(intro(song).some((n) => n.ch === seen.drums), label).toBe(false);
      // Bell-call: two solo bell strikes with the choir swelling in on expression.
      const open = within(song, seen, 0, OPEN_BEATS);
      const bells = open.filter((n) => n.ch === COLOR);
      expect(bells.length, label).toBe(2);
      const swell = song.parts.intro.ccs.filter((c) => c.ch === EXTRA && c.cc === 11 && c.t < OPEN_BEATS + 1e-9);
      expect(swell.length, label).toBeGreaterThan(4);
      expect(swell[swell.length - 1]?.value, label).toBeGreaterThan(swell[0]?.value as number);
      // Chorale: organ pads, choir blocks and bass roots in the body.
      const body = within(song, seen, OPEN_BEATS, endingAt(song));
      for (const ch of [1, BASS, EXTRA]) expect(body.some((n) => n.ch === ch), `${label} ch ${ch}`).toBe(true);
      // Amen: two chords, the fourth then the tonic held to the bar line, no hit after the second.
      const amen = within(song, seen, endingAt(song), song.parts.intro.beats);
      const onsets = [...new Set(amen.map((n) => Math.round((n.t - endingAt(song)) * 10) / 10))].sort();
      expect(onsets, label).toEqual([0, 1]);
      const home = amen.filter((n) => n.t - endingAt(song) > 0.5);
      expect(Math.min(...home.map((n) => n.dur)), label).toBeGreaterThan(1.5);
    }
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
      // Lurch: halting stabs, off the grid of the beat, over toms.
      const body = within(song, seen, OPEN_BEATS, endingAt(song));
      const stabs = body.filter((n) => n.ch === 1);
      expect(stabs.some((n) => Math.abs((n.t - OPEN_BEATS) % 1) > 0.2), label).toBe(true);
      expect(body.some((n) => n.ch === seen.drums && n.note === seen.dr.tomLo), label).toBe(true);
      // Crush: one unison hit, its lead sagging, and nothing starts after it.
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
      // Boot-up: a sixteenth arpeggio swelling over a kick inside the first beat.
      const open = within(song, seen, 0, OPEN_BEATS);
      const blips = open.filter((n) => n.ch === COLOR).sort((a, b) => a.t - b.t);
      expect(blips.length, label).toBe(4);
      expect(blips[3]?.vel, label).toBeGreaterThan(blips[0]?.vel as number);
      expect(open.some((n) => n.ch === seen.drums && n.note === seen.dr.kick), label).toBe(true);
      // Servo: the arpeggio in sixteenths, a pulse and four kicks a bar under the phrase.
      const body = within(song, seen, OPEN_BEATS, endingAt(song));
      expect(body.filter((n) => n.ch === COLOR).length, label).toBeGreaterThanOrEqual(16);
      expect(body.filter((n) => n.ch === BASS).length, label).toBeGreaterThanOrEqual(8);
      expect(body.filter((n) => n.ch === seen.drums && n.note === seen.dr.kick).length, label).toBeGreaterThanOrEqual(8);
      // Power-down: eight blips falling, then one stab on the lead and the bass, and silence.
      const down = within(song, seen, endingAt(song), song.parts.intro.beats);
      const run = down.filter((n) => n.ch === COLOR).sort((a, b) => a.t - b.t);
      expect(run.length, label).toBe(8);
      for (let i = 1; i < run.length; i += 1) expect(run[i]?.note, label).toBeLessThan(run[i - 1]?.note as number);
      const stab = down.filter((n) => n.t - endingAt(song) > 1.9);
      expect(stab.some((n) => n.ch === LEAD), label).toBe(true);
      expect(stab.some((n) => n.ch === BASS), label).toBe(true);
      expect(Math.max(...down.map((n) => n.t)) - endingAt(song), label).toBeLessThan(2 + SLACK_BEATS);
      // Its Mythic's arpeggio runs at double time: thirty-second notes of a beat's quarter.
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
      // Whistle-call: three whistle blasts and a snare pickup, no cymbal.
      const open = within(song, seen, 0, OPEN_BEATS);
      expect(open.filter((n) => whistle.has(n.ch)).length, label).toBe(3);
      expect(open.filter((n) => n.ch === seen.drums && n.note === seen.dr.snare).length, label).toBe(2);
      // Terrace chant: oom-pah, kick on one and three, snare on two and four.
      // (the last two bars: a Mythic's bars before them double the snare)
      const body = within(song, seen, endingAt(song) - 2 * song.beatsPerBar, endingAt(song));
      const beat = (n: Note): number => (((Math.round(n.t - endingAt(song)) % song.beatsPerBar) + song.beatsPerBar) % song.beatsPerBar);
      const kicks = body.filter((n) => n.ch === seen.drums && n.note === seen.dr.kick);
      const snares = body.filter((n) => n.ch === seen.drums && n.note === seen.dr.snare);
      expect(kicks.every((n) => beat(n) % 2 === 0), label).toBe(true);
      expect(snares.every((n) => beat(n) % 2 === 1), label).toBe(true);
      expect(snares.length, label).toBeGreaterThanOrEqual(4);
      expect(body.filter((n) => n.ch === 1).every((n) => beat(n) % 2 === 1), label).toBe(true);
      // Full-time: the whistle and one unison stab with a kick, and nothing starts after.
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
    expect(seen.rows.length).toBe(56);
    for (const row of seen.rows) {
      expect(row.family, row.card).not.toBe("unit");
      expect([...seen.novel, ...seen.borrowed], row.card).toContain(row.family);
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

  it("R5834000 builds the rows that borrow another family's module unchanged inside the limits", () => {
    const borrowed = seen.rows.filter((row) => seen.borrowed.includes(row.family));
    expect(borrowed.map((row) => row.card).sort()).toEqual(
      [
        "core-100",
        "felinorsvshumans-046",
        "felinorsvshumans-099",
        "stinkyscape-t-dormant-starship",
        "stinkyscape-t-meltdown-layer",
        "stinkyscape-t-propagation-layer",
        "stinkyscape-t-shield-layer",
        "stinkyscapeplus-156",
        "stinkyscapeplus-157",
      ].sort(),
    );
    for (const row of borrowed) {
      const song = seen.songs.get(row.card) as Song;
      const music = (song.parts.intro.beats * 60) / song.bpm;
      expect(music, row.card).toBeGreaterThanOrEqual(MUSIC_INTRO_MIN_S - 1e-9);
      if (row.rarity === "Mythic") {
        expect(fileSeconds(song), row.card).toBeGreaterThanOrEqual(INTRO_MYTHIC_MIN_S - 1e-9);
        expect(fileSeconds(song), row.card).toBeLessThanOrEqual(MUSIC_INTRO_MAX_S + 1e-9);
      } else {
        expect(fileSeconds(song), row.card).toBeLessThanOrEqual(MUSIC_INTRO_LEGENDARY_MAX_S + 1e-9);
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

  it("R5834000 gives the five new families an opening, an ending and an accompaniment no other family shares", () => {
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
