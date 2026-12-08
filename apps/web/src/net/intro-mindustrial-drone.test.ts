// R5829000, R5829001: the Mindustrial and Drone Core families' card intros (issue #5829, part of #5825).
//
// Mindustrial is a factory: a stuttering square lead, anvils in a seven-eighth ostinato, a steam-hiss
// riser and a piston ending. Drone Core is a swarm: detuned saws, a rising whine and a cut to silence.
// Neither uses the orchestral wrapper. This file builds each family's scores and checks the style they
// claim. It imports the scripts the way `intro-scores.test.ts` does, through `pathToFileURL`.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { beforeAll, describe, expect, it } from "vitest";

import { MUSIC_INTRO_MIN_S } from "../audio/constants.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const INTROS = join(HERE, "../../scripts/music/intros");

/** Onsets closer than this, in beats, merge into one (a chord's spread), as the sameness check reads them. */
const CHORD_SPREAD_BEATS = 0.03;
/** The notes of a motif quote. */
const MOTIF_NOTES = 6;
/** The Drone Core ending's silence: nothing sounds in the last this many beats of the music. */
const SILENCE_BEATS = 2.5;
/** The Mindustrial ending's length in beats, and the Drone Core's. */
const ENDING_BEATS = 3;
/** The melody's length: two bars of 4/4. */
const MELODY_BEATS = 8;

interface IntroRow {
  card: string;
  set: string;
  tags: string[];
  rarity: string;
  family: string;
}

interface Descriptors {
  opening: string;
  ending: string;
  accompaniment: string;
  meters: number[];
  forces: string;
}

interface Note {
  t: number;
  dur: number;
  ch: number;
  note: number;
  vel: number;
}

interface Bend {
  t: number;
  ch: number;
  value: number;
}

interface Song {
  id: string;
  bpm: number;
  beatsPerBar: number;
  key: { tonic: number; steps: number[]; mode: string };
  channels: Record<string, { program: number }>;
  parts: { intro: { notes: Note[]; bends: Bend[]; beats: number }; body: { beats: number } };
}

interface Index {
  INTRO_CARDS: IntroRow[];
  INTRO_FAMILIES: Record<string, { id: string; descriptors: Descriptors }>;
  INTRO_CONTOURS: number[][];
  INTRO_LEGENDARY_MAX_S: number;
  INTRO_MYTHIC_MIN_S: number;
  INTRO_MAX_S: number;
  cardIntro: (card: IntroRow) => { song: Song; tail: number };
}

interface Built {
  card: IntroRow;
  song: Song;
  /** The file's length in seconds, the ring-out included. */
  file: number;
}

interface Drums {
  kick: number;
  crash: number;
  crash2: number;
  rideBell: number;
  blockHi: number;
  shaker: number;
}

interface Programs {
  square: number;
  saw: number;
  taiko: number;
  timpani: number;
  orchHit: number;
  brass: number;
  choir: number;
  tremolo: number;
  trombone: number;
}

interface World {
  index: Index;
  drums: number;
  dr: Drums;
  gm: Programs;
  pitch: (key: Song["key"], degree: number) => number;
  mindustrial: Built[];
  drone: Built[];
}

let world: World | undefined;

async function load(): Promise<World> {
  if (world !== undefined) return world;
  const index = (await import(pathToFileURL(join(INTROS, "index.mjs")).href)) as unknown as Index;
  const compose = (await import(pathToFileURL(join(INTROS, "..", "compose.mjs")).href)) as unknown as {
    DR: Drums;
    DRUMS: number;
    GM: Programs;
  };
  const theory = (await import(pathToFileURL(join(INTROS, "..", "theory.mjs")).href)) as unknown as {
    pitch: (key: Song["key"], degree: number) => number;
  };
  const familyOf = (id: string): Built[] =>
    index.INTRO_CARDS.filter((card) => card.family === id).map((card) => {
      const { song, tail } = index.cardIntro(card);
      return { card, song, file: (song.parts.intro.beats * 60) / song.bpm + tail };
    });
  world = {
    index,
    drums: compose.DRUMS,
    dr: compose.DR,
    gm: compose.GM,
    pitch: theory.pitch,
    mindustrial: familyOf("mindustrial"),
    drone: familyOf("drone"),
  };
  return world;
}

