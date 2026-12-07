// The card intros' gestures (R1352, R2722000, R5827000): the riser, the Mythic motif, the full
// ensemble, the ending and the set glint, as helpers a family may use if it wants to. See
// README.md for who owns what.

import {
  DR, DRUMS, GM,
  arp, bass, bend, cc, comp, drums, line, note, pad, roots, section,
  MOTIF_CELL,
  alterOf, chord, chordAt, chordPitches,
} from "../compose.mjs";
import { pitch, rng, seedOf, voicing } from "../theory.mjs";

/** R2722000: a Legendary's riser, in beats: a pickup into the melody's first downbeat. */
export const INTRO_LEGENDARY_RISER_BEATS = 1;
/** R2722000: about how long a Mythic's riser runs, in seconds, rounded to whole beats of its tempo. */
export const INTRO_MYTHIC_RISER_S = 1.2;

/**
 * R2722000: the contours a Mythic's own motif takes, in degrees of the key from its chord's root:
 * wide leaps through the chord, the way a hero's theme climbs, each its own shape.
 */
export const MYTHIC_MOTIF_CONTOURS = [
  [0, 4, 7, 9, 7],
  [0, -3, 4, 7, 11],
  [0, 7, 6, 4, 9],
  [0, 2, 4, 9, 7],
  [7, 4, 0, 4, 11],
];
/** R2722000: one bar's rhythm for a Mythic motif's five notes, by beats in the bar. */
export const MYTHIC_MOTIF_RHYTHMS = {
  4: [[1, 0.5, 0.5, 1, 1], [0.75, 0.25, 1, 1, 1], [0.5, 0.5, 1, 0.5, 1.5], [1.5, 0.5, 0.5, 0.5, 1]],
  3: [[0.5, 0.5, 0.5, 0.5, 1], [1, 0.5, 0.5, 0.5, 0.5], [0.75, 0.25, 1, 0.5, 0.5]],
};

/** R2722000: the tutti's velocity, a Legendary's and a Mythic's. */
export const INTRO_TUTTI_VEL = { legendary: 84, mythic: 104 };

/** R2722000: the channels the full ensemble adds, past the ones every intro already uses (0–8, 10). */
export const TUTTI_CH = { brass: 11, choir: 12, tremolo: 13, hit: 14, trombone: 15 };

/**
 * The set's glint into the cadence (a set not listed here takes Classic+'s). The Meditative set's is a
 * kalimba, a plucked run that rings like the set's East-Asian colors (compose.mjs's GM table names no
 * koto or shamisen); the Meditative+ set's is a music box, the kalimba's plucked comb wound up; the
 * Stinkyscape set's is a crystal, a glassy synth bell like a star's glint (R1883000); the Training
 * Grounds set's is a xylophone, wood struck like the yard's practice swords (R2202001); the
 * Stinkyscape+ set's is a glockenspiel, a bright steel chime over the Stinkyscape set's crystal (R3572000);
 * the single-player Infinite Assault set's is the synth "brightness", a glassy digital bell for the cards a
 * machine writes (R4596000); the Felinors vs Humans set's is a vibraphone, a cool struck bar that purrs on
 * its motor (R5222001).
 */
export const INTRO_SET_GLINT = {
  Core: GM.harp, Classic: GM.dulcimer, "Classic+": GM.celesta, Meditative: GM.kalimba, "Meditative+": GM.musicBox, Stinkyscape: GM.crystal,
  "Training Grounds": GM.xylophone, "Stinkyscape+": GM.glock, "Infinite Assault": GM.brightness,
  "Felinors vs Humans": GM.vibes,
};

/** R5827000: the opening every family declares, the timpani-and-cymbal riser into the downbeat. */
export const RISER_OPENING = "timpani-cymbal-riser";
/** R5827000: the ending every family declares, the tonic struck by everything and held. */
export const TUTTI_ENDING = "tutti-hold";
/** R5827000: the set's glint swept up into the cadence (INTRO_SET_GLINT's instrument). */
export function setGlint(sec) {
  glintRun(sec, 6, lastBarOf(sec) - 0.625, { count: 5, center: 70, vel: 46 });
}

