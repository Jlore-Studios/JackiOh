// Tools the spell families share (R5835000–R5835007); the underscore keeps it out of the family list.
// ../../README.md says who owns this file.

import { DRUMS, chord, chordPitches, createSong, instrument, note } from "../../../compose.mjs";
import { key, voicing } from "../../../theory.mjs";
import { octaveFor } from "../../gestures.mjs";

/** A Mythic's extra reverb. */
const MYTHIC_ROOM_BONUS = 0.1;
const MYTHIC_LEVEL_BONUS = 0.08;
/** The drum kit's level and reverb. */
const KIT_VOLUME = 80;
const KIT_REVERB = 30;
/** A struck chord's spread, in beats. */
const STRIKE_SPREAD_BEATS = 0.012;

/** A family's song, its voices (`{ channel: [program, volume, pan, reverb] }`) and kit; sets `s.leadOctave`. */
export function setup(s, { room, damp, level, voices, kit = null }) {
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode) });
  song.reverb = { room: room + (s.mythic ? MYTHIC_ROOM_BONUS : 0), damp, width: 1, level: level + (s.mythic ? MYTHIC_LEVEL_BONUS : 0) };
  s.leadOctave = octaveFor(song.key, s.melody, s.palette.center);
  for (const [ch, [program, volume, pan, reverb]] of Object.entries(voices)) instrument(song, Number(ch), program, { volume, pan, reverb });
  if (kit !== null) instrument(song, DRUMS, kit, { volume: KIT_VOLUME, reverb: KIT_REVERB });
  return song;
}

/** Bar `bar` of a melody (wrapping), as [degree, beats]. */
export function barOf(notes, bar, bpb) {
  const bars = Math.round(notes.reduce((sum, [, beats]) => sum + beats, 0) / bpb);
  const want = ((bar % bars) + bars) % bars;
  let at = 0;
  const out = [];
  for (const [degree, beats] of notes) {
    if (at >= want * bpb - 1e-9 && at < (want + 1) * bpb - 1e-9) out.push([degree, beats]);
    at += beats;
  }
  return out;
}

/** An ending's beats: what the opening left of its bar. */
export const endingBeats = (s, openingBeats) => s.bpb - (openingBeats % s.bpb) || s.bpb;

/** Chord `token` struck at once on `ch` around `center`. */
export function strike(sec, ch, token, { at = 0, dur, center = 60, vel = 70 }) {
  voicing(chordPitches(sec.k, chord(token)), center).forEach((n, i) => note(sec, ch, at + i * STRIKE_SPREAD_BEATS, dur, n, vel, { exact: true }));
}
