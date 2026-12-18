// R5827000, R5825000: the check against sameness (issues #5827 and #5825).
// Never loosen it to get green: change the family that drifts instead.

import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { beforeAll, describe, expect, it } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const INTROS = join(HERE, "../../scripts/music/intros");

/** The riser's strokes, in beats. */
const RISER_STROKES = [0, 0.125, 0.25, 0.375];
/** Onsets closer than this, in beats, form one chord. */
const CHORD_SPREAD_BEATS = 0.03;
/** How late past the last crash an ending's notes may start, in beats. */
const ENDING_SLACK_BEATS = 0.05;
const MOTIF_NOTES = 6;
/** R5825000: the families the ruling lists, each with its idiom. */
const RULED_FAMILIES = [
  "human", "acclaimed", "jlockeed", "doctrine", "weapon", "ai", "mindustrial", "drone", "starship", "terminus",
  "quickdraw", "felinor", "pancake", "fruit", "chaos", "ky", "cn", "book", "plagiarized", "heist", "hymn",
  "workshop", "cosmos", "sanctum", "racket", "snare", "tripwire", "monster", "robot", "anthem", "epic",
];
/** R5825000: the generic type families and the cardless stations it retires. */
const RETIRED_FAMILIES = ["unit", "spell", "field-spell", "trap", "field-trap", "tavern", "edm", "lofi"];
/** R5825000: the families whose theme is the orchestra, and the one that still builds with the wrapper. */
const ORCHESTRAL_FAMILIES = ["acclaimed", "epic"];
const WRAPPER_FAMILIES = ["epic"];
/** R5825000: the families that sweep the set's glint into their cadence. */
const GLINT_FAMILIES = [
  "ai", "mindustrial", "drone", "felinor", "pancake", "fruit", "quickdraw", "chaos", "epic",
  "heist", "hymn", "workshop", "cosmos", "sanctum", "racket", "snare", "tripwire",
];
/** General MIDI's count of programs. */
const GM_PROGRAMS = 128;
/** R5825000: each tag that names a theme, and its family. */
const THEMED_TAGS = new Map(Object.entries({
  AI: "ai", Acclaimed: "acclaimed", CN: "cn", "Call to Chaos": "chaos", "Drone Core": "drone", Felinor: "felinor",
  Fruit: "fruit", Human: "human", Jlockeed: "jlockeed", KY: "ky", Mindustrial: "mindustrial", Pancake: "pancake",
  Plagiarized: "plagiarized", Quickdraw: "quickdraw", Starship: "starship", Terminus: "terminus",
  "War Doctrine": "doctrine", Weapon: "weapon",
}));
/** R5825000: the sub-tribes, which play in their tribe's family. */
const SUB_TRIBES = new Map(Object.entries({
  AI: ["Batch", "Commander", "Firewall", "Hallucination", "Jailbreak", "Overclock", "Recursion", "Scraper", "Singularity"],
  Mindustrial: ["Automa-α", "Automa-β", "Automa-γ", "Automa-ζ", "Automa-Ω", "Mineral"],
}));
/** R5825000: the other tags that name no family, each for the ruling's reason. */
const UNFAMILIED_TAGS = [
  ...[...SUB_TRIBES.values()].flat(),
  "Token", "Prime", "Catalyst", "Wincon", "Quest", "Heroic", "Golem", "Swarm", "Paperclip", "Miner", "Resource",
  // R8016000: mechanics and roles, not themes: Disciple fetches its master, Losecon marks
  // the life-infusing Losecon archetype (Heroic is already unfamilied by R8012000).
  "Disciple", "Losecon",
];

interface IntroRow {
  card: string;
  set: string;
  type: string;
  tags: string[];
  rarity: string;
  family: string;
  station?: string;
  tune?: unknown;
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
    intro: { notes: Note[]; beats: number };
    body: { notes: Note[]; beats: number };
  };
}

