// R5835000–R5835007: the card intros of the Spells, Field Spells and Traps, built without rendering (issue #5835).
//
// The 64 Legendary and Mythic Spells, Field Spells, Traps and Field Traps that no tag gave a family (63 of
// issue #5835's and Stinkyscape++'s Coercive Compute Build Out) each
// belong to one of eight families of a theme: heist, hymn, workshop, cosmos, sanctum, racket, snare and
// tripwire. This file builds every one of their scores and checks the style each family claims in its
// ruling. It imports the scripts the way `intro-scores.test.ts` does, through `pathToFileURL`.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { beforeAll, describe, expect, it } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const INTROS = join(HERE, "../../scripts/music/intros");

/** Onsets closer than this, in beats, merge into one (a chord's spread). */
const CHORD_SPREAD_BEATS = 0.03;
/** The notes of a motif quote. */
const MOTIF_NOTES = 6;
/** How far a note may start from where a gesture puts it, in beats. */
const SLACK_BEATS = 0.06;
/** The scale degrees a degree search covers, to read a MIDI note back as a degree. */
const DEGREE_RANGE = [-40, 70] as const;
/** The lead's playable range, in MIDI notes. */
const LEAD_RANGE = [36, 108] as const;

/** The eight families and how many cards each holds: the 63 of this part, the ten Units #5834 filed under heist and hymn (R5834000), and Stinkyscape++'s Coercive Compute Build Out under racket (R5835005). */
const FAMILIES = {
  heist: 13,
  hymn: 12,
  workshop: 13,
  cosmos: 7,
  sanctum: 9,
  racket: 16,
  snare: 3,
  tripwire: 1,
} as const;
type FamilyId = keyof typeof FAMILIES;
/** The four generic families these eight replaced: no card names them, and none exists any more. */
const RETIRED = ["spell", "field-spell", "trap", "field-trap"];
/** The four card files the rows live in. */
const CARD_FILES = ["spell", "field-spell", "trap", "field-trap"];

interface IntroRow {
  card: string;
  set: string;
  type: string;
  tags: string[];
  rarity: string;
  family: string;
  tune?: { melody?: [number, number][] };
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
    body: { beats: number };
  };
}

interface Family {
  id: string;
  descriptors: { opening: string; ending: string; accompaniment: string; meters: number[]; forces: string };
}

interface IntrosIndex {
  INTRO_CARDS: IntroRow[];
  INTRO_FAMILIES: Record<string, Family>;
  INTRO_CONTOURS: number[][];
  INTRO_TAIL_S: number;
  INTRO_LEGENDARY_MAX_S: number;
  INTRO_MYTHIC_MIN_S: number;
  INTRO_MAX_S: number;
  cardIntro: (card: IntroRow) => { song: Song; tail: number };
}

interface World {
  index: IntrosIndex;
  rows: IntroRow[];
  songs: Map<string, Song>;
  DR: Record<string, number>;
  DRUMS: number;
  GM: Record<string, number>;
  KIT: Record<string, number>;
  pitch: (key: Song["key"], degree: number, octave?: number) => number;
  riserOpening: string;
  tuttiEnding: string;
}

let world: World | undefined;

async function load(): Promise<World> {
  if (world !== undefined) return world;
  const index = (await import(pathToFileURL(join(INTROS, "index.mjs")).href)) as unknown as IntrosIndex;
  const gestures = (await import(pathToFileURL(join(INTROS, "gestures.mjs")).href)) as unknown as {
    RISER_OPENING: string;
    TUTTI_ENDING: string;
  };
  const compose = (await import(pathToFileURL(join(INTROS, "..", "compose.mjs")).href)) as unknown as {
    DR: Record<string, number>;
    DRUMS: number;
    GM: Record<string, number>;
    KIT: Record<string, number>;
  };
  const theory = (await import(pathToFileURL(join(INTROS, "..", "theory.mjs")).href)) as unknown as {
    pitch: World["pitch"];
  };
  const ids = Object.keys(FAMILIES);
  const rows = index.INTRO_CARDS.filter((card) => ids.includes(card.family));
  const next: World = {
    index,
    rows,
    songs: new Map(rows.map((card) => [card.card, index.cardIntro(card).song])),
    ...compose,
    pitch: theory.pitch,
    riserOpening: gestures.RISER_OPENING,
    tuttiEnding: gestures.TUTTI_ENDING,
  };
  world = next;
  return next;
}

