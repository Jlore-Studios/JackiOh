// What Battlegrounds' music is at a moment of the game (R9953000, R9953001), pure: the tune, a fight's stems and the sting
// that ends it. `modeMusic.ts` reads the moment off the game and asks the player for the answer.

import type { MusicRequest } from "../audio/music.ts";
import { modeTracks } from "../audio/musicData.ts";
import type { MusicManifest } from "../audio/types.ts";

export type Sting = "bg-won" | "bg-lost" | "bg-out" | "bg-first";

export type ModeMoment = {
  /** The shop's round, or the one to come once a round's fight is over; the hero pick is the first shop's. */
  round: number;
  /** Few are left (`TENSE_ALIVE`). */
  tense: boolean;
  /** The fight on the board, at the step shown. */
  fight: { intensity: number; closeness: number } | null;
  /** What has just ended, played before the tavern comes back. */
  sting: Sting | null;
};

const TAVERN = { house: 1, tense: 0 };
const TAVERN_TENSE = { house: 0, tense: 1 };
/** With dynamic music off a fight plays one mix from end to end. */
const STEADY = { pulse: 1, drive: 1, theme: 1 };

/** The intensity a stem comes in at, softly, and is full from. */
const DRIVE = { from: 0.2, full: 0.4 };
const THEME = { from: 0.4, full: 0.6 };
const PEAK = { from: 0.7, full: 0.9 };
/** The gain a stem comes in at, so that it is heard to. */
const STEM_SOFT = 0.6;
/** A fight is tense from this close on, fully once a side is left with nothing, and a late round's always. */
const CLOSE_FROM = 0.6;
const STEM_STEPS = 10;

const share = (value: number, { from, full }: { from: number; full: number }): number => Math.min(1, Math.max(0, (value - from) / (full - from)));

/** In tenths, so a step that hardly differs moves nothing. */
const inTenths = (gain: number): number => Math.round(gain * STEM_STEPS) / STEM_STEPS;

const opened = (intensity: number, at: { from: number; full: number }): number =>
  intensity < at.from ? 0 : inTenths(STEM_SOFT + (1 - STEM_SOFT) * share(intensity, at));

export function stemsAt({ intensity, closeness }: NonNullable<ModeMoment["fight"]>, tense: boolean): Record<string, number> {
  const close = tense ? 1 : share(closeness, { from: CLOSE_FROM, full: 1 });
  return {
    pulse: 1,
    drive: opened(intensity, DRIVE),
    theme: opened(intensity, THEME),
    peak: opened(intensity, PEAK),
    // A late round's is there from the first bar, and a close fight's grows with it.
    tense: inTenths(close * (tense ? 1 : opened(intensity, DRIVE))),
  };
}

const nth = (tracks: readonly string[], n: number): string | null => tracks[n % tracks.length] ?? null;

export const tavernTrack = (manifest: MusicManifest, rotation: number, round: number): string | null => nth(modeTracks("tavern", manifest), rotation + round);
export const combatTrack = (manifest: MusicManifest, rotation: number, round: number): string | null => nth(modeTracks("combat", manifest), rotation + round);

/** `rotation` is the game's own, so two games open on different tunes. */
export function modeRequest(moment: ModeMoment, manifest: MusicManifest, rotation: number, dynamic: boolean): MusicRequest {
  const { round, fight, sting } = moment;
  const tense = dynamic && moment.tense;
  if (fight !== null) {
    return { track: combatTrack(manifest, rotation, round), onBeat: true, stems: dynamic ? stemsAt(fight, tense) : STEADY };
  }
  const played = dynamic ? sting : null;
  return { track: tavernTrack(manifest, rotation, round), intro: played, onBeat: played !== null, stems: tense ? TAVERN_TENSE : TAVERN };
}
