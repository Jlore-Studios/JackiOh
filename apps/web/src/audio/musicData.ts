// Music track and station lookups (SPEC §10.11 "Music", R631; #4130); manifests load lazily.

import { MUSIC_ROTATION_KEY, MUSIC_STATIONS } from "./constants.ts";
import { soundTablesNow } from "./soundTablesLoader.ts";
import type { MusicCardEntry, MusicManifest, MusicStation, MusicStem, MusicTrack } from "./types.ts";
import { isRecord } from "../wire/json.ts";
import { getStored, setStored } from "../net/storage.ts";

/** The main menu theme: every screen without a board plays it. */
export const MENU_TRACK = "menu";
/** The result stings, each with its loop for the results screen. */
export const RESULT_TRACKS = { victory: "victory", defeat: "defeat", draw: "draw" } as const;

function fail(file: string, path: string, problem: string): never {
  throw new Error(`${file}: ${path}: ${problem}`);
}

function finite(value: unknown, path: string): number {
  if (typeof value !== "number" || !Number.isFinite(value) || value < 0) fail("music-manifest.json", path, "must be a number ≥ 0");
  return value;
}

function finiteOrNull(value: unknown, path: string): number | null {
  return value === null ? null : finite(value, path);
}

/** R9953001: at least one, each with a name of its own and its loop inside the file. */
function stemsIn(raw: unknown, track: MusicTrack, at: string): MusicStem[] {
  if (!Array.isArray(raw) || raw.length === 0 || track.loopStart === null) fail("music-manifest.json", `${at}.stems`, "must be a loop's stems");
  const loopStart = track.loopStart;
  const stems = raw.map((stem: unknown, index): MusicStem => {
    const path = `${at}.stems[${String(index)}]`;
    if (!isRecord(stem) || typeof stem.name !== "string") fail("music-manifest.json", path, "needs a name");
    const read = { name: stem.name, at: finite(stem.at, `${path}.at`), loopEnd: finite(stem.loopEnd, `${path}.loopEnd`) };
    if (read.loopEnd <= loopStart || read.at + read.loopEnd > track.duration) fail("music-manifest.json", path, "needs a loop within its file");
    return read;
  });
  if (new Set(stems.map(({ name }) => name)).size !== stems.length) fail("music-manifest.json", `${at}.stems`, "must have names of their own");
  return stems;
}

/** Total over the generator's output: every field checked, a loop's span inside its file. */
export function parseMusicManifest(raw: unknown): MusicManifest {
  if (!isRecord(raw) || raw.version !== 1 || !isRecord(raw.files)) fail("music-manifest.json", "$", "must be { version: 1, files }");
  const files: Record<string, MusicTrack> = {};
  for (const [id, entry] of Object.entries(raw.files)) {
    const at = `files.${id}`;
    if (!isRecord(entry)) fail("music-manifest.json", at, "must be an object");
    if (typeof entry.hash !== "string") fail("music-manifest.json", `${at}.hash`, "must be a string");
    if (typeof entry.loop !== "boolean") fail("music-manifest.json", `${at}.loop`, "must be a boolean");
    const track: MusicTrack = {
      hash: entry.hash,
      bytes: finite(entry.bytes, `${at}.bytes`),
      bpm: finite(entry.bpm, `${at}.bpm`),
      beatsPerBar: finite(entry.beatsPerBar, `${at}.beatsPerBar`),
      loop: entry.loop,
      intro: finite(entry.intro, `${at}.intro`),
      duration: finite(entry.duration, `${at}.duration`),
      loopStart: finiteOrNull(entry.loopStart, `${at}.loopStart`),
      loopEnd: finiteOrNull(entry.loopEnd, `${at}.loopEnd`),
      handoff: finiteOrNull(entry.handoff, `${at}.handoff`),
    };
    if (track.bpm <= 0 || track.beatsPerBar <= 0) fail("music-manifest.json", at, "needs a tempo and a metre");
    if (track.loop) {
      if (track.loopStart === null || track.loopEnd === null || track.loopEnd <= track.loopStart || track.loopEnd > track.duration) {
        fail("music-manifest.json", at, "a loop needs loopStart < loopEnd ≤ duration");
      }
    } else if (track.handoff === null || track.handoff > track.duration) {
      fail("music-manifest.json", at, "a sting needs a handoff within its file");
    }
    if (entry.stems !== undefined) track.stems = stemsIn(entry.stems, track, at);
    files[id] = track;
  }
  return { version: 1, format: typeof raw.format === "string" ? raw.format : "", files };
}