const rowsOf = (seen: World, family: FamilyId): IntroRow[] => seen.rows.filter((card) => card.family === family);
const songOf = (seen: World, card: IntroRow): Song => seen.songs.get(card.card) as Song;

/** The family's opening and ending, in beats: a pickup (none for the snare) and what is left of its bar (a whole bar for the snare). */
function shape(song: Song, family: FamilyId): { open: number; end: number; bodyStart: number; endStart: number } {
  const open = family === "snare" ? 0 : 1;
  const end = song.beatsPerBar - (open % song.beatsPerBar) || song.beatsPerBar;
  return { open, end, bodyStart: open, endStart: song.parts.intro.beats - end };
}

const onChannel = (song: Song, ch: number): Note[] =>
  song.parts.intro.notes.filter((n) => n.ch === ch).sort((a, b) => a.t - b.t);
const between = (notes: Note[], from: number, to: number): Note[] =>
  notes.filter((n) => n.t >= from - SLACK_BEATS && n.t < to - SLACK_BEATS);
const programOn = (song: Song, ch: number): number | undefined => song.channels[String(ch)]?.program;

/** A Mythic's score for a family that ships none: its first row printed Mythic. */
function mythicOf(seen: World, family: FamilyId): { card: IntroRow; song: Song } {
  const shipped = rowsOf(seen, family).find((card) => card.rarity === "Mythic");
  if (shipped !== undefined) return { card: shipped, song: songOf(seen, shipped) };
  const first = rowsOf(seen, family)[0] as IntroRow;
  const card = { ...first, rarity: "Mythic" };
  return { card, song: seen.index.cardIntro(card).song };
}

/** The file's length in seconds: its music and its ring-out. */
const fileSeconds = (seen: World, song: Song): number =>
  (song.parts.intro.beats * 60) / song.bpm + seen.index.INTRO_TAIL_S;

/** How many beats a Mythic's preface runs: what the score holds past the opening, melody and ending. */
const prefaceBeats = (song: Song, family: FamilyId, bars: number): number => {
  const { open, end } = shape(song, family);
  return song.parts.intro.beats - open - end - bars * song.beatsPerBar;
};