/** The channels whose instrument is one of `programs`. */
function onPrograms(song: Song, programs: number[]): Set<number> {
  return new Set(
    Object.entries(song.channels)
      .filter(([, channel]) => programs.includes(channel.program))
      .map(([ch]) => Number(ch)),
  );
}

/** The pitched notes of one channel, in order. */
const channelNotes = (song: Song, ch: number): Note[] =>
  song.parts.intro.notes.filter((n) => n.ch === ch).sort((a, b) => a.t - b.t);

/** What the sameness check reads: six onsets in a row on one channel that step out one of the contours. */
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

/** The orchestral wrapper's forces: crash-2, a timpani, an orchestra hit, brass, a choir, tremolo strings or a trombone. */
function wrapperForces(song: Song, seen: World): string[] {
  const found: string[] = [];
  if (song.parts.intro.notes.some((n) => n.ch === seen.drums && n.note === seen.dr.crash2)) found.push("crash-2");
  const programs = Object.entries({
    timpani: seen.gm.timpani,
    orchHit: seen.gm.orchHit,
    brass: seen.gm.brass,
    choir: seen.gm.choir,
    tremolo: seen.gm.tremolo,
    trombone: seen.gm.trombone,
  });
  for (const [name, program] of programs) if (onPrograms(song, [program]).size > 0) found.push(name);
  return found;
}

/** The notes of the file's intro that sound in beats [from, to) of it. */
const between = (song: Song, from: number, to: number): Note[] =>
  song.parts.intro.notes.filter((n) => n.t >= from - 1e-9 && n.t < to - 1e-9);

/** The family's scores fit the limits and outlast one another as a rarity says. */
function expectLimits(seen: World, built: Built[]): void {
  const legendary = built.filter((b) => b.card.rarity === "Legendary");
  const mythic = built.filter((b) => b.card.rarity === "Mythic");
  expect(mythic.length).toBeGreaterThan(0);
  expect(legendary.length).toBeGreaterThan(0);
  for (const { card, song, file } of built) {
    expect((song.parts.intro.beats * 60) / song.bpm, card.card).toBeGreaterThanOrEqual(MUSIC_INTRO_MIN_S - 1e-9);
    expect(song.parts.body.beats, card.card).toBe(0);
    if (card.rarity === "Mythic") {
      expect(file, card.card).toBeGreaterThanOrEqual(seen.index.INTRO_MYTHIC_MIN_S - 1e-9);
      expect(file, card.card).toBeLessThanOrEqual(seen.index.INTRO_MAX_S + 1e-9);
    } else {
      expect(file, card.card).toBeLessThanOrEqual(seen.index.INTRO_LEGENDARY_MAX_S + 1e-9);
    }
  }
  const longest = Math.max(...legendary.map((b) => b.file));
  const fewest = Math.max(...legendary.map((b) => b.song.parts.intro.beats));
  for (const { card, song, file } of mythic) {
    expect(file, card.card).toBeGreaterThan(longest);
    expect(song.parts.intro.beats, card.card).toBeGreaterThan(fewest);
  }
}

/** A module's code without its comments. */
const codeOf = (file: string): string =>
  readFileSync(join(INTROS, "families", file), "utf8")
    .split("\n")
    .filter((line) => !/^\s*(\/\/|\/?\*)/.test(line))
    .join("\n");

/** The one element of `list` at `i`, which a test has already counted in. */
function at<T>(list: T[], i: number): T {
  const found = list[i < 0 ? list.length + i : i];
  if (found === undefined) throw new Error(`no element ${i} of ${list.length}`);
  return found;
}

/** A family of the index by its id. */
function familyOf(seen: World, id: string): { id: string; descriptors: Descriptors } {
  const family = seen.index.INTRO_FAMILIES[id];
  if (family === undefined) throw new Error(`no family ${id}`);
  return family;
}

const triple = (d: Descriptors): string => [d.opening, d.ending, d.accompaniment].join(" / ");

