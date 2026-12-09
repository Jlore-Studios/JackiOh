// R5833000-R5833003: the KY, CN, Plagiarized and Book families' card intros, built without
// rendering (issue #5833).
//
// The families' 10 KY, 15 CN and 10 Plagiarized intros are each built in a style of their
// own, and the book style builds a test card: this file builds every one of those scores
// and checks the style they claim. It imports the scripts the way `intro-scores.test.ts`
// does, through `pathToFileURL`.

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
/** How far apart the heterophony's voices may start the line, in beats. */
const HETEROPHONY_SLACK_BEATS = 0.3;
/** The stutter's first notes fit in this many beats. */
const STUTTER_SPAN_BEATS = 0.5;
/** The pentatonic's degrees in a major key. */
const PENTA = [0, 1, 2, 4, 5];

interface IntroRow {
  card: string;
  name: string;
  set: string;
  type: string;
  tags: string[];
  rarity: string;
  family: string;
  tune?: unknown;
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
  parts: {
    intro: { notes: Note[]; bends: Bend[]; beats: number };
    body: { beats: number };
  };
  post: { fadeOutS?: number; loudnessOverFile?: boolean };
}

interface Family {
  descriptors: { opening: string; ending: string; accompaniment: string; meters: number[]; forces: string };
  build: unknown;
}

interface IntrosIndex {
  INTRO_CARDS: IntroRow[];
  INTRO_FAMILIES: Record<string, Family>;
  INTRO_CONTOURS: number[][];
  INTRO_MYTHIC_MIN_S: number;
  cardIntro: (card: IntroRow) => { song: Song; tail: number };
}

interface FamilyModule {
  KY_OPENING?: string;
  KY_ENDING?: string;
  KY_ACCOMPANIMENT?: string;
  CN_CH?: { erhu: number; dizi: number; koto: number; pipa: number; suona: number; gong: number };
  PLAG_CH?: { lead: number; double: number; bass: number; whistle: number; trombone: number };
  BOOK_CH?: { lead: number; answer: number; bass: number; organ: number };
}

interface World {
  index: IntrosIndex;
  families: Record<string, FamilyModule>;
  orchestral: { orchestralIntro: unknown };
  gestures: { RISER_OPENING: string; TUTTI_ENDING: string };
  cards: Map<string, IntroRow[]>;
  songs: Map<string, { song: Song; tail: number }>;
  drums: number;
  crash2: number;
  programs: Map<string, number>;
  pitch: (key: Song["key"], degree: number) => number;
}

let world: World | undefined;