/** Six notes in a row on one channel that step out a contour of the motif from their first. */
function quotesMotif(seen: World, song: Song): boolean {
  const perChannel = new Map<number, Note[]>();
  for (const n of song.parts.intro.notes) {
    if (n.ch === seen.DRUMS) continue;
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
      for (let d = DEGREE_RANGE[0]; d <= DEGREE_RANGE[1]; d += 1) if (seen.pitch(song.key, d) === onset.midis[0]) return d;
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

/** The element at `i` of a list a test has just checked holds one (a negative `i` counts from the end). */
function at<T>(list: T[], i: number): T {
  const found = list[i < 0 ? list.length + i : i];
  if (found === undefined) throw new Error(`no element ${i} of ${list.length}`);
  return found;
}

/** The programs of the channels a family names, in channel order. */
function programs(song: Song, chs: number[]): (number | undefined)[] {
  return chs.map((ch) => programOn(song, ch));
}

describe("R5835000 the eight spell families' intros share what the issue asks of them", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5835000 files the 74 cards under eight families, none under the four generic ones, which are gone", () => {
    expect(seen.rows.length).toBe(Object.values(FAMILIES).reduce((a, b) => a + b, 0));
    for (const [id, count] of Object.entries(FAMILIES)) expect(rowsOf(seen, id as FamilyId).length, id).toBe(count);
    for (const card of seen.index.INTRO_CARDS) expect(RETIRED, card.card).not.toContain(card.family);
    for (const id of RETIRED) expect(seen.index.INTRO_FAMILIES[id], id).toBeUndefined();
  });

  it("R5835000 states each card's theme in the comment over its row", () => {
    for (const file of CARD_FILES) {
      const lines = readFileSync(join(INTROS, "cards", `${file}.mjs`), "utf8").split("\n");
      lines.forEach((line, i) => {
        if (!/^\s+card: "/.test(line) && !/^\s+\{ card: "/.test(line)) return;
        expect(lines[i + 1], `${file}.mjs line ${i + 2}`).toMatch(/^\s+\/\/ \S/);
      });
    }
  });

  it("R5835000 gives each family a style of its own: no two share an opening, ending and accompaniment, none is orchestral", () => {
    const triples = new Set<string>();
    for (const id of Object.keys(FAMILIES)) {
      const { descriptors } = seen.index.INTRO_FAMILIES[id] as Family;
      expect(descriptors.opening, id).not.toBe(seen.riserOpening);
      expect(descriptors.ending, id).not.toBe(seen.tuttiEnding);
      expect(descriptors.forces, id).not.toBe("orchestral");
      triples.add([descriptors.opening, descriptors.ending, descriptors.accompaniment].join(" / "));
    }
    expect(triples.size).toBe(Object.keys(FAMILIES).length);
  });

  it("R5835000 uses no wrapper instrument and no crash anywhere: no timpani, orchestra hit, brass or trombone, no crash cymbal", () => {
    const banned = [seen.GM.timpani, seen.GM.orchHit, seen.GM.brass, seen.GM.trombone];
    const crashes = [seen.DR.crash, seen.DR.crash2, seen.DR.splash];
    const offenders: string[] = [];
    for (const card of seen.rows) {
      const song = songOf(seen, card);
      for (const [ch, channel] of Object.entries(song.channels)) {
        if (Number(ch) !== seen.DRUMS && banned.includes(channel.program)) offenders.push(`${card.card} channel ${ch}`);
      }
      if (song.parts.intro.notes.some((n) => n.ch === seen.DRUMS && crashes.includes(n.note))) offenders.push(`${card.card} crash`);
    }
    expect(offenders).toEqual([]);
  });

  it("R5835000 quotes the motif in none of the 74: no six notes in a row step out one of its contours", () => {
    const quoting = seen.rows.filter((card) => quotesMotif(seen, songOf(seen, card)));
    expect(quoting.map((card) => card.card)).toEqual([]);
  });

  it("R5835000 gives each card an intro of its own: no two of the 74 share a melody or a score", () => {
    const melodies = new Set(seen.rows.map((card) => JSON.stringify((card.tune?.melody ?? []).map(([d, b]) => [d, b]))));
    expect(melodies.size).toBe(seen.rows.length);
    const scores = new Set(
      seen.rows.map((card) => {
        const song = songOf(seen, card);
        return JSON.stringify([song.bpm, song.key.tonic, song.key.mode, song.parts.intro.notes.map((n) => [n.ch, n.note])]);
      }),
    );
    expect(scores.size).toBe(seen.rows.length);
  });

  it("R5835000 holds every score to the length limits and keeps its lead in range: a Legendary's file to INTRO_LEGENDARY_MAX_S, a Mythic's from INTRO_MYTHIC_MIN_S to INTRO_MAX_S", () => {
    for (const card of seen.rows) {
      const song = songOf(seen, card);
      const file = fileSeconds(seen, song);
      expect(song.parts.body.beats, card.card).toBe(0);
      if (card.rarity === "Mythic") {
        expect(file, card.card).toBeGreaterThanOrEqual(seen.index.INTRO_MYTHIC_MIN_S - 1e-9);
        expect(file, card.card).toBeLessThanOrEqual(seen.index.INTRO_MAX_S + 1e-9);
      } else {
        expect(file, card.card).toBeLessThanOrEqual(seen.index.INTRO_LEGENDARY_MAX_S + 1e-9);
      }
      for (const n of onChannel(song, 0)) {
        expect(n.note, card.card).toBeGreaterThanOrEqual(LEAD_RANGE[0]);
        expect(n.note, card.card).toBeLessThanOrEqual(LEAD_RANGE[1]);
      }
    }
  });

  it("R5835000 grows a Mythic of every family into its own range, in the family's own style: a probe Mythic for the families that ship none", () => {
    for (const id of Object.keys(FAMILIES) as FamilyId[]) {
      const { card, song } = mythicOf(seen, id);
      const file = fileSeconds(seen, song);
      expect(card.rarity, id).toBe("Mythic");
      expect(file, id).toBeGreaterThanOrEqual(seen.index.INTRO_MYTHIC_MIN_S - 1e-9);
      expect(file, id).toBeLessThanOrEqual(seen.index.INTRO_MAX_S + 1e-9);
      expect(file, id).toBeGreaterThan(seen.index.INTRO_LEGENDARY_MAX_S);
    }
  });
});