interface IntrosIndex {
  INTRO_CARDS: IntroRow[];
  INTRO_FAMILIES: Record<string, Family>;
  INTRO_CONTOURS: number[][];
  INTRO_ORCHESTRAL_MAX_SHARE: number;
  INTRO_MOTIF_MAX_SHARE: number;
  cardIntro: (card: IntroRow) => { song: Song; tail: number };
  introSpec: (card: IntroRow) => { glint: number };
}

interface World {
  index: IntrosIndex;
  songs: Map<string, Song>;
  drums: number;
  crash2: number;
  timpani: number;
  orchHit: number;
  pitch: (key: Song["key"], degree: number) => number;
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
    DR: { crash2: number };
    DRUMS: number;
    GM: { timpani: number; orchHit: number };
  };
  const theory = (await import(pathToFileURL(join(INTROS, "..", "theory.mjs")).href)) as unknown as {
    pitch: (key: Song["key"], degree: number) => number;
  };
  const next: World = {
    index,
    songs: new Map(index.INTRO_CARDS.map((card) => [card.card, index.cardIntro(card).song])),
    drums: compose.DRUMS,
    crash2: compose.DR.crash2,
    timpani: compose.GM.timpani,
    orchHit: compose.GM.orchHit,
    pitch: theory.pitch,
    riserOpening: gestures.RISER_OPENING,
    tuttiEnding: gestures.TUTTI_ENDING,
  };
  world = next;
  return next;
}

function familyOf(seen: World, card: IntroRow): Family {
  const family = seen.index.INTRO_FAMILIES[card.family];
  if (family === undefined) throw new Error(`no family ${card.family} for ${card.card}`);
  return family;
}

function onProgram(song: Song, program: number): Set<number> {
  return new Set(
    Object.entries(song.channels)
      .filter(([, channel]) => channel.program === program)
      .map(([ch]) => Number(ch)),
  );
}

/** At each riser stroke a crash-2 drum note and a timpani note land together. */
function opensWithRiser(song: Song, world: World): boolean {
  const hits = song.parts.intro.notes.filter((n) => n.ch === world.drums && n.note === world.crash2);
  const timpani = onProgram(song, world.timpani);
  return RISER_STROKES.every(
    (at) =>
      hits.some((n) => Math.abs(n.t - at) < 1e-6) &&
      song.parts.intro.notes.some((n) => timpani.has(n.ch) && Math.abs(n.t - at) < 1e-6),
  );
}

/** The last crash lands with an orchestra hit, and nothing else starts after it. */
function endsWithTuttiHold(song: Song, world: World): boolean {
  const notes = song.parts.intro.notes;
  const crashes = notes.filter((n) => n.ch === world.drums && n.note === world.crash2);
  if (crashes.length === 0) return false;
  const last = Math.max(...crashes.map((n) => n.t));
  const struck = notes.some(
    (n) => onProgram(song, world.orchHit).has(n.ch) && Math.abs(n.t - last) <= ENDING_SLACK_BEATS,
  );
  const timpani = onProgram(song, world.timpani);
  const after = notes.some(
    (n) => n.ch !== world.drums && !timpani.has(n.ch) && n.t > last + ENDING_SLACK_BEATS,
  );
  return struck && !after;
}

/** Either gesture of the orchestral wrapper. */
function usesWrapper(song: Song, world: World): boolean {
  return opensWithRiser(song, world) || endsWithTuttiHold(song, world);
}

/** Six notes in a row on one channel step out a contour from their first. */
function quotesMotif(song: Song, world: World, contours: number[][]): boolean {
  const perChannel = new Map<number, Note[]>();
  for (const n of song.parts.intro.notes) {
    if (n.ch === world.drums) continue;
    const list = perChannel.get(n.ch) ?? [];
    list.push(n);
    perChannel.set(n.ch, list);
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
      for (let d = -40; d <= 70; d += 1) if (world.pitch(song.key, d) === onset.midis[0]) return d;
      return null;
    });
    for (let i = 0; i + MOTIF_NOTES <= degrees.length; i += 1) {
      const window = degrees.slice(i, i + MOTIF_NOTES);
      if (window.some((d) => d === null)) continue;
      const first = window[0] as number;
      const steps = window.map((d) => (d as number) - first);
      if (contours.some((contour) => contour.every((s, j) => s === steps[j]))) return true;
    }
  }
  return false;
}