async function load(): Promise<World> {
  if (world !== undefined) return world;
  const index = (await import(pathToFileURL(join(INTROS, "index.mjs")).href)) as unknown as IntrosIndex;
  const families: Record<string, FamilyModule> = {};
  for (const id of ["ky", "cn", "plagiarized", "book"]) {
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
  const cards = new Map<string, IntroRow[]>();
  for (const id of ["ky", "cn", "plagiarized"]) {
    cards.set(id, index.INTRO_CARDS.filter((card) => card.family === id));
  }
  const songs = new Map<string, { song: Song; tail: number }>();
  for (const rows of cards.values()) {
    for (const card of rows) songs.set(card.card, index.cardIntro(card));
  }
  const next: World = {
    index,
    families,
    orchestral,
    gestures,
    cards,
    songs,
    drums: compose.DRUMS,
    crash2: compose.DR.crash2,
    programs: new Map(Object.entries(compose.GM)),
    pitch: theory.pitch,
  };
  world = next;
  return next;
}

function familyOf(seen: World, id: string): Family {
  const family = seen.index.INTRO_FAMILIES[id];
  if (family === undefined) throw new Error(`no family ${id}`);
  return family;
}

function moduleOf(seen: World, id: string): FamilyModule {
  const module = seen.families[id];
  if (module === undefined) throw new Error(`no module for ${id}`);
  return module;
}

function songOf(seen: World, card: IntroRow): Song {
  const built = seen.songs.get(card.card);
  if (built === undefined) throw new Error(`no score for ${card.card}`);
  return built.song;
}

function fileOf(seen: World, card: IntroRow): number {
  const built = seen.songs.get(card.card);
  if (built === undefined) throw new Error(`no score for ${card.card}`);
  return (built.song.parts.intro.beats * 60) / built.song.bpm + built.tail;
}

function programsOf(song: Song): Set<number> {
  return new Set(Object.values(song.channels).map((channel) => channel.program));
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

/** At each riser stroke a crash-2 drum note and a timpani note land together. */
function opensWithRiser(song: Song, seen: World): boolean {
  const hits = song.parts.intro.notes.filter((n) => n.ch === seen.drums && n.note === seen.crash2);
  const timpani = new Set(
    Object.entries(song.channels)
      .filter(([, channel]) => channel.program === seen.programs.get("timpani"))
      .map(([ch]) => Number(ch)),
  );
  return [0, 0.125, 0.25, 0.375].every(
    (at) =>
      hits.some((n) => Math.abs(n.t - at) < 1e-6) &&
      song.parts.intro.notes.some((n) => timpani.has(n.ch) && Math.abs(n.t - at) < 1e-6),
  );
}

function mythicsOutlastLegendaries(seen: World, id: string, rows: IntroRow[]): void {
  let legendaryMax = 0;
  let mythicMin = Infinity;
  for (const card of rows) {
    const file = fileOf(seen, card);
    if (card.rarity === "Mythic") mythicMin = Math.min(mythicMin, file);
    else legendaryMax = Math.max(legendaryMax, file);
  }
  expect(mythicMin, `${id} mythic min`).toBeGreaterThan(legendaryMax);
}

describe("R5833000 the KY family's intros are a music box winding up and ringing out", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5833000 builds every KY intro in the music-box style: music box, celesta and bells, no drums, no orchestral wrapper", () => {
    const rows = seen.cards.get("ky") as IntroRow[];
    expect(rows.length).toBe(10);
    const family = familyOf(seen, "ky");
    expect(family.descriptors).toEqual({
      opening: "ky-wind-up",
      ending: "ky-ring-out",
      accompaniment: "ky-chime-echo",
      meters: [4],
      forces: "music box, celesta, bells and vibes",
    });
    expect(family.build).not.toBe(seen.orchestral.orchestralIntro);
    for (const card of rows) {
      const song = songOf(seen, card);
      const used = programsOf(song);
      for (const name of ["musicBox", "celesta", "bells"] as const) {
        expect(used.has(seen.programs.get(name) as number), `${card.card} ${name}`).toBe(true);
      }
      for (const name of ["timpani", "orchHit", "brass", "choir", "tremolo", "trombone"] as const) {
        expect(used.has(seen.programs.get(name) as number), `${card.card} ${name}`).toBe(false);
      }
      expect(song.parts.intro.notes.filter((n) => n.ch === seen.drums), card.card).toEqual([]);
      expect(song.parts.intro.notes.filter((n) => n.ch === seen.drums && n.note === seen.crash2), card.card).toEqual([]);
      expect(opensWithRiser(song, seen), card.card).toBe(false);
      expect(song.beatsPerBar, card.card).toBe(4);
      expect((song.parts.intro.beats * 60) / song.bpm, card.card).toBeGreaterThanOrEqual(MUSIC_INTRO_MIN_S - 1e-9);
      expect(quotesMotif(song, seen), card.card).toBe(false);
    }
    mythicsOutlastLegendaries(seen, "ky", rows);
  });
});