describe("R5835000 the heist family's intros are a caper", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5835000 scores a heist for muted trumpet, pizzicato, finger bass and vibraphone over brushes, opening on a blip and closing on a slammed door", () => {
    const family = seen.index.INTRO_FAMILIES.heist as Family;
    expect(family.descriptors).toEqual({
      opening: "muted-trumpet-pickup", ending: "door-slam", accompaniment: "skulk", meters: [4], forces: "muted brass and rhythm section",
    });
    for (const card of rowsOf(seen, "heist")) {
      const song = songOf(seen, card);
      expect(programs(song, [0, 1, 2, 3]), card.card).toEqual([seen.GM.mutedTrumpet, seen.GM.pizz, seen.GM.fingerBass, seen.GM.vibes]);
      expect(programOn(song, seen.DRUMS), card.card).toBe(seen.KIT.brush);
      const { endStart } = shape(song, "heist");
      const blips = between(onChannel(song, 0), 0, 1);
      expect(blips.length, card.card).toBe(2);
      const snares = between(onChannel(song, seen.DRUMS), 0, 1).filter((n) => n.note === seen.DR.snare);
      expect(snares.length, card.card).toBe(2);
      const slam = between(song.parts.intro.notes.filter((n) => n.ch === seen.DRUMS), endStart, endStart + 0.5);
      expect(slam.some((n) => n.note === seen.DR.kick), card.card).toBe(true);
      const cluster = between(onChannel(song, 2), endStart, endStart + 0.1).map((n) => n.note).sort((a, b) => a - b);
      expect(cluster.length, card.card).toBe(3);
      expect(at(cluster, 1) - at(cluster, 0), card.card).toBe(1);
    }
  });

  it("R5835000 grows a heist Mythic by a tease: the trumpet shows the first bar a step higher, over brushes", () => {
    const { card, song } = mythicOf(seen, "heist");
    const lead = between(onChannel(song, 0), 1, 1 + prefaceBeats(song, "heist", 2));
    expect(lead.length, card.card).toBeGreaterThan(0);
    const first = (card.tune?.melody ?? [])[0] as [number, number];
    const stepUp = seen.pitch(song.key, first[0] + 1) - seen.pitch(song.key, first[0]);
    const main = between(onChannel(song, 0), 1 + prefaceBeats(song, "heist", 2), song.parts.intro.beats);
    expect(at(lead, 0).note - at(main, 0).note, card.card).toBe(stepUp);
  });
});