describe("R5827000 the families' descriptors tell the truth", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5827000 gives every family its opening, ending, accompaniment, meters and forces, and a way to build", () => {
    for (const family of Object.values(seen.index.INTRO_FAMILIES)) {
      expect(typeof family.id, family.id).toBe("string");
      expect(typeof family.descriptors.opening, family.id).toBe("string");
      expect(typeof family.descriptors.ending, family.id).toBe("string");
      expect(typeof family.descriptors.accompaniment, family.id).toBe("string");
      expect(family.descriptors.meters.length, family.id).toBeGreaterThan(0);
      expect(typeof family.descriptors.forces, family.id).toBe("string");
      expect(typeof family.build, family.id).toBe("function");
    }
  });

  it("R5827000 opens an intro with the timpani-and-cymbal riser exactly when its family says it does", () => {
    for (const card of seen.index.INTRO_CARDS) {
      const song = seen.songs.get(card.card);
      expect(song, card.card).toBeDefined();
      expect(opensWithRiser(song as Song, seen), card.card).toBe(
        familyOf(seen, card).descriptors.opening === seen.riserOpening,
      );
    }
  });

  it("R5827000 ends an intro on the tutti hold exactly when its family says it does", () => {
    for (const card of seen.index.INTRO_CARDS) {
      const song = seen.songs.get(card.card);
      expect(song, card.card).toBeDefined();
      expect(endsWithTuttiHold(song as Song, seen), card.card).toBe(
        familyOf(seen, card).descriptors.ending === seen.tuttiEnding,
      );
    }
  });

  it("R5827000 plays every intro in a meter its family declares", () => {
    for (const card of seen.index.INTRO_CARDS) {
      const song = seen.songs.get(card.card);
      expect(song, card.card).toBeDefined();
      expect(familyOf(seen, card).descriptors.meters, card.card).toContain((song as Song).beatsPerBar);
    }
  });
});

describe("R5827000 the intros stay unlike each other", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  function familiesWithIntros(): Family[] {
    const withIntros = new Set(seen.index.INTRO_CARDS.map((card) => card.family));
    return Object.values(seen.index.INTRO_FAMILIES).filter((family) => withIntros.has(family.id));
  }

  it("R5827000 gives no two families with intros the same opening, ending and accompaniment", () => {
    const triples = new Map<string, string[]>();
    for (const family of familiesWithIntros()) {
      const triple = [
        family.descriptors.opening,
        family.descriptors.ending,
        family.descriptors.accompaniment,
      ].join(" / ");
      triples.set(triple, [...(triples.get(triple) ?? []), family.id]);
    }
    const shared = [...triples.entries()].filter(([, ids]) => ids.length > 1);
    expect(shared, JSON.stringify(shared)).toEqual([]);
  });

  it("R5827000 wraps at most INTRO_ORCHESTRAL_MAX_SHARE of the intros in the orchestral fanfare", () => {
    const wrapped = seen.index.INTRO_CARDS.filter((card) =>
      usesWrapper(seen.songs.get(card.card) as Song, seen),
    );
    expect(wrapped.length / seen.index.INTRO_CARDS.length).toBeLessThanOrEqual(
      seen.index.INTRO_ORCHESTRAL_MAX_SHARE,
    );
  });

  it("R5827000 quotes MOTIF_CELL in at most INTRO_MOTIF_MAX_SHARE of the intros", () => {
    const quoting = seen.index.INTRO_CARDS.filter((card) =>
      quotesMotif(seen.songs.get(card.card) as Song, seen, seen.index.INTRO_CONTOURS),
    );
    expect(quoting.length / seen.index.INTRO_CARDS.length).toBeLessThanOrEqual(
      seen.index.INTRO_MOTIF_MAX_SHARE,
    );
  });

  it("R5827000 opens no intro of a family that is not orchestral with the timpani-and-cymbal riser", () => {
    const risen = seen.index.INTRO_CARDS.filter(
      (card) =>
        familyOf(seen, card).descriptors.forces !== "orchestral" &&
        opensWithRiser(seen.songs.get(card.card) as Song, seen),
    );
    expect(risen.map((card) => card.card)).toEqual([]);
  });
});