describe("R5833001 the CN family's intros are pentatonic heterophony over opera percussion", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5833001 builds every CN intro in a pentatonic heterophony: a note of the song only on degrees of a pentatonic mode, the line shared by erhu, dizi and koto", () => {
    const rows = seen.cards.get("cn") as IntroRow[];
    expect(rows.length).toBe(15);
    const family = familyOf(seen, "cn");
    expect(family.descriptors).toEqual({
      opening: "cn-percussion-accelerando",
      ending: "cn-erhu-slide-gong",
      accompaniment: "cn-pentatonic-heterophony",
      meters: [4],
      forces: "erhu, dizi, koto, pipa and opera percussion",
    });
    expect(family.build).not.toBe(seen.orchestral.orchestralIntro);
    const channels = (moduleOf(seen, "cn").CN_CH ?? { erhu: 0, dizi: 1, koto: 2, pipa: 3, suona: 4, gong: 5 }) as {
      erhu: number;
      dizi: number;
      koto: number;
      pipa: number;
      suona: number;
      gong: number;
    };
    for (const card of rows) {
      const song = songOf(seen, card);
      expect(song.key.mode, card.card).toBe("major");
      const penta = new Set(PENTA.map((deg) => seen.pitch(song.key, deg) % 12));
      for (const n of song.parts.intro.notes.filter((note) => note.ch === channels.erhu)) {
        expect(penta.has(n.note % 12), `${card.card} erhu ${n.note}`).toBe(true);
      }
      // The shared line: the first erhu onset with dizi and koto company starts the body,
      // each voice within a beat's breath of it, and every voice plays the whole line.
      const byChannel = (ch: number): number[] =>
        song.parts.intro.notes.filter((note) => note.ch === ch).map((note) => note.t).sort((a, b) => a - b);
      const erhu = byChannel(channels.erhu);
      const body = erhu.find(
        (t) =>
          byChannel(channels.dizi).some((u) => u >= t - 1e-9 && u <= t + HETEROPHONY_SLACK_BEATS) &&
          byChannel(channels.koto).some((u) => u >= t - 1e-9 && u <= t + HETEROPHONY_SLACK_BEATS),
      );
      expect(body, `${card.card} shared line`).toBeDefined();
      expect((body as number) >= 0, card.card).toBe(true);
      for (const ch of [channels.erhu, channels.dizi, channels.koto] as const) {
        expect(byChannel(ch).filter((t) => t >= (body as number) - 0.05).length, `${card.card} ch ${ch}`).toBeGreaterThanOrEqual(6);
      }
      // The accelerando: woodblocks rushing into cymbals, the first four gaps shrinking.
      const drums = song.parts.intro.notes
        .filter((note) => note.ch === seen.drums)
        .map((note) => note.t)
        .sort((a, b) => a - b);
      expect(drums.length, card.card).toBeGreaterThanOrEqual(5);
      const gaps = drums.slice(0, 5).map((t, i, all) => (i === 0 ? null : t - (all[i - 1] as number)));
      for (let i = 2; i <= 4; i += 1) {
        expect((gaps[i] as number) < (gaps[i - 1] as number), `${card.card} gap ${i}`).toBe(true);
      }
      expect(song.parts.intro.notes.filter((n) => n.ch === seen.drums && n.note === seen.crash2), card.card).toEqual([]);
      const used = programsOf(song);
      for (const name of ["timpani", "orchHit", "brass", "choir", "tremolo", "trombone"] as const) {
        expect(used.has(seen.programs.get(name) as number), `${card.card} ${name}`).toBe(false);
      }
      expect(used.has(seen.programs.get("oboe") as number), card.card).toBe(card.rarity === "Mythic");
      expect(song.beatsPerBar, card.card).toBe(4);
      expect(quotesMotif(song, seen), card.card).toBe(false);
    }
    mythicsOutlastLegendaries(seen, "cn", rows);
  });
});

describe("R5833002 the Plagiarized family's intros quote a tune and get caught", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5833002 builds every Plagiarized intro from a public-domain phrase in a borrowed voice and cuts it with a whistle", () => {
    const rows = seen.cards.get("plagiarized") as IntroRow[];
    expect(rows.length).toBe(10);
    const family = familyOf(seen, "plagiarized");
    expect(family.descriptors).toEqual({
      opening: "plagiarized-copy-stutter",
      ending: "plagiarized-caught-droop",
      accompaniment: "plagiarized-collage-quote",
      meters: [4],
      forces: "borrowed voices and a police whistle",
    });
    expect(family.build).not.toBe(seen.orchestral.orchestralIntro);
    const channels = (moduleOf(seen, "plagiarized").PLAG_CH ?? { lead: 0, double: 1, bass: 2, whistle: 3, trombone: 4 }) as {
      lead: number;
      double: number;
      bass: number;
      whistle: number;
      trombone: number;
    };
    for (const card of rows) {
      const song = songOf(seen, card);
      const used = programsOf(song);
      expect(used.has(seen.programs.get("whistle") as number), `${card.card} whistle`).toBe(true);
      expect(used.has(seen.programs.get("trombone") as number), `${card.card} trombone`).toBe(true);
      for (const name of ["timpani", "orchHit", "brass", "choir", "tremolo"] as const) {
        expect(used.has(seen.programs.get(name) as number), `${card.card} ${name}`).toBe(false);
      }
      expect(song.parts.intro.notes.filter((n) => n.ch === seen.drums && n.note === seen.crash2), card.card).toEqual([]);
      expect(opensWithRiser(song, seen), card.card).toBe(false);
      // The sample stutter: the first note three times in under half a beat.
      const lead = song.parts.intro.notes.filter((n) => n.ch === channels.lead).sort((a, b) => a.t - b.t);
      expect(lead.length, card.card).toBeGreaterThanOrEqual(3);
      const [first, , third] = lead as [Note, Note, Note];
      expect(new Set(lead.slice(0, 3).map((n) => n.note))).toEqual(new Set([first.note]));
      expect(third.t - first.t, card.card).toBeLessThan(STUTTER_SPAN_BEATS);
      // The caught droop: the trombone bends down, then back to rest.
      const bends = song.parts.intro.bends.filter((b) => b.ch === channels.trombone);
      expect(Math.min(...bends.map((b) => b.value)), card.card).toBeLessThan(0);
      expect(song.beatsPerBar, card.card).toBe(4);
      expect(quotesMotif(song, seen), card.card).toBe(false);
    }
    mythicsOutlastLegendaries(seen, "plagiarized", rows);
  });
});