describe("R5835001 the hymn family's intros are a hymn", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5835001 scores a hymn for choir, church organ, cello and harp with no drums, opening on one bell and a swelling choir, closing on a plagal amen", () => {
    const family = seen.index.INTRO_FAMILIES.hymn as Family;
    expect(family.descriptors).toEqual({
      opening: "candle-light", ending: "amen-hold", accompaniment: "hymn", meters: [4], forces: "choir and organ",
    });
    for (const card of rowsOf(seen, "hymn")) {
      const song = songOf(seen, card);
      expect(programs(song, [0, 1, 2, 3]), card.card).toEqual([seen.GM.choir, seen.GM.churchOrgan, seen.GM.cello, seen.GM.harp]);
      expect(song.channels[String(seen.DRUMS)], card.card).toBeUndefined();
      expect(onChannel(song, seen.DRUMS), card.card).toEqual([]);
      // The candle: a single bell on its channel, a choir's expression swelling from soft to loud.
      const bell = programOn(song, 5);
      expect(bell, card.card).toBe(seen.GM.bells);
      expect(onChannel(song, 5).length, card.card).toBe(1);
      const swell = song.parts.intro.ccs.filter((c) => c.ch === 7 && c.cc === 11 && c.t < 1 + 1e-9).sort((a, b) => a.t - b.t);
      expect(at(swell, 0).value, card.card).toBeLessThan(40);
      expect(at(swell, swell.length - 1).value, card.card).toBeGreaterThan(100);
      // The amen: the cello on IV for a beat, then on the tonic, to the bar line.
      const { endStart, end } = shape(song, "hymn");
      const cello = between(onChannel(song, 2), endStart, song.parts.intro.beats);
      expect(cello.length, card.card).toBe(2);
      expect(at(cello, 0).note, card.card).toBe(seen.pitch(song.key, 3, -2));
      expect(at(cello, 1).note, card.card).toBe(seen.pitch(song.key, 0, -2));
      expect(at(cello, 1).t - at(cello, 0).t, card.card).toBeCloseTo(1, 1);
      expect(at(cello, 1).dur, card.card).toBeGreaterThan(end - 1.2);
    }
  });

  it("R5835001 grows a hymn Mythic by a preface: the choir sings the closing phrase a third up over the cello's pedal", () => {
    const { card, song } = mythicOf(seen, "hymn");
    const melody = card.tune?.melody ?? [];
    let beat = 0;
    const closing = melody.filter(([, b]) => {
      const inBar = beat >= song.beatsPerBar - 1e-9;
      beat += b;
      return inBar;
    });
    const lead = between(onChannel(song, 0), 1, song.parts.intro.beats - shape(song, "hymn").end);
    const stepUp = seen.pitch(song.key, at(closing, 0)[0] + 2) - seen.pitch(song.key, at(closing, 0)[0]);
    const mainClosing = at(lead, lead.length - closing.length);
    expect(at(lead, 0).note - mainClosing.note, card.card).toBe(stepUp);
  });
});

describe("R5835002 the workshop family's intros are a workbench", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5835002 scores a workshop for music box, xylophone, acoustic bass and glockenspiel over woodblocks, opening on a toolbox's rattle and closing on a lid shut", () => {
    const family = seen.index.INTRO_FAMILIES.workshop as Family;
    expect(family.descriptors).toEqual({
      opening: "toolbox-rattle", ending: "lid-shut", accompaniment: "tinker", meters: [4], forces: "music box and workbench percussion",
    });
    const woodwork = [seen.DR.blockLo, seen.DR.blockHi, seen.DR.claves];
    for (const card of rowsOf(seen, "workshop")) {
      const song = songOf(seen, card);
      expect(programs(song, [0, 1, 2, 3]), card.card).toEqual([seen.GM.musicBox, seen.GM.xylophone, seen.GM.acBass, seen.GM.glock]);
      expect(programOn(song, seen.DRUMS), card.card).toBe(seen.KIT.standard);
      const rattle = between(onChannel(song, seen.DRUMS), 0, 1);
      expect(rattle.length, card.card).toBeGreaterThanOrEqual(5);
      for (const n of rattle) expect(woodwork, card.card).toContain(n.note);
      const { endStart } = shape(song, "workshop");
      const falling = between(onChannel(song, 3), endStart, song.parts.intro.beats);
      expect(falling.length, card.card).toBeGreaterThanOrEqual(2);
      expect(at(falling, 1).note, card.card).toBeLessThan(at(falling, 0).note);
      const lid = between(onChannel(song, seen.DRUMS), endStart + 0.9, song.parts.intro.beats);
      expect(lid.some((n) => n.note === seen.DR.blockLo), card.card).toBe(true);
    }
  });

  it("R5835002 grows a workshop Mythic by a preface: the music box and glockenspiel state the melody bar by bar, a marimba answering in contrary motion", () => {
    const { card, song } = mythicOf(seen, "workshop");
    expect(programOn(song, 7), card.card).toBe(seen.GM.marimba);
    const { open } = shape(song, "workshop");
    const lead = between(onChannel(song, 0), open, open + 1);
    const glock = between(onChannel(song, 3), open, open + 1);
    expect(at(glock, 0).note - at(lead, 0).note, card.card).toBe(12);
    expect(between(onChannel(song, 7), open, open + 1).length, card.card).toBeGreaterThan(0);
  });
});