/** Every entry names a track the manifest has, and a station that exists. */
export function parseMusicCards(raw: unknown, manifest: MusicManifest): Record<string, MusicCardEntry> {
  if (!isRecord(raw) || raw.version !== 1 || !isRecord(raw.cards)) fail("music-cards.json", "$", "must be { version: 1, cards }");
  const cards: Record<string, MusicCardEntry> = {};
  for (const [defId, entry] of Object.entries(raw.cards)) {
    if (!isRecord(entry)) fail("music-cards.json", defId, "must be an object");
    const out: MusicCardEntry = {};
    if (entry.theme !== undefined) fail("music-cards.json", `${defId}.theme`, "is retired: no card plays a theme (R822000)");
    if (entry.station !== undefined) {
      const station = MUSIC_STATIONS.find((s) => s === entry.station);
      if (station === undefined) fail("music-cards.json", `${defId}.station`, `must be one of ${MUSIC_STATIONS.join(", ")}`);
      out.station = station;
    }
    if (entry.intro !== undefined) {
      // R1352: a card's intro is a sting of its own, which plays once.
      if (typeof entry.intro !== "string" || manifest.files[entry.intro]?.loop !== false) fail("music-cards.json", `${defId}.intro`, "must name a track that plays once");
      out.intro = entry.intro;
    }
    if (out.station === undefined && out.intro === undefined) fail("music-cards.json", defId, "needs a station or an intro");
    cards[defId] = out;
  }
  return cards;
}

export function musicUrl(id: string, hash: string): string {
  return `${import.meta.env.BASE_URL}audio/music/${id}.m4a?v=${hash}`;
}

/** A station's in-game tracks, `<station>-1`, `<station>-2`, …, in order: the ones a match rotates through. */
export function stationTracks(station: MusicStation, manifest?: MusicManifest): string[] {
  const m = manifest ?? soundTablesNow()?.musicManifest;
  if (!m) return [];
  const prefix = `${station}-`;
  return Object.keys(m.files)
    .filter((id) => id.startsWith(prefix) && /^\d+$/.test(id.slice(prefix.length)))
    .sort((a, b) => Number(a.slice(prefix.length)) - Number(b.slice(prefix.length)));
}

export function dangerTrack(station: MusicStation): string {
  return `${station}-danger`;
}

export function startTrack(station: MusicStation): string {
  return `${station}-start`;
}

/** A station's own music (in-game or low health), which picks up where it left off within a match. */
export function isStationTrack(id: string, manifest?: MusicManifest): boolean {
  const m = manifest ?? soundTablesNow()?.musicManifest;
  if (m) {
    return MUSIC_STATIONS.some((station) => id === dangerTrack(station) || stationTracks(station, m).includes(id));
  }
  return MUSIC_STATIONS.some((station) => id === dangerTrack(station) || (id.startsWith(`${station}-`) && /^\d+$/.test(id.slice(`${station}-`.length))));
}

/** Battlegrounds' own music (R9953000): `bg-tavern-1`…, `bg-combat-1`… in order, and its stings. */
export function modeTracks(kind: "tavern" | "combat", manifest: MusicManifest): string[] {
  return Object.keys(manifest.files).filter((id) => id.startsWith(`bg-${kind}-`));
}

/** What picks up where it left off: a station's music, and Battlegrounds' tavern (R9953000). */
export function resumesTrack(id: string): boolean {
  return id.startsWith("bg-tavern-") || isStationTrack(id);
}

export function readRotation(): number {
  const n = Number(getStored(MUSIC_ROTATION_KEY));
  return Number.isInteger(n) && n >= 0 ? n : 0;
}

/** Moves the counter on for a new match and returns the value this match uses. */
export function nextRotation(): number {
  const n = readRotation();
  // Storage that refuses it: every match plays the first track, which is still music.
  setStored(MUSIC_ROTATION_KEY, String(n + 1));
  return n;
}