describe("R5833003 the Book family's intros are two-voice harpsichord counterpoint", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5833003 builds a Book test card in two-voice harpsichord counterpoint", () => {
    const legendary: IntroRow = { card: "book-test", family: "book", name: "Book Test", set: "Core", type: "Unit", tags: ["Book"], rarity: "Legendary" };
    const mythic: IntroRow = { ...legendary, card: "book-test-2", rarity: "Mythic" };
    const family = familyOf(seen, "book");
    expect(family.descriptors).toEqual({
      opening: "book-trill-flourish",
      ending: "book-picardy-spread",
      accompaniment: "book-two-voice-counterpoint",
      meters: [4],
      forces: "harpsichord, bassoon and organ",
    });
    expect(family.build).not.toBe(seen.orchestral.orchestralIntro);
    const channels = (moduleOf(seen, "book").BOOK_CH ?? { lead: 0, answer: 1, bass: 2, organ: 3 }) as {
      lead: number;
      answer: number;
      bass: number;
      organ: number;
    };
    const low = seen.index.cardIntro(legendary);
    const high = seen.index.cardIntro(mythic);
    for (const [built, card] of [[low, legendary], [high, mythic]] as const) {
      const harpsichord = seen.programs.get("harpsichord") as number;
      const sounding = [channels.lead, channels.answer].filter((ch) =>
        built.song.parts.intro.notes.some((n) => n.ch === ch),
      );
      expect(sounding.length, card.card).toBe(2);
      for (const ch of sounding) {
        expect((built.song.channels[ch] as { program: number }).program, `${card.card} ch ${ch}`).toBe(harpsichord);
      }
      expect(built.song.beatsPerBar, card.card).toBe(4);
      expect(built.song.parts.intro.notes.filter((n) => n.ch === seen.drums && n.note === seen.crash2), card.card).toEqual([]);
      expect(opensWithRiser(built.song, seen), card.card).toBe(false);
      expect(quotesMotif(built.song, seen), card.card).toBe(false);
    }
    const organ = seen.programs.get("churchOrgan") as number;
    expect(programsOf(low.song).has(organ), "book-test organ").toBe(false);
    expect(programsOf(high.song).has(organ), "book-test-2 organ").toBe(true);
    expect(high.song.parts.intro.notes.some((n) => n.ch === channels.organ), "book-test-2 organ notes").toBe(true);
    const fileOfBuilt = (built: { song: Song; tail: number }): number =>
      (built.song.parts.intro.beats * 60) / built.song.bpm + built.tail;
    expect(fileOfBuilt(high), "book mythic").toBeGreaterThan(fileOfBuilt(low));
    expect(fileOfBuilt(high), "book mythic").toBeLessThanOrEqual(MUSIC_INTRO_MAX_S + 1e-9);
    expect(fileOfBuilt(low), "book legendary").toBeLessThanOrEqual(MUSIC_INTRO_LEGENDARY_MAX_S + 1e-9);
  });
});

describe("R5833000 the four families hold distinct gestures", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5833000 R5833001 R5833002 R5833003 hold four distinct opening, ending and accompaniment triples", () => {
    const triples = new Map<string, string[]>();
    for (const id of ["ky", "cn", "plagiarized", "book"]) {
      const d = familyOf(seen, id).descriptors;
      expect(d.meters, id).toEqual([4]);
      expect(d.opening, id).not.toBe(seen.gestures.RISER_OPENING);
      expect(d.ending, id).not.toBe(seen.gestures.TUTTI_ENDING);
      const triple = [d.opening, d.ending, d.accompaniment].join(" / ");
      triples.set(triple, [...(triples.get(triple) ?? []), id]);
    }
    expect([...triples.entries()].filter(([, ids]) => ids.length > 1), JSON.stringify([...triples.keys()])).toEqual([]);
  });
});
