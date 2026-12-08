// R5831000–R5831004: the Human, Acclaimed, Jlockeed, War Doctrine and Weapon
// intros' own styles (issue #5831).
//
// Each family builds its intros without the orchestral wrapper's riser and tutti
// hold (Acclaimed keeps the riser), in a style of its own. This file builds every
// score from `scripts/music/intros/` and holds each family to what its ruling
// claims. It imports the scripts the way `e2e-smoke-selection.test.ts` does,
// through `pathToFileURL`.

import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { beforeAll, describe, expect, it } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const INTROS = join(HERE, "../../scripts/music/intros");

/** The cymbal-roll strokes of the riser, in beats from the intro's top. */
const RISER_STROKES = [0, 0.125, 0.25, 0.375];
/** Onsets closer than this, in beats, merge into one (a chord's spread). */
const CHORD_SPREAD_BEATS = 0.03;
/** The notes of a motif quote. */
const MOTIF_NOTES = 6;
/** The five families this issue defines. */
const FIVE = ["human", "acclaimed", "jlockeed", "doctrine", "weapon"] as const;

interface IntroRow {
  card: string;
  name: string;
  set: string;
  type: string;
  tags: string[];
  rarity: string;
  family: string;
  sub?: string;
  riser?: string;
  tune?: { palette?: Record<string, number>; melody?: [number, number][] };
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
    intro: { notes: Note[]; bends: { t: number; ch: number; value: number }[]; beats: number };
    body: { notes: Note[]; beats: number };
  };
}

interface Family {
  id: string;
  descriptors: {
    opening: string;
    ending: string;
    accompaniment: string;
    meters: number[];
    forces: string;
  };
  build: (s: unknown) => { song: Song };
}

interface IntrosIndex {
  INTRO_CARDS: IntroRow[];
  INTRO_FAMILIES: Record<string, Family>;
  INTRO_CONTOURS: number[][];
  INTRO_TAIL_S: number;
  cardIntro: (card: IntroRow) => { song: Song; tail: number };
}

interface World {
  index: IntrosIndex;
  riserOpening: string;
  tuttiEnding: string;
  drums: number;
  crash2: number;
  timpani: number;
  orchHit: number;
  gm: Record<string, number>;
  dr: Record<string, number>;
  electronic: number;
  pitch: (key: Song["key"], degree: number) => number;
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
    pitch: (key: Song["key"], degree: number) => number;
  };
  const next: World = {
    index,
    riserOpening: gestures.RISER_OPENING,
    tuttiEnding: gestures.TUTTI_ENDING,
    drums: compose.DRUMS,
    crash2: compose.DR.crash2 as number,
    timpani: compose.GM.timpani as number,
    orchHit: compose.GM.orchHit as number,
    gm: compose.GM,
    dr: compose.DR,
    electronic: compose.KIT.electronic as number,
    pitch: theory.pitch,
  };
  world = next;
  return next;
}

/** Every channel program the song uses. */
function programs(song: Song): Set<number> {
  return new Set(Object.values(song.channels).map((channel) => channel.program));
}

/** The song's drum notes. */
function drumNotes(song: Song): Note[] {
  const seen = world as World;
  return song.parts.intro.notes.filter((n) => n.ch === seen.drums);
}

/** Every channel program's GM name in the song. */
function programNames(seen: World, song: Song): Set<string> {
  const names = new Map<number, string>();
  for (const [name, program] of Object.entries(seen.gm)) names.set(program, name);
  return new Set([...programs(song)].map((program) => names.get(program) ?? `kit:${program}`));
}

/** A family's descriptors, failing the test when it has none. */
function familyOf(seen: World, id: string): Family {
  const family = seen.index.INTRO_FAMILIES[id];
  if (family === undefined) throw new Error(`no family ${id}`);
  return family;
}

/** The first of rows, failing the test when there is none. */
function firstRow(rows: IntroRow[]): IntroRow {
  const card = rows[0];
  if (card === undefined) throw new Error("no rows");
  return card;
}

/** The lead channel's pitches as degrees of the key, null where no pitch maps. */
function leadDegrees(song: Song): (number | null)[] {
  const seen = world as World;
  return song.parts.intro.notes
    .filter((n) => n.ch === 0)
    .sort((a, b) => a.t - b.t)
    .map((n) => {
      for (let d = -40; d <= 70; d += 1) if (seen.pitch(song.key, d) === n.note) return d;
      return null;
    });
}

