// R5827000: the card intros' scores, built without rendering (issue #5827).
//
// Each Legendary and Mythic card, and every token printed Legendary or Mythic, has an intro
// of its own in its family's style. This file builds every score from `scripts/music/intros/`
// and holds it to the length limits, so each family part can run it on its own. It imports the
// scripts the way `e2e-smoke-selection.test.ts` does, through `pathToFileURL`.

import { readdirSync, readFileSync } from "node:fs";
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
const MANIFEST = join(HERE, "../audio/music-manifest.json");

interface IntroRow {
  card: string;
  name: string;
  set: string;
  type: string;
  tags: string[];
  rarity: string;
  station?: string;
  family: string;
  tune?: unknown;
}

interface FamilyDescriptors {
  opening: string;
  ending: string;
  accompaniment: string;
  meters: number[];
  forces: string;
}

interface Family {
  id: string;
  palette: unknown;
  paletteOf?: (card: IntroRow) => unknown;
  descriptors: FamilyDescriptors;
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
  key: unknown;
  channels: Record<string, { program: number }>;
  parts: {
    intro: { notes: Note[]; beats: number };
    body: { notes: Note[]; beats: number };
  };
  post: { fadeOutS?: number; loudnessOverFile?: boolean };
}

interface IntrosIndex {
  INTRO_CARDS: IntroRow[];
  INTRO_FAMILIES: Record<string, Family>;
  INTRO_TRACKS: { id: string; loop: boolean; build: () => { song: Song; tail: number } }[];
  INTRO_TAIL_S: number;
  INTRO_FADE_S: number;
  INTRO_SPAN_S: number[];
  INTRO_LEGENDARY_MAX_S: number;
  INTRO_MYTHIC_MIN_S: number;
  INTRO_MAX_S: number;
  cardIntro: (card: IntroRow) => { song: Song; tail: number };
}