describe("R5825000 the families the ruling lists", () => {
  let seen: World;
  let orchestralIntro: unknown;

  beforeAll(async () => {
    seen = await load();
    orchestralIntro = ((await import(pathToFileURL(join(INTROS, "orchestral.mjs")).href)) as { orchestralIntro: unknown }).orchestralIntro;
  });

  it("R5825000 files every intro under a family the ruling lists, and keeps no family it does not list", () => {
    expect(Object.keys(seen.index.INTRO_FAMILIES).sort()).toEqual([...RULED_FAMILIES].sort());
    for (const id of RETIRED_FAMILIES) expect(seen.index.INTRO_FAMILIES[id], id).toBeUndefined();
    for (const card of seen.index.INTRO_CARDS) expect(RULED_FAMILIES, card.card).toContain(card.family);
  });

  it("R5825000 keeps the orchestral wrapper to the epic station's build and the orchestral forces to acclaimed and epic", () => {
    const families = Object.values(seen.index.INTRO_FAMILIES);
    expect(families.filter((family) => family.build === orchestralIntro).map((family) => family.id)).toEqual(WRAPPER_FAMILIES);
    expect(families.filter((family) => family.descriptors.forces === "orchestral").map((family) => family.id).sort()).toEqual(ORCHESTRAL_FAMILIES);
    const wrapped = seen.index.INTRO_CARDS.filter((card) => usesWrapper(seen.songs.get(card.card) as Song, seen));
    for (const card of wrapped) expect(ORCHESTRAL_FAMILIES, card.card).toContain(card.family);
  });

  it("R5825000 sweeps the set's glint into the cadence of exactly the families it names", () => {
    const score = (song: Song) => JSON.stringify([song.channels, song.parts.intro.notes]);
    const probe = seen.index.INTRO_CARDS[0];
    if (probe === undefined) throw new Error("no intros");
    const sweeping = Object.values(seen.index.INTRO_FAMILIES).filter((family) => {
      const rows = seen.index.INTRO_CARDS.filter((card) => card.family === family.id);
      const cards = rows.length > 0 ? rows : [{ ...probe, card: `${probe.card}-${family.id}-probe`, family: family.id, tune: undefined }];
      return cards.some((card) => {
        const spec = seen.index.introSpec(card);
        const swapped = { ...spec, glint: (spec.glint + 1) % GM_PROGRAMS };
        return score(family.build(spec).song) !== score(family.build(swapped).song);
      });
    });
    expect(sweeping.map((family) => family.id).sort()).toEqual([...GLINT_FAMILIES].sort());
  });

  it("R5825000 gives every themed tag on an intro's row a family, and every other tag a reason it writes down", () => {
    for (const family of THEMED_TAGS.values()) expect(seen.index.INTRO_FAMILIES[family], family).toBeDefined();
    for (const card of seen.index.INTRO_CARDS) {
      for (const tag of card.tags) expect(THEMED_TAGS.has(tag) || UNFAMILIED_TAGS.includes(tag), `${card.card}: ${tag}`).toBe(true);
      const themed = card.tags.flatMap((tag) => THEMED_TAGS.get(tag) ?? []);
      if (themed.length > 0 && card.station === undefined) expect(themed, card.card).toContain(card.family);
      for (const [tribe, subs] of SUB_TRIBES) {
        if (!card.tags.some((tag) => subs.includes(tag))) continue;
        expect(card.tags, card.card).toContain(tribe);
        expect(card.family, card.card).toBe(THEMED_TAGS.get(tribe));
      }
    }
  });

  it("R8016000 names no intro family for Heroic, Disciple or Losecon", () => {
    for (const tag of ["Heroic", "Disciple", "Losecon"]) {
      expect(THEMED_TAGS.has(tag), tag).toBe(false);
      expect(UNFAMILIED_TAGS, tag).toContain(tag);
    }
  });
});