describe("R5829000 the Mindustrial family's factory", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5829000 Mindustrial intros are factory percussion: a steam-hiss riser, a stuttering square lead over anvils in 3+2+2, a piston ending, no orchestral wrapper", () => {
    const family = familyOf(seen, "mindustrial");
    expect(family.descriptors).toEqual({
      opening: "steam-hiss-riser",
      ending: "piston-hit",
      accompaniment: "factory-percussion",
      meters: [4],
      forces: "industrial-percussion",
    });
    expect(triple(family.descriptors)).not.toBe(triple(familyOf(seen, "drone").descriptors));
    expect(seen.mindustrial.length).toBe(20);
    expectLimits(seen, seen.mindustrial);

    expect(codeOf("mindustrial.mjs")).not.toMatch(/orchestral|introRiser|introTutti|introEnding|mythicMotif/);

    for (const { card, song } of seen.mindustrial) {
      const all = song.parts.intro.notes;
      expect(family.descriptors.meters, card.card).toContain(song.beatsPerBar);
      expect(wrapperForces(song, seen), card.card).toEqual([]);
      expect(quotesMotif(song, seen), card.card).toBe(false);
      expect(song.channels[seen.drums]?.program, card.card).toBe(24);

      // The riser: the steam, a shaker swelling louder through the first beat, nothing pitched but the pad.
      const steam = between(song, 0, 1).filter((n) => n.ch === seen.drums && n.note === seen.dr.shaker);
      expect(steam.length, card.card).toBeGreaterThanOrEqual(8);
      expect(at(steam, -1).vel, card.card).toBeGreaterThan(at(steam, 0).vel * 2);
      expect(
        between(song, 0, 0.9).filter((n) => n.ch !== seen.drums && n.ch !== 1),
        card.card,
      ).toEqual([]);

      // The body: the lead is a square, and every one of its notes is struck twice (the stutter).
      expect(song.channels[0]?.program, card.card).toBe(seen.gm.square);
      const melodyAt = song.parts.intro.beats - ENDING_BEATS - MELODY_BEATS;
      const lead = channelNotes(song, 0).filter((n) => n.t >= melodyAt - 0.05 && n.t < melodyAt + MELODY_BEATS - 0.05);
      expect(lead.length % 2, card.card).toBe(0);
      expect(lead.length, card.card).toBeGreaterThanOrEqual(2 * 8);
      for (let i = 0; i < lead.length; i += 2) expect(at(lead, i + 1).note, card.card).toBe(at(lead, i).note);

      // The anvils: bells and a block on the drum channel in the seven-eighth cycle (3.5 beats after the riser).
      const anvils = all.filter((n) => n.ch === seen.drums && n.note === seen.dr.rideBell);
      expect(anvils.length, card.card).toBeGreaterThanOrEqual(3);
      const first = anvils.find((n) => n.t >= 1 - 1e-9);
      expect(first, card.card).toBeDefined();
      expect(
        anvils.some((n) => Math.abs(n.t - ((first as Note).t + 3.5)) < 1e-6),
        card.card,
      ).toBe(true);

      // The ending: a piston struck on the kick and the taiko as the last bar's pickup begins, no cymbal after it.
      const endAt = song.parts.intro.beats - ENDING_BEATS;
      const taiko = onPrograms(song, [seen.gm.taiko]);
      expect(
        all.some((n) => taiko.has(n.ch) && Math.abs(n.t - endAt) < 0.05),
        card.card,
      ).toBe(true);
      expect(
        all.some((n) => n.ch === seen.drums && n.note === seen.dr.kick && Math.abs(n.t - endAt) < 1e-6),
        card.card,
      ).toBe(true);
      expect(
        all.filter((n) => n.ch === seen.drums && (n.note === seen.dr.crash || n.note === seen.dr.crash2) && n.t > endAt - 1e-9),
        card.card,
      ).toEqual([]);
    }
  });

  it("R5829000 grows a Mythic's furnace chorus in the factory's own style: doubled anvils and a piston on every beat", () => {
    const anvilCount = (b: Built): number =>
      b.song.parts.intro.notes.filter((n) => n.ch === seen.drums && n.note === seen.dr.rideBell).length;
    const doubled = (b: Built): number =>
      b.song.parts.intro.notes.filter((n) => n.ch === seen.drums && n.note === seen.dr.blockHi).length;
    const legendaries = seen.mindustrial.filter((b) => b.card.rarity === "Legendary");
    for (const b of seen.mindustrial.filter((x) => x.card.rarity === "Mythic")) {
      expect(anvilCount(b), b.card.card).toBeGreaterThan(Math.max(...legendaries.map(anvilCount)));
      expect(doubled(b), b.card.card).toBeGreaterThan(0);
      const taiko = onPrograms(b.song, [seen.gm.taiko]);
      const strokes = b.song.parts.intro.notes.filter((n) => taiko.has(n.ch));
      expect(strokes.length, b.card.card).toBeGreaterThanOrEqual(4 + 2 + 2);
    }
    for (const b of legendaries) expect(doubled(b), b.card.card).toBe(0);
  });
});