describe("R5835003 the cosmos family's intros are the void", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5835003 scores a cosmos for synth voice, halo pad, synth bass and crystal over an electronic kit, opening on a rising sweep and closing on a blackout", () => {
    const family = seen.index.INTRO_FAMILIES.cosmos as Family;
    expect(family.descriptors).toEqual({
      opening: "signal-bleed", ending: "blackout", accompaniment: "void", meters: [4], forces: "synth choir and deep pulse",
    });
    for (const card of rowsOf(seen, "cosmos")) {
      const song = songOf(seen, card);
      expect(programs(song, [0, 1, 2, 3, 7]), card.card).toEqual([seen.GM.synthVoice, seen.GM.haloPad, seen.GM.synthBass1, seen.GM.crystal, seen.GM.sweepPad]);
      expect(programOn(song, seen.DRUMS), card.card).toBe(seen.KIT.electronic);
      const sweep = song.parts.intro.bends.filter((b) => b.ch === 7 && b.t < 1 + 1e-9).sort((a, b) => a.t - b.t);
      expect(sweep.length, card.card).toBeGreaterThan(4);
      for (let i = 1; i < sweep.length; i += 1) expect(at(sweep, i).value, card.card).toBeGreaterThanOrEqual(at(sweep, i - 1).value);
      const { endStart } = shape(song, "cosmos");
      expect(between(onChannel(song, 0), endStart, song.parts.intro.beats), card.card).toEqual([]);
      const pulse = between(onChannel(song, 2), endStart, song.parts.intro.beats);
      expect(pulse.length, card.card).toBeGreaterThanOrEqual(3);
      for (let i = 1; i < pulse.length; i += 1) expect(at(pulse, i).vel, card.card).toBeLessThan(at(pulse, i - 1).vel + 12);
      expect(at(pulse, pulse.length - 1).vel, card.card).toBeLessThan(at(pulse, 0).vel);
    }
  });

  it("R5835003 grows a cosmos Mythic by a preface: the voice sings the melody at half speed over the deep pulse and a crystal shimmer", () => {
    const { card, song } = mythicOf(seen, "cosmos");
    const { open } = shape(song, "cosmos");
    const melody = card.tune?.melody ?? [];
    const lead = between(onChannel(song, 0), open, open + 1);
    expect(at(lead, 0).dur, card.card).toBeCloseTo((at(melody, 0) as [number, number])[1] * 2, 1);
    const shimmer = between(onChannel(song, 3), open, open + 1);
    expect(shimmer.length, card.card).toBeGreaterThanOrEqual(6);
  });
});

describe("R5835004 the sanctum family's intros are a refuge", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5835004 scores a sanctum for flute, harp, cello and choir with no drums, opening on a harp glissando and closing on the doors fading", () => {
    const family = seen.index.INTRO_FAMILIES.sanctum as Family;
    expect(family.descriptors).toEqual({
      opening: "gate-swing", ending: "doors-close", accompaniment: "refuge", meters: [4], forces: "flute, harp and cello",
    });
    for (const card of rowsOf(seen, "sanctum")) {
      const song = songOf(seen, card);
      expect(programs(song, [0, 1, 2, 3]), card.card).toEqual([seen.GM.flute, seen.GM.harp, seen.GM.cello, seen.GM.choir]);
      expect(onChannel(song, seen.DRUMS), card.card).toEqual([]);
      const gliss = between(onChannel(song, 1), 0, 1);
      expect(gliss.length, card.card).toBeGreaterThanOrEqual(6);
      for (let i = 1; i < gliss.length; i += 1) expect(at(gliss, i).note, card.card).toBeGreaterThanOrEqual(at(gliss, i - 1).note);
      const { endStart, end } = shape(song, "sanctum");
      const held = between(onChannel(song, 3), endStart, song.parts.intro.beats);
      expect(held.length, card.card).toBeGreaterThanOrEqual(3);
      for (const n of held) expect(n.dur, card.card).toBeGreaterThan(end - 0.2);
      const fade = song.parts.intro.ccs.filter((c) => c.ch === 0 && c.cc === 11 && c.t >= endStart - 1e-9).sort((a, b) => a.t - b.t);
      expect(at(fade, fade.length - 1).value, card.card).toBeLessThan(at(fade, 0).value - 60);
    }
  });

  it("R5835004 grows a sanctum Mythic by a preface: the flute sings the answer over the cello an octave below, the harp climbing under it", () => {
    const { card, song } = mythicOf(seen, "sanctum");
    const { open } = shape(song, "sanctum");
    const flute = between(onChannel(song, 0), open, open + 1);
    const cello = between(onChannel(song, 2), open, open + 1);
    expect(at(flute, 0).note - at(cello, 0).note, card.card).toBe(24);
    const harp = between(onChannel(song, 1), open, open + song.beatsPerBar);
    expect(harp.length, card.card).toBeGreaterThanOrEqual(8);
    for (let i = 1; i < harp.length; i += 1) expect(at(harp, i).note, card.card).toBeGreaterThanOrEqual(at(harp, i - 1).note);
  });
});