/** Where the last bar starts, in beats from the intro's top. */
export const lastBarOf = (sec) => (sec.bars - 1) * sec.song.beatsPerBar;

/** The cadence's chords held through the last bar. */
export function holdCadence(sec, ch, center, vel) {
  comp(sec, { ch, hits: [[0, sec.song.beatsPerBar, 1]], center, vel, from: lastBarOf(sec) });
}

/** A quick run up (or down) the chord sounding at `at`: a harp's glissando, a celesta's glint. */
export function glintRun(sec, ch, at, { count = 6, step = 0.125, center = 72, vel = 52, down = false } = {}) {
  const voiced = voicing(chordPitches(sec.k, chordAt(sec, at)), center);
  const ext = [...voiced, ...voiced.map((n) => n + 12), ...voiced.map((n) => n + 24)];
  const n = Math.min(count, ext.length);
  for (let i = 0; i < n; i += 1) {
    const at2 = at + i * step;
    if (at2 >= sec.beats - 1e-9) break;
    note(sec, ch, at2, step * 2, ext[down ? n - 1 - i : i], vel * (0.75 + (0.25 * i) / n));
  }
}

/** A timpani roll on the coming chord's root, from `at` for `beats`, into a stroke where it lands. */
export function timpaniRoll(sec, ch, at, beats, vel = 70) {
  const land = Math.min(at + beats, sec.beats - 0.01);
  const c = chordAt(sec, land);
  const n = pitch(sec.k, c.root, -2, alterOf(c, c.root));
  for (let t = 0; t < beats - 1e-9; t += 0.125) note(sec, ch, at + t, 0.125, n, vel * (0.35 + (0.55 * t) / beats), { exact: true });
  if (at + beats < sec.beats - 1e-9) note(sec, ch, at + beats, 1.5, n, vel, { exact: true });
}

/** A drum part of one bar's pattern, bounded to the meter (a 4/4 pattern in a 3/4 bar loses its fourth beat). */
export function introDrums(sec, pattern, opts = {}) {
  drums(sec, { pattern: pattern.filter(([t]) => t < sec.song.beatsPerBar - 1e-9), ...opts });
}

/** A drum part's `skip` that keeps only bar `n` (`drums` skips every bar it returns true for). */
export const onlyBar = (n) => (bar) => bar !== n;
export const onLastBar = (sec) => onlyBar(sec.bars - 1);
/** A drum part's `skip` that keeps every bar but the last, which the cadence holds. */
export const beforeLastBar = (sec) => (bar) => bar === sec.bars - 1;

/* ----- R2722000: the fanfare around the melody ----- */

/**
 * A section of `beats` beats on one chord, appended to the intro the way `section` appends bars: a
 * riser before the first downbeat, or the ending after the cadence (neither need be a whole bar).
 */
export function pickup(song, beats, token) {
  const part = song.parts.intro;
  const sec = { song, part, start: part.beats, bars: 1, beats, spans: [{ chord: chord(token), t: 0, beats, bar: 0 }], k: song.key, rng: song.rng };
  part.beats += beats;
  return sec;
}

/** The octave that centers `notes` (degrees of the key) on the MIDI note `center`. */
export function octaveFor(k, notes, center) {
  const mean = notes.reduce((sum, [d]) => sum + pitch(k, d), 0) / notes.length;
  return Math.round((center - mean) / 12);
}

/** The downbeat the riser lands on: an orchestra hit on the chord, a timpani stroke, a crash and a bass drum. */
export function downbeat(sec, vel) {
  comp(sec, { ch: TUTTI_CH.hit, hits: [[0, 0.8, 1]], center: 60, vel, until: 0.01 });
  const c = chordAt(sec, 0);
  note(sec, 4, 0, 1.5, pitch(sec.k, c.root, -2, alterOf(c, c.root)), vel, { exact: true });
  note(sec, DRUMS, 0, 0.25, DR.crash2, vel * 0.9);
  note(sec, DRUMS, 0, 0.25, DR.kick, vel * 0.9);
}