/** A built intro's whole file, in seconds. */
function fileSeconds(result: { song: Song; tail: number }): number {
  return (result.song.parts.intro.beats * 60) / result.song.bpm + result.tail;
}

/** The family's opening/ending/accompaniment triple. */
function ownTriple(seen: World, id: string): string {
  const family = familyOf(seen, id);
  return [family.descriptors.opening, family.descriptors.ending, family.descriptors.accompaniment].join(" / ");
}

/** The triple is this family's own: no other of the five shares it. */
function expectOwnTriple(seen: World, id: string): void {
  expect(FIVE.map((other) => ownTriple(seen, other)).filter((triple) => triple === ownTriple(seen, id))).toEqual([
    ownTriple(seen, id),
  ]);
}

/** At each riser stroke a crash-2 drum note and a timpani note land together. */
function opensWithRiser(song: Song, seen: World): boolean {
  const hits = song.parts.intro.notes.filter((n) => n.ch === seen.drums && n.note === seen.crash2);
  const timpani = new Set(
    Object.entries(song.channels)
      .filter(([, channel]) => channel.program === seen.timpani)
      .map(([ch]) => Number(ch)),
  );
  return RISER_STROKES.every(
    (at) =>
      hits.some((n) => Math.abs(n.t - at) < 1e-6) &&
      song.parts.intro.notes.some((n) => timpani.has(n.ch) && Math.abs(n.t - at) < 1e-6),
  );
}

/** The last crash lands with an orchestra hit, and nothing else starts after it. */
function endsWithTuttiHold(song: Song, seen: World): boolean {
  const notes = song.parts.intro.notes;
  const crashes = notes.filter((n) => n.ch === seen.drums && n.note === seen.crash2);
  if (crashes.length === 0) return false;
  const last = Math.max(...crashes.map((n) => n.t));
  const hit = new Set(
    Object.entries(song.channels)
      .filter(([, channel]) => channel.program === seen.orchHit)
      .map(([ch]) => Number(ch)),
  );
  const struck = notes.some((n) => hit.has(n.ch) && Math.abs(n.t - last) <= 0.05);
  const timpani = new Set(
    Object.entries(song.channels)
      .filter(([, channel]) => channel.program === seen.timpani)
      .map(([ch]) => Number(ch)),
  );
  const after = notes.some((n) => n.ch !== seen.drums && !timpani.has(n.ch) && n.t > last + 0.05);
  return struck && !after;
}

/** No six-note window of the lead quotes an INTRO_CONTOURS entry. */
function expectNoMotifWindow(seen: World, song: Song, id: string): void {
  const onsets: { at: number; midis: number[] }[] = [];
  for (const n of song.parts.intro.notes.filter((m) => m.ch === 0).sort((a, b) => a.t - b.t)) {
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
    expect(
      seen.index.INTRO_CONTOURS.some((contour) => contour.every((s, j) => s === steps[j])),
      `${id} quotes the motif at lead onset ${i}`,
    ).toBe(false);
  }
}