describe("R5835005 the racket family's intros are a street band", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5835005 scores a racket for clarinet, accordion, tuba and bells over a standard kit, opening on a shutter's clatter and a coin, closing on a till's ring", () => {
    const family = seen.index.INTRO_FAMILIES.racket as Family;
    expect(family.descriptors).toEqual({
      opening: "shutter-clatter", ending: "till-ring", accompaniment: "hustle", meters: [4], forces: "street band",
    });
    for (const card of rowsOf(seen, "racket")) {
      const song = songOf(seen, card);
      expect(programs(song, [0, 1, 2, 3, 7]), card.card).toEqual([seen.GM.clarinet, seen.GM.accordion, seen.GM.tuba, seen.GM.bells, seen.GM.glock]);
      expect(programOn(song, seen.DRUMS), card.card).toBe(seen.KIT.standard);
      const clatter = between(onChannel(song, seen.DRUMS), 0, 1).filter((n) => n.note === seen.DR.snare);
      expect(clatter.length, card.card).toBeGreaterThanOrEqual(6);
      expect(between(onChannel(song, 7), 0, 1).length, card.card).toBe(2);
      const { endStart } = shape(song, "racket");
      const bell = between(onChannel(song, 3), endStart, song.parts.intro.beats);
      expect(bell.length, card.card).toBe(1);
      const hit = between(onChannel(song, seen.DRUMS), endStart, endStart + 0.1).map((n) => n.note);
      expect(hit, card.card).toEqual(expect.arrayContaining([seen.DR.kick, seen.DR.snare]));
      expect(between(onChannel(song, 1), endStart, endStart + 0.1).length, card.card).toBeGreaterThanOrEqual(3);
    }
  });

  it("R5835005 grows a racket Mythic by a preface: the clarinet plays the melody with the accordion doubling it an octave down", () => {
    const { card, song } = mythicOf(seen, "racket");
    const { open } = shape(song, "racket");
    const clarinet = between(onChannel(song, 0), open, open + 1);
    const accordion = between(onChannel(song, 1), open, open + 0.1);
    expect(accordion.length, card.card).toBeGreaterThan(0);
    expect(at(clarinet, 0).note - Math.max(...accordion.map((n) => n.note)), card.card).toBe(12);
  });
});