/**
 * The riser: `beats` on the dominant, a timpani roll and a cymbal roll swelling into the first
 * downbeat, the tremolo strings swelling under them (expression from 40 to full).
 */
export function introRiser(song, s, beats, vel) {
  const sec = pickup(song, beats, "V");
  pad(sec, { ch: TUTTI_CH.tremolo, center: 55, vel: vel * 0.7 });
  const steps = Math.max(4, Math.round(beats * 8));
  for (let i = 0; i <= steps; i += 1) cc(sec, TUTTI_CH.tremolo, (beats * i) / steps, 11, 40 + (87 * i) / steps);
  timpaniRoll(sec, 4, 0, beats, vel * 0.9);
  for (let t = 0; t < beats - 1e-9; t += 0.125) note(sec, DRUMS, t, 0.125, DR.crash2, 18 + ((vel - 18) * t) / beats, { exact: true });
}

/** How many bars of its own motif hold a Mythic's file to INTRO_MYTHIC_MIN_S at least: one or more. */
export function mythicBars(s, riser, ending) {
  const spb = 60 / s.bpm;
  const fixed = riser + s.bars * s.bpb + ending;
  let n = 1;
  while ((fixed + n * s.bpb) * spb + s.limits.tailS < s.limits.mythicMinS - 1e-9) n += 1;
  return n;
}

/**
 * A Mythic's own motif, picked by its id: one bar's contour and rhythm, stated by the brass and the
 * choir an octave apart over timpani, tremolo strings and the trombone, a step higher each bar.
 */
export function mythicMotif(song, s, bars, vel) {
  const r = rng(seedOf(`mythic:${s.card.card}`));
  const contour = r.pick(MYTHIC_MOTIF_CONTOURS);
  const rhythm = r.pick(MYTHIC_MOTIF_RHYTHMS[s.bpb]);
  const climb = ["I", "II", "III", "IV"];
  const sec = section(song, "intro", bars, Array.from({ length: bars }, (_, bar) => climb[bar % climb.length]));
  const notes = [];
  for (let bar = 0; bar < bars; bar += 1) contour.forEach((d, i) => notes.push([d + (bar % climb.length), rhythm[i]]));
  const octave = octaveFor(song.key, notes, 62);
  line(sec, { ch: TUTTI_CH.brass, notes, octave, vel });
  line(sec, { ch: TUTTI_CH.choir, notes, octave: octave + 1, vel: vel * 0.8 });
  pad(sec, { ch: TUTTI_CH.tremolo, center: 55, vel: vel * 0.6 });
  bass(sec, { ch: TUTTI_CH.trombone, pattern: [[0, "R", s.bpb, 1]], octave: -1, vel: vel * 0.75 });
  bass(sec, { ch: 2, pattern: [[0, "R", s.bpb, 1]], vel: 76 });
  roots(sec, { ch: 4, octave: -2, vel: vel * 0.8, hits: [[0, 0.5, 1], [s.bpb - 1, 0.5, 0.7]] });
  downbeat(sec, vel);
}

/**
 * The full ensemble under the melody: the brass doubling the tune, the tremolo strings (and a
 * Mythic's choir) holding the chords, the trombone doubling the bass, the riser's downbeat.
 */
export function introTutti(sec, s, vel) {
  line(sec, { ch: TUTTI_CH.brass, notes: s.melody, octave: octaveFor(sec.k, s.melody, 62), vel: vel * 0.8 });
  pad(sec, { ch: TUTTI_CH.tremolo, center: 55, vel: vel * 0.55 });
  if (s.mythic) pad(sec, { ch: TUTTI_CH.choir, center: 64, vel: vel * 0.6 });
  bass(sec, { ch: TUTTI_CH.trombone, pattern: [[0, "R", s.bpb, 1]], octave: -1, vel: vel * 0.75 });
  downbeat(sec, vel);
}

/**
 * The ending: the tonic struck by everything (the lead on the melody's last degree, the brass, the
 * tremolo strings and a Mythic's choir, the bass and the trombone, the orchestra hit, a second crash
 * and the bass drum) and held to the bar line, under a timpani roll that dies away with it.
 */