describe("R5831000 the Human intros' five sub-styles", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  function humanRows(): IntroRow[] {
    return seen.index.INTRO_CARDS.filter((card) => card.family === "human");
  }

  it("R5831000 builds every Human intro by its sub-style, five of them, none in the orchestral wrapper", () => {
    const rows = humanRows();
    // Its thirty, and the two Units #5834 filed under it (R5834000).
    expect(rows.length).toBe(32);
    const subs = new Set(rows.map((card) => card.sub));
    expect([...subs].sort()).toEqual(["jester", "knight", "peasant", "rogue", "scholar"]);
    const family = familyOf(seen, "human");
    expect(family.descriptors.opening).not.toBe(seen.riserOpening);
    expect(family.descriptors.ending).not.toBe(seen.tuttiEnding);
    expectOwnTriple(seen, "human");
    for (const card of rows) {
      const song = seen.index.cardIntro(card).song;
      expect(song.parts.intro.notes.some((n) => n.ch === seen.drums && n.note === seen.crash2), card.card).toBe(false);
      expect(programNames(seen, song).has("orchHit"), card.card).toBe(false);
      expect(opensWithRiser(song, seen), card.card).toBe(false);
      expect(endsWithTuttiHold(song, seen), card.card).toBe(false);
    }
  });

  it("R5831000 gives each Human sub-style its own forces", () => {
    const plain = (sub: string): IntroRow =>
      humanRows().find((card) => card.sub === sub && card.tune?.palette === undefined) as IntroRow;
    const songOf = (sub: string): Song => seen.index.cardIntro(plain(sub)).song;
    const knight = programNames(seen, songOf("knight"));
    for (const name of ["trumpet", "horn", "tuba", "trombone", "timpani"]) {
      expect(knight.has(name), `knight ${name}`).toBe(true);
    }
    const peasant = programNames(seen, songOf("peasant"));
    for (const name of ["fiddle", "accordion", "pizz", "banjo"]) {
      expect(peasant.has(name), `peasant ${name}`).toBe(true);
    }
    const scholar = songOf("scholar");
    const scholarNames = programNames(seen, scholar);
    for (const name of ["violin", "viola", "cello", "harpsichord"]) {
      expect(scholarNames.has(name), `scholar ${name}`).toBe(true);
    }
    expect(Object.keys(scholar.channels).map(Number).includes(seen.drums), "scholar drums").toBe(false);
    const rogue = songOf("rogue");
    const rogueNames = programNames(seen, rogue);
    for (const name of ["tangoAccordion", "pizz", "contrabass", "piano"]) {
      expect(rogueNames.has(name), `rogue ${name}`).toBe(true);
    }
    expect(drumNotes(rogue).some((n) => n.note === seen.dr.claves), "rogue claves").toBe(true);
    const jester = songOf("jester");
    const jesterNames = programNames(seen, jester);
    for (const name of ["bassoon", "pizz", "tuba", "xylophone"]) {
      expect(jesterNames.has(name), `jester ${name}`).toBe(true);
    }
    expect(jester.parts.intro.bends.length, "jester bends").toBeGreaterThan(0);
    const sets = ["knight", "peasant", "scholar", "rogue", "jester"]
      .map((sub) => programs(songOf(sub)))
      .map((set) => JSON.stringify([...set].sort((a, b) => a - b)));
    expect(new Set(sets).size).toBe(sets.length);
    expectOwnTriple(seen, "human");
  });

  it("R5831000 grows a Human Mythic in its own sub-style", () => {
    const mythics = humanRows().filter((card) => card.rarity === "Mythic");
    expect(mythics.length).toBe(7);
    expectOwnTriple(seen, "human");
    for (const card of mythics) {
      const grown = seen.index.cardIntro(card);
      expect(fileSeconds(grown), card.card).toBeGreaterThanOrEqual(9.25 - 1e-9);
      expect(fileSeconds(grown), card.card).toBeLessThanOrEqual(12 + 1e-9);
      const twin = seen.index.cardIntro({ ...card, rarity: "Legendary" });
      for (const program of programs(twin.song)) expect(programs(grown.song).has(program), card.card).toBe(true);
      expect(grown.song.parts.intro.notes.length, card.card).toBeGreaterThan(twin.song.parts.intro.notes.length);
      const grownNames = programNames(seen, grown.song);
      for (const name of ["choir", "tremolo", "orchHit"]) {
        expect(grownNames.has(name), card.card).toBe(false);
      }
    }
  });
});