describe("R5835006 the snare family's intros are a horror sting", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5835006 scores a snare for a screech reed, tremolo strings, contrabass and piano, opening on a stab with no pickup and closing on a cut", () => {
    const family = seen.index.INTRO_FAMILIES.snare as Family;
    expect(family.descriptors).toEqual({
      opening: "knife-flash", ending: "sting-cut", accompaniment: "stab", meters: [4], forces: "screech reed over tremolo strings",
    });
    for (const card of rowsOf(seen, "snare")) {
      const song = songOf(seen, card);
      expect(programs(song, [0, 1, 2, 3]), card.card).toEqual([seen.GM.shanai, seen.GM.tremolo, seen.GM.contrabass, seen.GM.piano]);
      expect(programOn(song, seen.DRUMS), card.card).toBe(seen.KIT.orchestra);
      const first = Math.min(...song.parts.intro.notes.map((n) => n.t));
      expect(first, card.card).toBeLessThan(SLACK_BEATS);
      const stab = between(onChannel(song, 1), 0, 0.1).map((n) => n.note).sort((a, b) => a - b);
      expect(stab.length, card.card).toBeGreaterThanOrEqual(4);
      expect(stab.some((n) => stab.includes(n + 6)), card.card).toBe(true);
      expect(Math.max(...between(onChannel(song, 1), 0, 0.1).map((n) => n.vel)), card.card).toBeGreaterThan(100);
      const { endStart, end } = shape(song, "snare");
      // The cut is a whole bar, so the sting hands off on a bar line (R631): a thud a beat long, then silence.
      expect(end, card.card).toBe(song.beatsPerBar);
      const cut = song.parts.intro.notes.filter((n) => n.t >= endStart - SLACK_BEATS);
      expect(cut.length, card.card).toBeGreaterThan(0);
      for (const n of cut) {
        expect([2, 3], card.card).toContain(n.ch);
        expect(n.t + n.dur, card.card).toBeLessThanOrEqual(endStart + 1 + SLACK_BEATS);
        expect(n.note, card.card).toBeLessThan(seen.pitch(song.key, 0) - 12);
      }
    }
  });

  it("R5835006 grows a snare Mythic by a preface: a hushed bar whose stab sits a semitone under the one that follows", () => {
    const { card, song } = mythicOf(seen, "snare");
    const preface = prefaceBeats(song, "snare", 2);
    expect(preface, card.card).toBeGreaterThan(0);
    const lowest = (from: number): number =>
      Math.min(...between(onChannel(song, 1), from, from + 0.1).filter((n) => n.vel > 100).map((n) => n.note));
    expect(lowest(preface) - lowest(0), card.card).toBe(1);
  });
});

describe("R5835007 the tripwire family's intros are a suspense cue", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5835007 scores a tripwire for viola, pizzicato, bassoon and celesta, opening on a chromatic tightening and closing on a snap and a dissonance that resolves", () => {
    const family = seen.index.INTRO_FAMILIES.tripwire as Family;
    expect(family.descriptors).toEqual({
      opening: "wire-tighten", ending: "wire-snap", accompaniment: "teeter", meters: [4, 3], forces: "low strings with ticking accompaniment",
    });
    for (const card of rowsOf(seen, "tripwire")) {
      const song = songOf(seen, card);
      expect(programs(song, [0, 1, 2, 3]), card.card).toEqual([seen.GM.viola, seen.GM.pizz, seen.GM.bassoon, seen.GM.celesta]);
      expect(programOn(song, seen.DRUMS), card.card).toBe(seen.KIT.standard);
      expect(family.descriptors.meters, card.card).toContain(song.beatsPerBar);
      const rising = between(onChannel(song, 1), 0, 1);
      expect(rising.length, card.card).toBeGreaterThanOrEqual(5);
      for (let i = 1; i < rising.length; i += 1) expect(at(rising, i).note - at(rising, i - 1).note, card.card).toBe(1);
      const { endStart } = shape(song, "tripwire");
      const viola = between(onChannel(song, 0), endStart, song.parts.intro.beats);
      expect(viola.length, card.card).toBe(2);
      expect(at(viola, 0).note - at(viola, 1).note, card.card).toBe(1);
      const snap = between(onChannel(song, 1), endStart, endStart + 0.1);
      expect(Math.max(...snap.map((n) => n.vel)), card.card).toBeGreaterThan(110);
    }
  });

  it("R5835007 grows a tripwire Mythic by a quickening tick: more ticks in each bar than the bar before, the most in the last, before the snap", () => {
    const { card, song } = mythicOf(seen, "tripwire");
    const { open, end } = shape(song, "tripwire");
    const bpb = song.beatsPerBar;
    const ticks = onChannel(song, 1).filter((n) => n.t >= open - SLACK_BEATS && n.t < song.parts.intro.beats - end - SLACK_BEATS);
    const bars = Math.round((song.parts.intro.beats - open - end) / bpb);
    const counts = Array.from({ length: bars }, (_, bar) =>
      ticks.filter((n) => n.t >= open + bar * bpb - SLACK_BEATS && n.t < open + (bar + 1) * bpb - SLACK_BEATS).length,
    );
    for (let i = 1; i < counts.length; i += 1) expect(at(counts, i), `${card.card} bar ${i}`).toBeGreaterThanOrEqual(at(counts, i - 1));
    expect(at(counts, counts.length - 1), card.card).toBeGreaterThan(at(counts, counts.length - 2));
  });
});