export function introEnding(song, s, beats, vel) {
  const sec = pickup(song, beats, "I");
  const hold = beats - 0.05;
  const tonic = s.melody[s.melody.length - 1][0];
  note(sec, 0, 0, hold, pitch(sec.k, tonic, s.leadOctave), 92, { exact: true });
  comp(sec, { ch: TUTTI_CH.brass, hits: [[0, hold, 1]], center: 60, vel: vel * 0.85 });
  pad(sec, { ch: TUTTI_CH.tremolo, center: 55, vel: vel * 0.6 });
  if (s.mythic) pad(sec, { ch: TUTTI_CH.choir, center: 64, vel: vel * 0.7 });
  bass(sec, { ch: TUTTI_CH.trombone, pattern: [[0, "R", hold, 1]], octave: -1, vel: vel * 0.8 });
  bass(sec, { ch: 2, pattern: [[0, "R", hold, 1]], vel: 80 });
  comp(sec, { ch: TUTTI_CH.hit, hits: [[0, 0.8, 1]], center: 60, vel, until: 0.01 });
  const root = pitch(sec.k, 0, -2);
  note(sec, 4, 0, 0.5, root, vel, { exact: true });
  for (let t = 0.25; t < hold - 0.25 + 1e-9; t += 0.125) note(sec, 4, t, 0.125, root, vel * (0.8 - (0.45 * (t - 0.25)) / Math.max(0.25, hold - 0.5)), { exact: true });
  note(sec, DRUMS, 0, 0.25, DR.crash2, vel);
  note(sec, DRUMS, 0, 0.25, DR.kick, vel);
}

/* ----- hand-tuned gestures ----- */

/** A theremin's wobble on `ch`: a slow vibrato in pitch bends across the whole intro, back to rest at its end. */
export function wobble(sec, ch, { depth = 1100, perBeat = 2 } = {}) {
  for (let t = 0; t < sec.beats - 1e-9; t += 1 / 16) bend(sec, ch, t, depth * Math.sin(2 * Math.PI * perBeat * t));
  bend(sec, ch, sec.beats, 0);
}

/** A trombone's droop on `ch`: the last note sags a semitone from `at` to the end. */
export function droop(sec, ch, at) {
  const steps = 12;
  for (let i = 0; i <= steps; i += 1) bend(sec, ch, at + ((sec.beats - at) * i) / steps, (-4096 * i) / steps);
  bend(sec, ch, sec.beats + 0.5, 0);
}

/** A slot machine's reels: sixteenth notes spinning through the chord on `ch` (10, a glockenspiel), then a bell's ding per effect on 7. */
export function slotMachine(sec, ch, dings) {
  const last = lastBarOf(sec);
  arp(sec, { ch, step: 0.25, pattern: [0, 3, 1, 4, 2, 5, 3, 6], center: 74, vel: 38, gate: 0.4, until: last });
  for (let i = 0; i < dings; i += 1) note(sec, 7, last + i * 0.5, 1.5, pitch(sec.k, 7 + 2 * i, 1), 70, { exact: true });
}

/** The League of Losers' tune, which each Loser plays in their own lane's colors and lets fall flat. */
export const LEAGUE_MOTIF = [[0, 0.5], [4, 0.5], [7, 1.5], [6, 0.5], [4, 0.5], [3, 0.5]];
export const LOSER_MELODY = [...LEAGUE_MOTIF, [2, 0.5], [1, 0.5], [0, 1], [-3, 2]];
export const LOSER_PROG = [["i", "VI"], ["iv", "i"]];

/** The motif from the fifth, as the menu theme states it and the Mythic themes did. */
export const THEME_MOTIF = MOTIF_CELL.map(([step, beats]) => [4 + step, beats]);
/** The motif an octave up from the fifth (degrees 7–10), where the airier themes' melodies sit. */
export const HIGH_MOTIF = MOTIF_CELL.map(([step, beats]) => [7 + step, beats]);