describe("R5831001 the Acclaimed intro's red-carpet sting", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  function acclaimedRow(): IntroRow {
    return seen.index.INTRO_CARDS.find((card) => card.family === "acclaimed") as IntroRow;
  }

  function applauseChannels(song: Song): number[] {
    return Object.entries(song.channels)
      .filter(([, channel]) => channel.program === 126)
      .map(([ch]) => Number(ch));
  }

  it("R5831001 opens the Acclaimed intro with the wrapper's riser and closes it with applause", () => {
    const card = acclaimedRow();
    expect(card.tune, "tune").toBeDefined();
    const { song } = seen.index.cardIntro(card);
    const family = familyOf(seen, "acclaimed");
    expect(family.descriptors.opening).toBe(seen.riserOpening);
    expectOwnTriple(seen, "acclaimed");
    // The four riser strokes, crash and timpani together, and no crash anywhere else.
    const timpani = new Set(
      Object.entries(song.channels)
        .filter(([, channel]) => channel.program === seen.timpani)
        .map(([ch]) => Number(ch)),
    );
    for (const at of RISER_STROKES) {
      expect(
        song.parts.intro.notes.some((n) => n.ch === seen.drums && n.note === seen.crash2 && Math.abs(n.t - at) < 1e-6),
        `crash2 at ${at}`,
      ).toBe(true);
      expect(
        song.parts.intro.notes.some((n) => timpani.has(n.ch) && Math.abs(n.t - at) < 1e-6),
        `timpani at ${at}`,
      ).toBe(true);
    }
    for (const n of song.parts.intro.notes) {
      if (n.ch === seen.drums && n.note === seen.crash2) expect(n.t, "riser only").toBeLessThan(1);
    }
    expect(programs(song).has(seen.orchHit), "orchHit").toBe(false);
    // A trumpet lead, applause only in the ending.
    expect(song.channels["0"]?.program, "lead").toBe(seen.gm.trumpet);
    const applause = applauseChannels(song);
    expect(applause.length, "applause channels").toBeGreaterThan(0);
    const endingAt = song.parts.intro.beats - 3;
    const applauseNotes = song.parts.intro.notes.filter((n) => applause.includes(n.ch));
    expect(applauseNotes.length, "applause notes").toBeGreaterThan(0);
    for (const n of applauseNotes) expect(n.t, "applause in the ending").toBeGreaterThanOrEqual(endingAt - 1e-9);
    expect(endsWithTuttiHold(song, seen), "tutti hold").toBe(false);
  });

  it("R5831001 grows an Acclaimed Mythic on the red carpet", () => {
    const card = acclaimedRow();
    const grown = seen.index.cardIntro({ ...card, rarity: "Mythic" });
    expect(fileSeconds(grown), card.card).toBeGreaterThanOrEqual(9.25 - 1e-9);
    expect(fileSeconds(grown), card.card).toBeLessThanOrEqual(12 + 1e-9);
    const endingAt = grown.song.parts.intro.beats - 3;
    const applause = applauseChannels(grown.song);
    expect(
      grown.song.parts.intro.notes.some((n) => applause.includes(n.ch) && n.t < endingAt - 1e-9),
      "applause earlier",
    ).toBe(true);
    expect(grown.song.channels["0"]?.program, "lead").toBe(seen.gm.trumpet);
    const legendary = seen.index.cardIntro(card);
    expect(grown.song.parts.intro.notes.length, "more notes").toBeGreaterThan(legendary.song.parts.intro.notes.length);
    expectOwnTriple(seen, "acclaimed");
    expect(programs(grown.song).has(seen.orchHit), "orchHit").toBe(false);
  });
});

describe("R5831002 the Jlockeed intros' corporate march", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  function jlockeedRows(): IntroRow[] {
    return seen.index.INTRO_CARDS.filter((card) => card.family === "jlockeed");
  }

  it("R5831002 marches every Jlockeed intro behind a sonic-logo chime", () => {
    const rows = jlockeedRows();
    expect(rows.length).toBe(4);
    expectOwnTriple(seen, "jlockeed");
    for (const card of rows) {
      const { song } = seen.index.cardIntro(card);
      expect(song.channels["0"]?.program, `${card.card} lead`).toBe(seen.gm.synthBrass);
      expect(song.channels[String(seen.drums)]?.program, `${card.card} kit`).toBe(seen.electronic);
      expect(programNames(seen, song).has("timpani"), `${card.card} timpani`).toBe(false);
      expect(
        song.parts.intro.notes.some((n) => n.ch === seen.drums && n.note === seen.crash2),
        `${card.card} crash2`,
      ).toBe(false);
      expect(programs(song).has(seen.orchHit), `${card.card} orchHit`).toBe(false);
      expect(opensWithRiser(song, seen), `${card.card} riser`).toBe(false);
      expect(endsWithTuttiHold(song, seen), `${card.card} tutti`).toBe(false);
      // Three rising vibes notes before beat 2.
      const vibes = Number(
        Object.entries(song.channels).find(([, channel]) => channel.program === seen.gm.vibes)?.[0],
      );
      const chime = song.parts.intro.notes.filter((n) => n.ch === vibes).sort((a, b) => a.t - b.t);
      expect(chime.length, `${card.card} chime`).toBeGreaterThanOrEqual(3);
      const [logo0, logo1, logo2] = chime;
      if (logo0 === undefined || logo1 === undefined || logo2 === undefined) throw new Error(`${card.card} logo`);
      for (const [i, at] of [0, 0.5, 1].entries()) {
        const onset = chime[i];
        if (onset === undefined) throw new Error(`${card.card} logo ${i}`);
        expect(Math.abs(onset.t - at), `${card.card} logo ${i}`).toBeLessThan(0.05);
      }
      expect(logo0.note, `${card.card} rising`).toBeLessThan(logo1.note);
      expect(logo1.note, `${card.card} rising`).toBeLessThan(logo2.note);
      // A kick on every beat of the melody bars.
      for (let beat = 0; beat < 8; beat += 1) {
        expect(
          drumNotes(song).some((n) => n.note === seen.dr.kick && Math.abs(n.t - (2 + beat)) < 0.01),
          `${card.card} kick at ${beat}`,
        ).toBe(true);
      }
    }
  });

  it("R5831002 grows a Jlockeed Mythic in its own style", () => {
    expectOwnTriple(seen, "jlockeed");
    for (const card of jlockeedRows().filter((row) => row.rarity === "Mythic")) {
      const grown = seen.index.cardIntro(card);
      const twin = seen.index.cardIntro({ ...card, rarity: "Legendary" });
      expect(fileSeconds(grown), card.card).toBeGreaterThan(fileSeconds(twin));
      expect(grown.song.parts.intro.notes.length, card.card).toBeGreaterThan(twin.song.parts.intro.notes.length);
    }
    for (const card of jlockeedRows().filter((row) => row.tune?.melody === undefined)) {
      expectNoMotifWindow(seen, seen.index.cardIntro(card).song, card.card);
    }
  });
});