describe("R5827000 the card intros' scores", () => {
  let index: IntrosIndex;

  beforeAll(async () => {
    index = (await import(pathToFileURL(join(INTROS, "index.mjs")).href)) as unknown as IntrosIndex;
  });

  it("R5827000 builds every intro's score without rendering, one per card, each a sting named after its card", () => {
    expect(index.INTRO_TRACKS.length).toBe(index.INTRO_CARDS.length);
    const ids = index.INTRO_TRACKS.map((track) => track.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const card of index.INTRO_CARDS) {
      expect(ids, card.card).toContain(`intro-${card.card}`);
      expect(["Legendary", "Mythic"], card.card).toContain(card.rarity);
    }
    for (const track of index.INTRO_TRACKS) {
      expect(track.loop, track.id).toBe(false);
      const card = index.INTRO_CARDS.find((row) => `intro-${row.card}` === track.id);
      expect(card, track.id).toBeDefined();
      const { song, tail } = track.build();
      expect(song.id, track.id).toBe(track.id);
      expect(song.parts.body.beats, track.id).toBe(0);
      expect(tail, track.id).toBe(index.INTRO_TAIL_S);
      expect(song.post.fadeOutS, track.id).toBe(index.INTRO_FADE_S);
      expect(song.post.loudnessOverFile, track.id).toBe(true);
    }
  });

  it("R5827000 holds every score to the length limits: a Legendary's file to INTRO_LEGENDARY_MAX_S, a Mythic's from INTRO_MYTHIC_MIN_S to INTRO_MAX_S, its music to MUSIC_INTRO_MIN_S at least", () => {
    expect(index.INTRO_SPAN_S[0]).toBe(MUSIC_INTRO_MIN_S);
    expect(index.INTRO_MAX_S).toBe(MUSIC_INTRO_MAX_S);
    expect(index.INTRO_LEGENDARY_MAX_S).toBe(MUSIC_INTRO_LEGENDARY_MAX_S);
    for (const card of index.INTRO_CARDS) {
      const { song, tail } = index.cardIntro(card);
      const music = (song.parts.intro.beats * 60) / song.bpm;
      const file = music + tail;
      expect(music, card.card).toBeGreaterThanOrEqual(MUSIC_INTRO_MIN_S - 1e-9);
      if (card.rarity === "Mythic") {
        expect(file, card.card).toBeGreaterThanOrEqual(index.INTRO_MYTHIC_MIN_S - 1e-9);
        expect(file, card.card).toBeLessThanOrEqual(index.INTRO_MAX_S + 1e-9);
      } else {
        expect(file, card.card).toBeLessThanOrEqual(index.INTRO_LEGENDARY_MAX_S + 1e-9);
      }
    }
  });

  it("R631 R5825000 ends every intro's music on a bar line, a Legendary and a Mythic of every family included, so its sting hands off on one", () => {
    // music-assets.test.ts holds the rendered files to it; this holds the scores, before any render.
    const firsts = new Map<string, IntroRow>();
    for (const card of index.INTRO_CARDS) if (!firsts.has(card.family)) firsts.set(card.family, card);
    const probes = [...firsts.values()].flatMap((row) =>
      ["Legendary", "Mythic"].map((rarity) => ({ ...row, card: `${row.card}-${rarity.toLowerCase()}-probe`, rarity })),
    );
    for (const card of [...index.INTRO_CARDS, ...probes]) {
      const { song } = index.cardIntro(card);
      const bars = song.parts.intro.beats / song.beatsPerBar;
      expect(Math.abs(bars - Math.round(bars)), `${card.card}: ${bars} bars`).toBeLessThan(1e-9);
    }
  });

  it("R5825000 plays every row's tune: no row writes a melody or an extra its family never reads", () => {
    const score = (song: Song) => JSON.stringify([song.channels, song.parts.intro.notes, song.bpm]);
    const dead: string[] = [];
    for (const card of index.INTRO_CARDS) {
      const tune = card.tune as { melody?: [number, number][]; extra?: unknown } | undefined;
      if (tune === undefined) continue;
      const played = score(index.cardIntro(card).song);
      // A tune its family throws on is one it reads.
      const moves = (other: object) => {
        try {
          return score(index.cardIntro({ ...card, tune: other }).song) !== played;
        } catch {
          return true;
        }
      };
      const raised = tune.melody?.map(([degree, beats]) => [degree + 1, beats]);
      if (raised !== undefined && !moves({ ...tune, melody: raised })) dead.push(`${card.card}: melody`);
      if (tune.extra !== undefined && !moves({ ...tune, extra: undefined })) dead.push(`${card.card}: extra`);
    }
    expect(dead).toEqual([]);
  });

  it("R5827000 files each card's row under the family it names, a Plagiarized card under plagiarized, and has a module for every family", async () => {
    // A family's module is `families/<id>.mjs`, or `families/<folder>/<id>.mjs` for a part that keeps its own
    // folder; a module whose name starts with an underscore is a helper of its folder, no family.
    const entries = readdirSync(join(INTROS, "families"), { withFileTypes: true });
    const ownFolder = entries
      .filter((entry) => entry.isDirectory())
      .flatMap((entry) => readdirSync(join(INTROS, "families", entry.name)))
      .filter((name) => name.endsWith(".mjs") && !name.startsWith("_"))
      .map((name) => name.slice(0, -".mjs".length));
    const modules = [
      ...entries.filter((entry) => entry.isFile() && entry.name.endsWith(".mjs")).map((entry) => entry.name.slice(0, -".mjs".length)),
      ...ownFolder,
    ].sort();
    expect(new Set(modules).size).toBe(modules.length);
    expect(modules).toEqual(Object.keys(index.INTRO_FAMILIES).sort());
    // Each card's row is filed once, in the file named after its family; the files of the five type fallbacks
    // (unit, spell, field-spell, trap, field-trap) hold the rows of the families that have a folder of their own.
    const filed = new Set<string>();
    for (const name of readdirSync(join(INTROS, "cards")).filter((file) => file.endsWith(".mjs"))) {
      const rows = (
        (await import(pathToFileURL(join(INTROS, "cards", name)).href)) as unknown as { CARDS: IntroRow[] }
      ).CARDS;
      for (const row of rows) {
        expect(filed.has(row.card), row.card).toBe(false);
        const generic = ["unit", "spell", "field-spell", "trap", "field-trap"].includes(name.slice(0, -".mjs".length));
        const owner = generic ? ownFolder : [name.slice(0, -".mjs".length)];
        expect(owner, row.card).toContain(row.family);
        filed.add(row.card);
      }
    }
    expect(filed.size).toBe(index.INTRO_CARDS.length);
    for (const row of index.INTRO_CARDS) expect(filed.has(row.card), row.card).toBe(true);
    for (const row of index.INTRO_CARDS) {
      expect(index.INTRO_FAMILIES[row.family], row.card).toBeDefined();
      expect(row.family === "plagiarized", row.card).toBe(row.tags.includes("Plagiarized"));
    }
  });

  it("R5827000 keeps the intros in catalog order, the order the manifest lists them in", () => {
    const manifest = JSON.parse(readFileSync(MANIFEST, "utf8")) as {
      files: Record<string, unknown>;
    };
    const listed = Object.keys(manifest.files).filter((id) => id.startsWith("intro-"));
    expect(listed.length).toBe(index.INTRO_CARDS.length);
    expect(index.INTRO_TRACKS.map((track) => track.id)).toEqual(listed);
  });
});
