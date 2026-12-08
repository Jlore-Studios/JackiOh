// R5828000: the AI family's card intros, built without rendering (issue #5828).
//
// The family's 44 intros are an electronic stinger in three sub-styles, not the orchestral fanfare:
// this file builds every one of them and checks the style they claim. It imports the scripts the way
// `intro-scores.test.ts` does, through `pathToFileURL`.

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
/** The boot's beat, less the jitter the body's first notes may start early by. */
const BOOT_SLACK_BEATS = 0.9;
/** The boot's length, in beats. */
const BOOT_BEATS = 1;
/** The glitch cut's length, in beats, and how many notes it stutters. */
const CUT_BEATS = 1;
const CUT_NOTES = 8;
/** How long a note may ring past the cut, in beats. */
const RING_BEATS = 0.5;

interface IntroRow {
  card: string;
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
  parts: { intro: { notes: Note[]; bends: { t: number; ch: number; value: number }[]; beats: number }; body: { beats: number } };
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

interface AiModule {
  AI_MOTIF_QUOTE_MAX: number;
  AI_OPENING: string;
  AI_ENDING: string;
  AI_ACCOMPANIMENT: string;
  AI_CH: { lead: number; bass: number; color: number };
  aiEndBeats: (bpb: number) => number;
  aiSubStyle: (card: IntroRow) => string;
}

interface World {
  index: IntrosIndex;
  ai: AiModule;
  orchestral: { orchestralIntro: unknown };
  gestures: { RISER_OPENING: string; TUTTI_ENDING: string };
  cards: IntroRow[];
  songs: Map<string, { song: Song; tail: number }>;
  drums: number;
  crash2: number;
  programs: number[];
  pitch: (key: Song["key"], degree: number) => number;
}

let world: World | undefined;

async function load(): Promise<World> {
  if (world !== undefined) return world;
  const index = (await import(pathToFileURL(join(INTROS, "index.mjs")).href)) as unknown as IntrosIndex;
  const ai = (await import(pathToFileURL(join(INTROS, "families", "ai.mjs")).href)) as unknown as AiModule;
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
  const cards = index.INTRO_CARDS.filter((card) => card.family === "ai");
  const next: World = {
    index,
    ai,
    orchestral,
    gestures,
    cards,
    songs: new Map(cards.map((card) => [card.card, index.cardIntro(card)])),
    drums: compose.DRUMS,
    crash2: compose.DR.crash2,
    programs: (["timpani", "brass", "choir", "tremolo", "orchHit", "trombone"] as const).map((name) => compose.GM[name] as number),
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

describe("R5828000 the AI family's intros are an electronic stinger", () => {
  let seen: World;

  beforeAll(async () => {
    seen = await load();
  });

  it("R5828000 builds every AI intro in the new style, never the orchestral wrapper or its riser and tutti hold", () => {
    expect(seen.cards.length).toBe(44);
    const family = seen.index.INTRO_FAMILIES.ai as Family;
    expect(family.descriptors).toEqual({
      opening: seen.ai.AI_OPENING,
      ending: seen.ai.AI_ENDING,
      accompaniment: seen.ai.AI_ACCOMPANIMENT,
      meters: [4],
      forces: "electronic",
    });
    expect(family.descriptors.opening).not.toBe(seen.gestures.RISER_OPENING);
    expect(family.descriptors.ending).not.toBe(seen.gestures.TUTTI_ENDING);
    expect(family.build).not.toBe(seen.orchestral.orchestralIntro);
    const others = Object.values(seen.index.INTRO_FAMILIES).filter((f) => f !== family);
    const triple = [seen.ai.AI_OPENING, seen.ai.AI_ENDING, seen.ai.AI_ACCOMPANIMENT].join(" / ");
    for (const other of others) {
      const d = other.descriptors;
      expect([d.opening, d.ending, d.accompaniment].join(" / ")).not.toBe(triple);
    }
    for (const card of seen.cards) {
      const song = songOf(seen, card);
      expect(song.beatsPerBar, card.card).toBe(4);
      expect(song.parts.intro.notes.filter((n) => n.ch === seen.drums && n.note === seen.crash2), card.card).toEqual([]);
      const used = new Set(Object.values(song.channels).map((channel) => channel.program));
      for (const program of seen.programs) expect(used.has(program), `${card.card} program ${program}`).toBe(false);
    }
  });

  it("R631 R5828000 hands every AI intro off on a bar line: the ending is what the boot leaves of the bar", () => {
    // The ending fills the bar the one-beat boot started: three beats in four.
    expect(seen.ai.aiEndBeats(4)).toBe(4 - BOOT_BEATS);
    for (const card of seen.cards) {
      const song = songOf(seen, card);
      const bars = song.parts.intro.beats / song.beatsPerBar;
      expect(Number.isInteger(bars), `${card.card}: ${bars} bars`).toBe(true);
    }
  });

  it("R5828000 opens on a boot chime and ends on a glitch cut: the lead's last note stuttered, bent down, then nothing", () => {
    for (const card of seen.cards) {
      const song = songOf(seen, card);
      const notes = song.parts.intro.notes;
      const end = song.parts.intro.beats;
      // The ending's downbeat, where the cut strikes; after its beat, dead air to the bar line.
      const downbeat = end - seen.ai.aiEndBeats(song.beatsPerBar);
      const silence = downbeat + CUT_BEATS;
      const lead = notes.filter((n) => n.ch === seen.ai.AI_CH.lead);
      // The boot: handshake blips on the lead and the chime's two notes in its first beat.
      expect(lead.filter((n) => n.t < BOOT_SLACK_BEATS).length, card.card).toBeGreaterThanOrEqual(4);
      expect(notes.filter((n) => n.ch === seen.ai.AI_CH.color && n.t < BOOT_SLACK_BEATS).length, card.card).toBe(2);
      // The cut: eight thirty-seconds of one pitch in the ending's first beat, from its downbeat, and no note that outlives it.
      const cut = lead.filter((n) => n.t >= downbeat - 1e-9);
      expect(cut.length, card.card).toBe(CUT_NOTES);
      expect((cut[0] as Note).t, card.card).toBeCloseTo(downbeat, 9);
      for (const n of cut) expect(n.t, card.card).toBeLessThan(silence - 1e-9);
      expect(new Set(cut.map((n) => n.note)).size, card.card).toBe(1);
      expect((cut[0] as Note).vel, card.card).toBeGreaterThan((cut[cut.length - 1] as Note).vel);
      const bends = song.parts.intro.bends.filter((b) => b.ch === seen.ai.AI_CH.lead && b.t >= downbeat - 1e-9);
      expect(Math.min(...bends.map((b) => b.value)), card.card).toBeLessThan(0);
      for (const n of notes) {
        expect(n.t, `${card.card} ch ${n.ch} starts after the cut`).toBeLessThan(silence - 1e-9);
        expect(n.t + n.dur, `${card.card} ch ${n.ch}`).toBeLessThanOrEqual(silence + RING_BEATS);
      }
    }
  });

  it("R5828000 quotes the motif in at most AI_MOTIF_QUOTE_MAX AI intros", () => {
    const quoting = seen.cards.filter((card) => quotesMotif(songOf(seen, card), seen));
    expect(quoting.map((card) => card.card).length).toBeLessThanOrEqual(seen.ai.AI_MOTIF_QUOTE_MAX);
  });

  it("R5828000 covers the AI cards in three sub-styles, one intro per card, each build the same every time", () => {
    const styles = new Map<string, number>();
    for (const card of seen.cards) styles.set(seen.ai.aiSubStyle(card), (styles.get(seen.ai.aiSubStyle(card)) ?? 0) + 1);
    expect([...styles.keys()].sort()).toEqual(["assistant", "overclock", "rogue"]);
    for (const count of styles.values()) expect(count).toBeGreaterThanOrEqual(8);
    const programs = new Map<string, Set<number>>();
    for (const card of seen.cards) {
      const sub = seen.ai.aiSubStyle(card);
      const lead = (songOf(seen, card).channels[seen.ai.AI_CH.lead] as { program: number }).program;
      programs.set(sub, (programs.get(sub) ?? new Set<number>()).add(lead));
    }
    const leads = [...programs.values()].map((set) => [...set].join());
    expect(new Set(leads).size, JSON.stringify(leads)).toBe(3);
    const ids = seen.cards.map((card) => songOf(seen, card).id);
    expect(new Set(ids).size).toBe(seen.cards.length);
    for (const card of seen.cards) {
      expect(songOf(seen, card).id).toBe(`intro-${card.card}`);
      expect(songOf(seen, card).parts.body.beats).toBe(0);
      const again = seen.index.cardIntro(card).song;
      expect(again.parts.intro.notes, card.card).toEqual(songOf(seen, card).parts.intro.notes);
    }
  });

  it("R5828000 holds the AI scores to the length limits and grows each Mythic past every Legendary by overclocking", () => {
    let legendaryMax = 0;
    let mythicMin = Infinity;
    for (const card of seen.cards) {
      const built = seen.songs.get(card.card) as { song: Song; tail: number };
      const music = (built.song.parts.intro.beats * 60) / built.song.bpm;
      const file = music + built.tail;
      expect(music, card.card).toBeGreaterThanOrEqual(MUSIC_INTRO_MIN_S - 1e-9);
      if (card.rarity === "Mythic") {
        expect(file, card.card).toBeGreaterThanOrEqual(seen.index.INTRO_MYTHIC_MIN_S - 1e-9);
        expect(file, card.card).toBeLessThanOrEqual(MUSIC_INTRO_MAX_S + 1e-9);
        mythicMin = Math.min(mythicMin, file);
        // The overclock: thirty-second runs of the arpeggio across the climb.
        const runs = built.song.parts.intro.notes.filter((n) => n.ch === 1 && n.dur < 0.125);
        expect(runs.length, card.card).toBeGreaterThan(0);
      } else {
        expect(file, card.card).toBeLessThanOrEqual(MUSIC_INTRO_LEGENDARY_MAX_S + 1e-9);
        legendaryMax = Math.max(legendaryMax, file);
      }
    }
    expect(mythicMin).toBeGreaterThan(legendaryMax);
  });
});