describe("R5831003 the War Doctrine intros' cadence and bugle", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  function doctrineRows(): IntroRow[] {
    return seen.index.INTRO_CARDS.filter((card) => card.family === "doctrine");
  }

  it("R5831003 drums every Doctrine intro as a snare cadence under a bugle call", () => {
    const rows = doctrineRows();
    expect(rows.length).toBe(4);
    expectOwnTriple(seen, "doctrine");
    const colors = new Set<number>();
    for (const card of rows) {
      const { song } = seen.index.cardIntro(card);
      expect(song.channels["0"]?.program, `${card.card} lead`).toBe(seen.gm.trumpet);
      expect(programs(song).has(seen.orchHit), `${card.card} orchHit`).toBe(false);
      expect(opensWithRiser(song, seen), `${card.card} riser`).toBe(false);
      expect(endsWithTuttiHold(song, seen), `${card.card} tutti`).toBe(false);
      // At least 8 snare hits and 4 ruff pairs in the first 2 beats.
      const early = drumNotes(song)
        .filter((n) => n.note === seen.dr.snare && n.t < 2 - 1e-9)
        .sort((a, b) => a.t - b.t);
      expect(early.length, `${card.card} snares`).toBeGreaterThanOrEqual(8);
      let pairs = 0;
      const onsets = early.map((n) => n.t);
      for (let i = 1; i < onsets.length; i += 1) {
        const a = onsets[i];
        const b = onsets[i - 1];
        if (a === undefined || b === undefined) throw new Error(`${card.card} ruffs`);
        if (a - b <= 0.07) pairs += 1;
      }
      expect(pairs, `${card.card} ruffs`).toBeGreaterThanOrEqual(4);
      // The lead stays on the bugle triad's degrees.
      for (const degree of leadDegrees(song)) {
        if (degree === null) continue;
        expect([0, 2, 4].includes(((degree % 7) + 7) % 7), `${card.card} degree ${degree}`).toBe(true);
      }
      // A lone rim-shot ends the drums.
      const drums = drumNotes(song);
      const last = drums.reduce((a, b) => (a.t > b.t ? a : b));
      expect(last.note, `${card.card} last drum`).toBe(seen.dr.stick);
      const color = song.channels["3"]?.program;
      if (color === undefined) throw new Error(`${card.card} color`);
      colors.add(color);
      expectNoMotifWindow(seen, song, card.card);
    }
    expect(colors.size, "four domains").toBe(4);
  });

  it("R5831003 grows a Doctrine Mythic with tom runs", () => {
    expectOwnTriple(seen, "doctrine");
    const card = firstRow(doctrineRows());
    const grown = seen.index.cardIntro({ ...card, rarity: "Mythic" });
    expect(fileSeconds(grown), card.card).toBeGreaterThanOrEqual(9.25 - 1e-9);
    expect(fileSeconds(grown), card.card).toBeLessThanOrEqual(12 + 1e-9);
    const toms = drumNotes(grown.song).filter(
      (n) => n.note === seen.dr.tomHi || n.note === seen.dr.tomMid || n.note === seen.dr.floorTom,
    );
    expect(toms.length, "tom runs").toBeGreaterThan(0);
    const legendary = seen.index.cardIntro(card);
    expect(grown.song.parts.intro.notes.length, "more notes").toBeGreaterThan(legendary.song.parts.intro.notes.length);
  });
});