describe("R5829001 the Drone Core family's swarm", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5829001 Drone Core intros are a detuned saw swarm: a rising whine, saws buzzing in step, a cut to silence, no orchestral wrapper", () => {
    const family = familyOf(seen, "drone");
    expect(family.descriptors).toEqual({
      opening: "rising-whine",
      ending: "cut-to-silence",
      accompaniment: "detuned-swarm",
      meters: [4],
      forces: "detuned-saws",
    });
    expect(triple(family.descriptors)).not.toBe(triple(familyOf(seen, "mindustrial").descriptors));
    // Its three, and the Drone Battleship's three layers, which #5834 filed under it (R5834000).
    expect(seen.drone.length).toBe(6);
    expectLimits(seen, seen.drone);

    expect(codeOf("drone.mjs")).not.toMatch(/orchestral|introRiser|introTutti|introEnding|mythicMotif/);

    for (const { card, song } of seen.drone) {
      const all = song.parts.intro.notes;
      expect(family.descriptors.meters, card.card).toContain(song.beatsPerBar);
      expect(wrapperForces(song, seen), card.card).toEqual([]);
      expect(quotesMotif(song, seen), card.card).toBe(false);

      // The swarm: two saws (a Mythic's three) playing the same notes at the same moments, the twin bent off true.
      expect(song.channels[0]?.program, card.card).toBe(seen.gm.saw);
      expect(song.channels[1]?.program, card.card).toBe(seen.gm.saw);
      const saw = channelNotes(song, 0).map((n) => [n.t, n.note, n.dur]);
      expect(saw.length, card.card).toBeGreaterThan(20);
      expect(channelNotes(song, 1).map((n) => [n.t, n.note, n.dur]), card.card).toEqual(saw);
      const third = channelNotes(song, 3).map((n) => [n.t, n.note, n.dur]);
      if (card.rarity === "Mythic") expect(third, card.card).toEqual(saw);
      else expect(third, card.card).toEqual([]);
      const twin = song.parts.intro.bends.filter((b) => b.ch === 1);
      expect(twin.length, card.card).toBeGreaterThan(8);
      expect(new Set(twin.map((b) => b.value)).size, card.card).toBeGreaterThan(1);

      // The opening: the saws whine up a whole tone through the first beat, over hats.
      const sweep = song.parts.intro.bends.filter((b) => b.ch === 0 && b.t < 1 - 1e-9);
      expect(sweep.length, card.card).toBeGreaterThanOrEqual(8);
      for (let i = 1; i < sweep.length; i += 1) expect(at(sweep, i).value, card.card).toBeGreaterThan(at(sweep, i - 1).value);
      expect(at(sweep, -1).value - at(sweep, 0).value, card.card).toBeGreaterThan(8000);
      expect(between(song, 0, 1).filter((n) => n.ch === seen.drums).length, card.card).toBeGreaterThanOrEqual(3);

      // The ending: one stab as the last pickup begins, and then nothing at all to the bar line.
      const endAt = song.parts.intro.beats - ENDING_BEATS;
      expect(
        all.filter((n) => n.t >= endAt - 1e-9 && n.ch === 0).length,
        card.card,
      ).toBe(1);
      expect(Math.max(...all.map((n) => n.t + n.dur)), card.card).toBeLessThanOrEqual(song.parts.intro.beats - SILENCE_BEATS);
    }
  });

  it("R5829001 grows a Mythic's swarm in the drone's own style: a third saw, a faster buzz and a faster pulse", () => {
    const legendaries = seen.drone.filter((b) => b.card.rarity === "Legendary");
    const mythics = seen.drone.filter((b) => b.card.rarity === "Mythic");
    expect(mythics.length).toBe(4);
    const rate = (b: Built): number => channelNotes(b.song, 0).length / b.song.parts.intro.beats;
    for (const b of mythics) {
      expect(rate(b), b.card.card).toBeGreaterThan(Math.max(...legendaries.map(rate)) * 1.5);
      expect(onPrograms(b.song, [seen.gm.saw]).size, b.card.card).toBe(3);
    }
    for (const b of legendaries) expect(onPrograms(b.song, [seen.gm.saw]).size, b.card.card).toBe(2);
  });
});