describe("R5831004 the Weapon intros' hybrid hit", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  function weaponRows(): IntroRow[] {
    return seen.index.INTRO_CARDS.filter((card) => card.family === "weapon");
  }

  function gunshotNotes(song: Song): Note[] {
    const gun = Number(
      Object.entries(song.channels).find(([, channel]) => channel.program === 127)?.[0],
    );
    return song.parts.intro.notes.filter((n) => n.ch === gun);
  }

  function clickNotes(song: Song): Note[] {
    return drumNotes(song).filter(
      (n) => n.note === seen.dr.stick || n.note === seen.dr.claves || n.note === seen.dr.triOpen,
    );
  }

  it("R5831004 rises every Weapon intro on a gun-cock or a sword-draw", () => {
    const rows = weaponRows();
    expect(rows.length).toBe(9);
    expectOwnTriple(seen, "weapon");
    for (const card of rows) {
      const { song } = seen.index.cardIntro(card);
      expect(programs(song).has(116), `${card.card} taiko`).toBe(true);
      expect(programNames(seen, song).has("timpani"), `${card.card} timpani`).toBe(false);
      expect(
        song.parts.intro.notes.some((n) => n.ch === seen.drums && n.note === seen.crash2),
        `${card.card} crash2`,
      ).toBe(false);
      expect(programs(song).has(seen.orchHit), `${card.card} orchHit`).toBe(false);
      expect(opensWithRiser(song, seen), `${card.card} riser`).toBe(false);
      expect(endsWithTuttiHold(song, seen), `${card.card} tutti`).toBe(false);
      if (card.riser === "cock") {
        expect(
          drumNotes(song).some((n) => n.note === seen.dr.stick && Math.abs(n.t) < 0.01),
          `${card.card} stick`,
        ).toBe(true);
        expect(
          drumNotes(song).some((n) => n.note === seen.dr.claves && Math.abs(n.t - 0.25) < 0.01),
          `${card.card} claves`,
        ).toBe(true);
      } else {
        expect(card.riser, card.card).toBe("draw");
        expect(
          song.parts.intro.notes.some((n) => {
            const program = song.channels[String(n.ch)]?.program;
            return program === 120 && Math.abs(n.t) < 0.05;
          }),
          `${card.card} fretNoise`,
        ).toBe(true);
        expect(
          drumNotes(song).some((n) => n.note === seen.dr.triOpen && Math.abs(n.t) < 0.01),
          `${card.card} triOpen`,
        ).toBe(true);
      }
      // A gunshot on the downbeat and its echo half a beat before the end.
      const shots = gunshotNotes(song);
      expect(shots.some((n) => Math.abs(n.t - 2) < 0.01), `${card.card} hit gunshot`).toBe(true);
      expect(
        shots.some((n) => Math.abs(n.t - (song.parts.intro.beats - 0.5)) < 0.05),
        `${card.card} echo gunshot`,
      ).toBe(true);
      expectNoMotifWindow(seen, song, card.card);
    }
  });

  it("R5831004 stacks a Weapon Mythic's riser", () => {
    expectOwnTriple(seen, "weapon");
    const card = firstRow(weaponRows());
    const grown = seen.index.cardIntro({ ...card, rarity: "Mythic" });
    expect(fileSeconds(grown), card.card).toBeGreaterThanOrEqual(9.25 - 1e-9);
    expect(fileSeconds(grown), card.card).toBeLessThanOrEqual(12 + 1e-9);
    const legendary = seen.index.cardIntro(card);
    expect(clickNotes(grown.song).length, "more clicks").toBeGreaterThan(clickNotes(legendary.song).length);
  });
});
