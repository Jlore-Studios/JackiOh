// Every music track, as a score (SPEC §10.11 "Music", R631). gen-music.mjs renders each one.
//
// One motif runs through all of them: "Jack-i-Oh", a rising 5–6–8 that falls back by step (the
// main menu theme states it in full, MOTIF_THEME below, and every other track quotes its first bar,
// compose.mjs MOTIF_CELL). Four stations share the game's structure and differ in instruments,
// rhythm and harmony:
//
//   tavern  lute (nylon guitar), harp, flute, fiddle and hand percussion, warm folk-orchestral
//   edm     saw lead, square plucks, pads and synth bass over four on the floor, side-chained
//   lofi    electric piano, vibraphone and brushed drums, swung, low-passed, with tape wow and crackle
//   epic    string ostinatos, horns, choir and timpani, restrained until low health
//
// Each station has several in-game tracks (rotated across matches), a low-health variant (minor,
// faster, with a low pulse and busier percussion) and a match-start sting. A station's first track
// (and lofi-2) is its shared arrangement below; the rest are arrangements of their own from other
// corners of its genre, which the owner kept from auditions ("The stations' further in-game tracks"). The menu theme and the three result
// stings with their loops are shared; no card plays a theme (R822000).
// Every Legendary and Mythic card, tokens printed so included, has an intro of its own (R1352, at the
// end of the file): a few bars on the motif, derived from the card and hand-tuned where it matters.

import {
  DR, DRUMS, GM, KIT, MOTIF_CELL, RHYTHMS,
  alterOf, arp, arrange, at, bass, bend, cc, chord, chordAt, chordPitches, comp, createSong, drums, every, instrument, line, melody, note, pad, pulse, pump, roll, roots, section, sectionIn, swell, wobble as gate,
} from "./compose.mjs";
import { TONIC, key, pitch, rng, seedOf, voicing } from "./theory.mjs";

/* ------------------------------------------------------------------------------------------- *
 * The motif
 * ------------------------------------------------------------------------------------------- */

/** The JackiOh theme, eight bars of [degree, beats]: the question (bars 1–4) and its answer (5–8). */
export const MOTIF_THEME = [
  [4, 0.5], [5, 0.5], [7, 1.5], [6, 0.5], [5, 0.5], [4, 0.5],
  [2, 1], [1, 0.5], [0, 0.5], [1, 2],
  [4, 0.5], [5, 0.5], [7, 1.5], [8, 0.5], [9, 0.5], [8, 0.5],
  [7, 3], [null, 1],
  [5, 1], [4, 0.5], [2, 0.5], [4, 1.5], [5, 0.5],
  [7, 1], [5, 1], [4, 1], [3, 1],
  [4, 1], [1, 1], [2, 0.5], [3, 0.5], [4, 1],
  [2, 0.5], [1, 0.5], [0, 2], [null, 1],
];
/** The progression the theme is written over, one entry per bar. */
const THEME_CHORDS = ["I", ["vi", "V"], "I", ["IV", "I"], "vi", "IV", "V7", "I"];
/** The theme's first two bars, the fanfare every sting opens with. */
const FANFARE = MOTIF_THEME.slice(0, 10);

const TAVERN_PERC = [
  [0, DR.bongoLo, 70], [0.5, DR.shaker, 38], [1, DR.bongoHi, 52], [1.5, DR.shaker, 34],
  [2, DR.bongoLo, 62], [2.5, DR.shaker, 38], [2.75, DR.bongoHi, 40], [3, DR.bongoHi, 54], [3.5, DR.shaker, 34],
];
const TAVERN_TAMB = [[1, DR.tamb, 46], [3, DR.tamb, 46]];

/* ------------------------------------------------------------------------------------------- *
 * The main menu theme
 * ------------------------------------------------------------------------------------------- */

function menu() {
  const song = createSong({ id: "menu", bpm: 92, key: key("D", "major") });
  song.reverb = { room: 0.7, damp: 0.35, width: 0.9, level: 0.6 };
  instrument(song, 0, GM.flute, { volume: 96, pan: 70, reverb: 60 });
  instrument(song, 1, GM.oboe, { volume: 88, pan: 54, reverb: 55 });
  instrument(song, 2, GM.nylon, { volume: 92, pan: 44, reverb: 45 });
  instrument(song, 3, GM.harp, { volume: 86, pan: 86, reverb: 60 });
  instrument(song, 4, GM.acBass, { volume: 82, pan: 64, reverb: 30 });
  instrument(song, 5, GM.strings, { volume: 74, pan: 64, reverb: 70 });
  instrument(song, 6, GM.horn, { volume: 84, pan: 58, reverb: 65 });
  instrument(song, 7, GM.timpani, { volume: 80, pan: 64, reverb: 60 });
  instrument(song, 8, GM.cello, { volume: 86, pan: 50, reverb: 55 });
  instrument(song, 10, GM.dulcimer, { volume: 70, pan: 80, reverb: 55 });
  instrument(song, 11, GM.choir, { volume: 62, pan: 64, reverb: 75 });
  instrument(song, DRUMS, KIT.standard, { volume: 84, reverb: 35 });

  const intro = section(song, "intro", 4, ["I", "IV", "vi", ["IVsus2", "V"]]);
  arp(intro, { ch: 3, step: 0.5, pattern: [0, 1, 2, 3, 4, 5, 4, 3], center: 62, vel: 54 });
  pad(intro, { ch: 5, center: 62, vel: 40 });
  line(intro, { ch: 6, notes: [[null, 8], [4, 0.5], [5, 0.5], [7, 3], [4, 4]], octave: -1, vel: 62 });

  const lute = { ch: 2, step: 0.5, pattern: [0, 2, 3, 4, 3, 2, 1, 2], center: 55, vel: 52 };
  const folkBass = { ch: 4, pattern: [[0, "R", 1.4, 1], [1.5, "5", 0.5, 0.7], [2, "5", 1.4, 0.85], [3.5, "A", 0.5, 0.7]], vel: 78 };

  const a1 = section(song, "body", 8, THEME_CHORDS);
  line(a1, { ch: 0, notes: MOTIF_THEME, vel: 82 });
  arp(a1, lute);
  bass(a1, folkBass);
  drums(a1, { pattern: TAVERN_PERC, vel: 0.85 });
  pad(a1, { ch: 5, center: 60, vel: 34 });

  const a2 = section(song, "body", 8, THEME_CHORDS);
  line(a2, { ch: 1, notes: MOTIF_THEME, vel: 80 });
  melody(a2, { ch: 0, rhythms: RHYTHMS.epic, range: [7, 14], vel: 58, motifBars: [], start: 9, seed: 1 });
  arp(a2, lute);
  arp(a2, { ch: 3, step: 1, pattern: [0, 2, 4, 2], center: 67, vel: 44 });
  bass(a2, folkBass);
  drums(a2, { pattern: [...TAVERN_PERC, ...TAVERN_TAMB] });
  pad(a2, { ch: 5, center: 60, vel: 40 });

  const bProg = ["vi", "IV", "I", "V", "vi", "IV", "ii7", ["Vsus4", "V"]];
  const b1 = section(song, "body", 8, bProg);
  melody(b1, { ch: 6, rhythms: RHYTHMS.epic, range: [0, 8], octave: 0, vel: 76, motifBars: [0, 4], start: 4, seed: 2 });
  pad(b1, { ch: 5, center: 62, vel: 50 });
  bass(b1, { ch: 8, pattern: [[0, "R", 2, 1], [2, "5", 2, 0.85]], octave: -2, vel: 66 });
  arp(b1, { ch: 10, step: 0.5, pattern: [0, 1, 2, 3, 2, 1, 2, 3], center: 69, vel: 40 });
  roots(b1, { ch: 7, octave: -2, vel: 70, hits: [[0, 1, 1]] });
  drums(b1, { pattern: TAVERN_TAMB, vel: 0.9 });

  const a3 = section(song, "body", 8, THEME_CHORDS);
  line(a3, { ch: 0, notes: MOTIF_THEME, octave: 1, vel: 80 });
  line(a3, { ch: 1, notes: MOTIF_THEME, vel: 76 });
  pad(a3, { ch: 5, center: 62, vel: 54 });
  pad(a3, { ch: 11, center: 60, vel: 40 });
  pad(a3, { ch: 6, center: 57, vel: 48 });
  arp(a3, lute);
  bass(a3, folkBass);
  drums(a3, { pattern: [...TAVERN_PERC, ...TAVERN_TAMB] });
  roots(a3, { ch: 7, octave: -2, vel: 62, hits: [[0, 1, 1]] });

  const dProg = ["I", "iii", "IV", "I", "vi", "iii", "IV", ["IV", "V"]];
  const d1 = section(song, "body", 8, dProg);
  arp(d1, { ch: 3, step: 0.5, pattern: [0, 1, 2, 3, 4, 3, 2, 1], center: 62, vel: 50 });
  melody(d1, { ch: 8, rhythms: RHYTHMS.epic, range: [-3, 5], octave: 0, vel: 70, motifBars: [0], start: 0, seed: 3 });
  pad(d1, { ch: 5, center: 60, vel: 32 });

  const b2 = section(song, "body", 8, bProg);
  melody(b2, { ch: 6, rhythms: RHYTHMS.epic, range: [0, 8], vel: 80, motifBars: [0, 4], start: 4, seed: 2 });
  melody(b2, { ch: 0, rhythms: RHYTHMS.folk, range: [7, 14], vel: 56, motifBars: [], start: 11, seed: 4 });
  pad(b2, { ch: 5, center: 62, vel: 58 });
  pad(b2, { ch: 11, center: 62, vel: 44 });
  bass(b2, { ch: 8, pattern: [[0, "R", 2, 1], [2, "5", 2, 0.85]], octave: -2, vel: 70 });
  bass(b2, folkBass);
  arp(b2, lute);
  roots(b2, { ch: 7, octave: -2, vel: 72, hits: [[0, 1, 1], [2, 1, 0.6]] });
  drums(b2, { pattern: [...TAVERN_PERC, ...TAVERN_TAMB] });

  const a4 = section(song, "body", 8, THEME_CHORDS);
  line(a4, { ch: 0, notes: MOTIF_THEME, vel: 78 });
  arp(a4, lute);
  arp(a4, { ch: 3, step: 1, pattern: [0, 2, 4, 2], center: 67, vel: 40 });
  bass(a4, folkBass);
  drums(a4, { pattern: TAVERN_PERC, vel: 0.8 });
  pad(a4, { ch: 5, center: 60, vel: 34 });
  return { song };
}

/* ------------------------------------------------------------------------------------------- *
 * Tavern
 * ------------------------------------------------------------------------------------------- */

function tavern({ id, tonic, mode, bpm, A, B, lead, second, danger = false }) {
  const song = createSong({ id, bpm, key: key(tonic, mode) });
  song.reverb = { room: 0.55, damp: 0.45, width: 0.8, level: 0.5 };
  instrument(song, 0, lead, { volume: 94, pan: 72, reverb: 50 });
  instrument(song, 1, second, { volume: 86, pan: 52, reverb: 48 });
  instrument(song, 2, GM.nylon, { volume: 94, pan: 42, reverb: 40 });
  instrument(song, 3, GM.harp, { volume: 82, pan: 88, reverb: 55 });
  instrument(song, 4, GM.acBass, { volume: 82, pan: 64, reverb: 25 });
  instrument(song, 5, GM.strings, { volume: 70, pan: 64, reverb: 65 });
  instrument(song, 6, danger ? GM.cello : GM.accordion, { volume: danger ? 90 : 66, pan: 36, reverb: 40 });
  // The match builds' tense passages (below) swell on tremolo strings; the low-health build keeps its own.
  if (!danger) instrument(song, 7, GM.tremolo, { volume: 82, pan: 76, reverb: 60 });
  instrument(song, DRUMS, KIT.standard, { volume: 86, reverb: 30 });

  const lute = { ch: 2, step: danger ? 0.25 : 0.5, pattern: danger ? [0, 2, 3, 2] : [0, 2, 3, 4, 3, 2, 1, 2], center: 55, vel: danger ? 46 : 54 };
  const folkBass = { ch: 4, pattern: [[0, "R", 1.4, 1], [1.5, "5", 0.5, 0.7], [2, "5", 1.4, 0.85], [3.5, "A", 0.5, 0.7]], vel: 80 };
  // The in-game builds keep their folk modes and progressions but borrow the low-health build's
  // offbeat shakers and tom hits at a lower level, so the match tracks drive harder throughout.
  const perc = danger
    ? [...TAVERN_PERC, [0.25, DR.shaker, 30], [1.25, DR.shaker, 30], [2.25, DR.shaker, 30], [3.25, DR.shaker, 30], [0, DR.tomLo, 54], [2, DR.tomLo, 48], [3.5, DR.tomMid, 40]]
    : [...TAVERN_PERC, [0.25, DR.shaker, 28], [1.25, DR.shaker, 28], [2.25, DR.shaker, 28], [3.25, DR.shaker, 28], [0, DR.tomLo, 44], [2, DR.tomLo, 40]];
  const fill = [...perc, [3, DR.tomMid, 50], [3.5, DR.tomLo, 56]];

  const s1 = section(song, "body", 8, A);
  arp(s1, lute);
  bass(s1, folkBass);
  drums(s1, { pattern: perc, vel: 0.85 });
  melody(s1, { ch: 0, rhythms: RHYTHMS.folk, range: [3, 11], vel: 80, motifBars: [0, 4], start: 4, seed: 1 });
  if (danger) pulse(s1, { ch: 6, step: 0.5, octave: -2, vel: 58 });

  const s2 = section(song, "body", 8, A);
  arp(s2, lute);
  arp(s2, { ch: 3, step: 1, pattern: [0, 2, 4, 2], center: 67, vel: 42 });
  bass(s2, folkBass);
  drums(s2, { pattern: [...perc, ...TAVERN_TAMB], fill });
  melody(s2, { ch: 1, rhythms: RHYTHMS.folk, range: [2, 10], vel: 78, motifBars: [0], start: 4, seed: 2 });
  if (danger) pulse(s2, { ch: 6, step: 0.5, octave: -2, vel: 60 });
  else pad(s2, { ch: 6, center: 60, vel: 34, every: 2 });

  const s3 = section(song, "body", 8, B);
  pad(s3, { ch: 5, center: 62, vel: danger ? 54 : 46 });
  arp(s3, lute);
  bass(s3, folkBass);
  drums(s3, { pattern: [...TAVERN_TAMB, [0, DR.bongoLo, 60], [2, DR.bongoLo, 54]] });
  melody(s3, { ch: 0, rhythms: RHYTHMS.epic, range: [4, 12], vel: 76, motifBars: [0, 4], start: 7, seed: 3 });
  if (danger) pulse(s3, { ch: 6, step: 0.5, octave: -2, vel: 62 });

  const s4 = section(song, "body", 8, A);
  arp(s4, lute);
  arp(s4, { ch: 3, step: 0.5, pattern: [0, 1, 2, 3, 4, 3, 2, 1], center: 67, vel: 38 });
  bass(s4, folkBass);
  pad(s4, { ch: 5, center: 60, vel: 40 });
  drums(s4, { pattern: [...perc, ...TAVERN_TAMB], fill });
  melody(s4, { ch: 0, rhythms: RHYTHMS.folk, range: [3, 11], vel: 80, motifBars: [0, 4], start: 4, seed: 1 });
  melody(s4, { ch: 1, rhythms: RHYTHMS.epic, range: [-1, 6], vel: 58, motifBars: [], start: 2, seed: 4 });
  if (danger) pulse(s4, { ch: 6, step: 0.5, octave: -2, vel: 62 });

  const s5 = section(song, "body", 8, danger ? B : A);
  arp(s5, { ch: 3, step: 0.5, pattern: [0, 1, 2, 3, 4, 3, 2, 1], center: 62, vel: 50 });
  pad(s5, { ch: 5, center: 60, vel: 36 });
  melody(s5, { ch: 1, rhythms: RHYTHMS.epic, range: [0, 8], vel: 66, motifBars: [0], start: 2, seed: 5 });
  pulse(s5, { ch: 6, step: 0.5, octave: -2, vel: 56 });
  if (!danger) {
    // A moment of tension (the owner's audition, round 2): tremolo strings swell through the
    // breakdown and toms gather into the next section.
    pad(s5, { ch: 7, center: 57, vel: 54 });
    swell(s5, { ch: 7, lo: 36 });
    roll(s5, 7, { n: DR.tomLo, from: 2, step: 0.25, v0: 40, v1: 86 });
  }
  if (danger) {
    drums(s5, { pattern: [[0, DR.tomLo, 60], [2, DR.tomLo, 50], [3, DR.tomMid, 44], [3.5, DR.tomMid, 44]] });
  }

  const s6 = section(song, "body", 8, B);
  pad(s6, { ch: 5, center: 62, vel: 48 });
  arp(s6, lute);
  bass(s6, folkBass);
  drums(s6, { pattern: [...perc, ...TAVERN_TAMB], fill });
  melody(s6, { ch: 0, rhythms: RHYTHMS.epic, range: [4, 12], vel: 78, motifBars: [0, 4], start: 7, seed: 3 });
  melody(s6, { ch: 1, rhythms: RHYTHMS.folk, range: [0, 7], vel: 56, motifBars: [], start: 2, seed: 6 });
  if (danger) pulse(s6, { ch: 6, step: 0.5, octave: -2, vel: 60 });
  else pulse(s6, { ch: 6, step: 0.5, octave: -2, vel: 56 });

  // A reprise of the opening, varied, so the loop runs past two minutes (#51).
  const s7 = section(song, "body", 8, A);
  arp(s7, lute);
  arp(s7, { ch: 3, step: 1, pattern: [0, 2, 4, 2], center: 67, vel: 40 });
  bass(s7, folkBass);
  drums(s7, { pattern: perc, vel: 0.8 });
  melody(s7, { ch: 1, rhythms: RHYTHMS.folk, range: [3, 11], vel: 76, motifBars: [0, 4], start: 4, seed: 7 });
  if (danger) pulse(s7, { ch: 6, step: 0.5, octave: -2, vel: 58 });
  else pad(s7, { ch: 6, center: 60, vel: 30, every: 2 });

  if (!danger) {
    // The tense passage before the closing reprise (the owner's audition, round 2): the parallel
    // minor, tremolo strings swelling over a driving bass, toms gathering into a roll, and one
    // stopped hit that hands over to the reprise.
    const stop = 7 * 4 + 3;
    const t = sectionIn(song, "body", 8, ["i", "VI", "iv", "V+", "i", "VI", ["iv", "VII"], "V+"], key(tonic, "minor"));
    pad(t, { ch: 7, center: 57, vel: 66 });
    swell(t, { ch: 7, lo: 48 });
    cc(t, 7, stop + 0.5, 11, 0);
    cc(t, 7, t.beats - 0.01, 11, 127);
    arp(t, { ch: 2, step: 0.25, pattern: [0, 2, 3, 2], center: 55, vel: 50, until: stop });
    pulse(t, { ch: 4, step: 0.5, octave: -2, vel: 80, accent: [1, 0.75], until: stop });
    melody(t, { ch: 0, rhythms: RHYTHMS.epic, range: [2, 9], vel: 84, motifBars: [0, 4], start: 4, seed: 9 });
    drums(t, { pattern: [[0, DR.tomLo, 62], [1.5, DR.tomLo, 44], [2, DR.tomLo, 56], [3, DR.tomMid, 48], [3.5, DR.tomMid, 52], ...[0.5, 1.5, 2.5, 3.5].map((x) => [x, DR.shaker, 34])], skip: (bar) => bar >= 6 });
    roll(t, 6, { n: DR.tomLo, step: 0.5, v0: 50, v1: 80 });
    roll(t, 7, { n: DR.floorTom, to: 3, step: 0.25, v0: 70, v1: 110 });
    drums(t, { pattern: [[3, DR.crash, 90], [3, DR.kick, 104]], skip: (bar) => bar !== 7 });
    comp(t, { ch: 5, hits: [[3, 1, 1]], center: 60, vel: 92, from: stop, until: stop + 1 });
    comp(t, { ch: 2, hits: [[3, 1, 1]], center: 55, vel: 84, from: stop, until: stop + 1 });

    // The faster in-game tempo shortens the loop, so the match builds reprise the opening once
    // more instead of ending on s7.
    const s8 = section(song, "body", 8, A);
    arp(s8, lute);
    arp(s8, { ch: 3, step: 0.5, pattern: [0, 1, 2, 3, 4, 3, 2, 1], center: 67, vel: 42 });
    bass(s8, folkBass);
    drums(s8, { pattern: [...perc, ...TAVERN_TAMB], fill });
    melody(s8, { ch: 0, rhythms: RHYTHMS.folk, range: [4, 12], vel: 80, motifBars: [0, 4], start: 7, seed: 8 });
    pulse(s8, { ch: 6, step: 0.5, octave: -2, vel: 56 });
  }
  return { song };
}

/* ------------------------------------------------------------------------------------------- *
 * EDM
 * ------------------------------------------------------------------------------------------- */

const FOUR_FLOOR = [[0, DR.kick, 92], [1, DR.kick, 88], [2, DR.kick, 92], [3, DR.kick, 88]];
const EDM_HATS = [[0.5, DR.hat, 56], [1.5, DR.hat, 52], [2.5, DR.hat, 56], [3.5, DR.hat, 52]];
const EDM_CLAP = [[1, DR.clap, 70], [3, DR.clap, 70]];
const EDM_BUSY_HATS = [0, 0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.25, 2.5, 2.75, 3, 3.25, 3.5, 3.75].map((t) => [t, t % 0.5 === 0 ? DR.hat : DR.pedal, t % 1 === 0.5 ? 58 : 38]);

function edm({ id, tonic, mode, bpm, A, B, danger = false }) {
  const song = createSong({ id, bpm, key: key(tonic, mode), humanize: 0.004 });
  song.reverb = { room: 0.5, damp: 0.5, width: 1, level: 0.45 };
  instrument(song, 0, GM.saw, { volume: 72, pan: 64, reverb: 50 });
  instrument(song, 1, GM.square, { volume: 66, pan: 80, reverb: 45 });
  instrument(song, 2, danger ? GM.polysynth : GM.warmPad, { volume: 80, pan: 64, reverb: 60 });
  instrument(song, 3, GM.synthBass2, { volume: 74, pan: 64, reverb: 10 });
  instrument(song, 4, GM.haloPad, { volume: 62, pan: 48, reverb: 70 });
  instrument(song, 5, GM.voiceLead, { volume: 64, pan: 44, reverb: 55 });
  instrument(song, DRUMS, KIT.electronic, { volume: 80, reverb: 20 });

  const offbeatBass = { ch: 3, pattern: danger
    ? [0, 0.5, 1, 1.5, 2, 2.5, 3, 3.5].map((t) => [t, t % 1 === 0 ? "R" : "8", 0.4, t % 1 === 0 ? 0.8 : 1])
    : [[0.5, "R", 0.4, 1], [1.5, "R", 0.4, 0.9], [2.5, "R", 0.4, 1], [3.5, "8", 0.4, 0.9]], vel: 86, octave: -2 };
  const pluck = { ch: 1, step: 0.25, pattern: [0, 1, 2, 3, 2, 1, 2, 4], center: 67, vel: 54, accent: [1, 0.6, 0.8, 0.6], gate: 0.5 };
  const kicks = danger ? [...FOUR_FLOOR, [3.5, DR.kick, 70]] : FOUR_FLOOR;
  const hats = danger ? EDM_BUSY_HATS : EDM_HATS;
  const roll = [...FOUR_FLOOR, ...EDM_HATS, [2, DR.esnare, 50], [2.5, DR.esnare, 56], [3, DR.esnare, 62], [3.25, DR.esnare, 68], [3.5, DR.esnare, 74], [3.75, DR.esnare, 80]];

  const s1 = section(song, "body", 8, A);
  pad(s1, { ch: 2, center: 60, vel: 58 });
  bass(s1, offbeatBass);
  drums(s1, { pattern: [...kicks, ...hats] });
  arp(s1, { ...pluck, vel: 44 });
  pump(s1, { chs: [2, 3] });

  const s2 = section(song, "body", 8, A);
  pad(s2, { ch: 2, center: 60, vel: 58 });
  bass(s2, offbeatBass);
  arp(s2, pluck);
  drums(s2, { pattern: [...kicks, ...hats, ...EDM_CLAP], fill: roll });
  melody(s2, { ch: 0, rhythms: RHYTHMS.edm, range: [3, 11], vel: 74, motifBars: [0, 4], start: 4, seed: 1 });
  pump(s2, { chs: [2, 3] });

  const s3 = section(song, "body", 8, B);
  pad(s3, { ch: 4, center: 62, vel: 56 });
  pad(s3, { ch: 2, center: 60, vel: 44 });
  drums(s3, { pattern: danger ? [...hats, [0, DR.kick, 80], [2, DR.kick, 74]] : [...EDM_HATS, [0, DR.kick, 70]] });
  melody(s3, { ch: 5, rhythms: RHYTHMS.epic, range: [2, 9], vel: 68, motifBars: [0], start: 4, seed: 2 });
  arp(s3, { ...pluck, vel: 36, from: 16 });
  if (danger) pulse(s3, { ch: 3, step: 0.5, octave: -2, vel: 70 });

  const s4 = section(song, "body", 8, B);
  pad(s4, { ch: 2, center: 60, vel: 58 });
  pad(s4, { ch: 4, center: 64, vel: 44 });
  bass(s4, offbeatBass);
  arp(s4, pluck);
  drums(s4, { pattern: [...kicks, ...hats, ...EDM_CLAP], fill: roll });
  melody(s4, { ch: 0, rhythms: RHYTHMS.edm, range: [4, 12], vel: 74, motifBars: [0, 4], start: 7, seed: 3 });
  pump(s4, { chs: [2, 3, 4] });

  const s5 = section(song, "body", 8, A);
  pad(s5, { ch: 2, center: 60, vel: 60 });
  bass(s5, offbeatBass);
  arp(s5, { ...pluck, pattern: [0, 2, 4, 2, 1, 3, 5, 3] });
  drums(s5, { pattern: [...kicks, ...EDM_BUSY_HATS, ...EDM_CLAP, [0, DR.open, 40], [2, DR.open, 40]] });
  melody(s5, { ch: 0, rhythms: RHYTHMS.edm, range: [3, 11], vel: 76, motifBars: [0, 4], start: 4, seed: 1 });
  melody(s5, { ch: 5, rhythms: RHYTHMS.epic, range: [0, 7], vel: 54, motifBars: [], start: 2, seed: 4 });
  pump(s5, { chs: [2, 3] });

  // s6 doubles the kick: four on the floor plus an offbeat layer under the busy hats.
  const s6 = section(song, "body", 8, A);
  pad(s6, { ch: 4, center: 62, vel: 52 });
  bass(s6, { ...offbeatBass, vel: 70 });
  arp(s6, { ...pluck, vel: 48 });
  drums(s6, {
    pattern: danger
      ? [...EDM_HATS, [0, DR.kick, 84], [2, DR.kick, 80]]
      : [...FOUR_FLOOR, [0.5, DR.kick, 66], [1.5, DR.kick, 62], [2.5, DR.kick, 66], [3.5, DR.kick, 62], ...EDM_BUSY_HATS],
    fill: roll,
  });
  melody(s6, { ch: 5, rhythms: RHYTHMS.edm, range: [2, 9], vel: 62, motifBars: [0], start: 4, seed: 5 });
  pump(s6, { chs: [3, 4] });

  const s7 = section(song, "body", 8, B);
  pad(s7, { ch: 2, center: 60, vel: 58 });
  bass(s7, offbeatBass);
  arp(s7, pluck);
  drums(s7, { pattern: [...kicks, ...hats, ...EDM_CLAP] });
  melody(s7, { ch: 0, rhythms: RHYTHMS.edm, range: [4, 12], vel: 72, motifBars: [0, 4], start: 7, seed: 3 });
  pump(s7, { chs: [2, 3] });

  // The faster tracks run their loop short of two minutes at seven sections, so every build takes
  // an eighth (#51): the low-health build always did, and the match builds now match it.
  const s8 = section(song, "body", 8, A);
  pad(s8, { ch: 2, center: 60, vel: 56 });
  bass(s8, offbeatBass);
  arp(s8, { ...pluck, pattern: [0, 2, 4, 2, 1, 3, 5, 3], vel: 50 });
  drums(s8, { pattern: [...kicks, ...hats, ...EDM_CLAP], fill: roll });
  melody(s8, { ch: 5, rhythms: RHYTHMS.edm, range: [2, 9], vel: 60, motifBars: [0, 4], start: 4, seed: 6 });
  pump(s8, { chs: [2, 3] });
  return { song };
}

/* ------------------------------------------------------------------------------------------- *
 * Lo-fi
 * ------------------------------------------------------------------------------------------- */

const LOFI_DRUMS = [
  [0, DR.kick, 74], [1, DR.stick, 50], [1.75, DR.kick, 52], [2.5, DR.kick, 62], [3, DR.stick, 52],
  [0, DR.hat, 36], [0.5, DR.hat, 28], [1, DR.hat, 34], [1.5, DR.hat, 26], [2, DR.hat, 36], [2.5, DR.hat, 28], [3, DR.hat, 34], [3.5, DR.hat, 30],
];

function lofi({ id, tonic, mode, bpm, A, B, danger = false }) {
  const song = createSong({ id, bpm, key: key(tonic, mode), swing: 0.09, humanize: 0.02 });
  song.reverb = { room: 0.45, damp: 0.6, width: 0.7, level: 0.4 };
  song.post.lofi = { lowpassHz: danger ? 3800 : 4200, drive: 1.6, wowPeriodS: 4.5, wowDepthS: 0.0011, crackle: 0.05, clicksPerS: 3, hiss: 0.02, seed: id.length * 977 };
  instrument(song, 0, GM.ep1, { volume: 92, pan: 58, reverb: 45 });
  instrument(song, 1, danger ? GM.mutedTrumpet : GM.vibes, { volume: 84, pan: 74, reverb: 50 });
  instrument(song, 2, GM.fingerBass, { volume: 84, pan: 64, reverb: 15 });
  instrument(song, 3, GM.warmPad, { volume: 60, pan: 64, reverb: 60 });
  instrument(song, 4, GM.cleanGuitar, { volume: 74, pan: 40, reverb: 50 });
  instrument(song, 5, GM.flute, { volume: 70, pan: 82, reverb: 55 });
  instrument(song, DRUMS, KIT.brush, { volume: 90, reverb: 25 });

  const keys = { ch: 0, hits: [[0, 1.4, 1], [1.5, 2.3, 0.8]], center: 62, vel: 58 };
  const walk = { ch: 2, pattern: [[0, "R", 1.4, 1], [1.5, "5", 0.4, 0.6], [2.5, "8", 0.9, 0.75], [3.5, "A", 0.4, 0.6]], vel: 78 };
  const beat = danger ? [...LOFI_DRUMS, [0.5, DR.kick, 46], [2, DR.tomLo, 34]] : LOFI_DRUMS;
  // The match builds double the brushed-drums density — offbeat hats, an extra kick and stick —
  // under a low pulse, so the swung groove drives instead of lounges.
  const drive = danger ? beat : [...LOFI_DRUMS,
    [0.25, DR.hat, 24], [0.75, DR.hat, 22], [1.25, DR.hat, 24], [1.75, DR.hat, 22],
    [2.25, DR.hat, 24], [2.75, DR.hat, 22], [3.25, DR.hat, 24], [3.75, DR.hat, 22],
    [1.5, DR.kick, 44], [3.5, DR.stick, 40]];
  const sparse = [[0, DR.kick, 50], [2.5, DR.kick, 40], [0, DR.hat, 24], [2, DR.hat, 24]];

  const s1 = section(song, "body", 8, A);
  comp(s1, keys);
  bass(s1, walk);
  drums(s1, { pattern: beat });
  if (danger) pulse(s1, { ch: 3, step: 1, octave: -1, vel: 46, gate: 0.9 });

  const s2 = section(song, "body", 8, A);
  comp(s2, keys);
  bass(s2, walk);
  drums(s2, { pattern: beat });
  melody(s2, { ch: 1, rhythms: RHYTHMS.lofi, range: [2, 10], vel: 70, motifBars: [0, 4], start: 4, seed: 1 });
  pad(s2, { ch: 3, center: 60, vel: 36 });

  const s3 = section(song, "body", 8, B);
  comp(s3, { ...keys, hits: [[0, 0.9, 1], [1.5, 0.4, 0.7], [2.5, 1.4, 0.8]] });
  bass(s3, walk);
  drums(s3, { pattern: beat });
  arp(s3, { ch: 4, step: 0.5, pattern: [0, 2, 1, 3, null, 2, null, 1], center: 64, vel: 46, gate: 0.7 });
  melody(s3, { ch: 5, rhythms: RHYTHMS.lofi, range: [4, 11], vel: 60, motifBars: [0], start: 7, seed: 2 });

  const s4 = section(song, "body", 8, A);
  comp(s4, keys);
  bass(s4, walk);
  drums(s4, { pattern: beat });
  pad(s4, { ch: 3, center: 60, vel: 40 });
  melody(s4, { ch: 1, rhythms: RHYTHMS.lofi, range: [2, 10], vel: 70, motifBars: [0, 4], start: 4, seed: 3 });
  if (danger) pulse(s4, { ch: 3, step: 1, octave: -1, vel: 46, gate: 0.9 });

  const s5 = section(song, "body", 4, A);
  comp(s5, { ...keys, hits: [[0, 3.8, 0.9]] });
  pad(s5, { ch: 3, center: 60, vel: 34 });
  drums(s5, { pattern: danger ? sparse : drive });
  if (!danger) pulse(s5, { ch: 3, step: 1, octave: -1, vel: 54, gate: 0.9 });

  const s6 = section(song, "body", 8, B);
  comp(s6, keys);
  bass(s6, walk);
  drums(s6, { pattern: danger ? beat : drive });
  melody(s6, { ch: 1, rhythms: RHYTHMS.lofi, range: [3, 11], vel: 66, motifBars: [0], start: 6, seed: 4 });
  arp(s6, { ch: 4, step: 0.5, pattern: [0, 2, 1, 3, null, 2, null, 1], center: 64, vel: 40, gate: 0.7 });
  if (danger) pulse(s6, { ch: 3, step: 1, octave: -1, vel: 46, gate: 0.9 });
  else pulse(s6, { ch: 3, step: 1, octave: -1, vel: 54, gate: 0.9 });

  if (!danger) {
    // The faster match tempo shortens the loop, so the match builds reprise the opening (#51).
    const s7 = section(song, "body", 8, A);
    comp(s7, keys);
    bass(s7, walk);
    drums(s7, { pattern: drive });
    pad(s7, { ch: 3, center: 60, vel: 38 });
    melody(s7, { ch: 1, rhythms: RHYTHMS.lofi, range: [3, 11], vel: 70, motifBars: [0, 4], start: 6, seed: 5 });
    pulse(s7, { ch: 3, step: 1, octave: -1, vel: 54, gate: 0.9 });
  }
  return { song };
}

/* ------------------------------------------------------------------------------------------- *
 * Epic orchestral
 * ------------------------------------------------------------------------------------------- */

function epic({ id, tonic, mode, bpm, A, B, danger = false }) {
  const song = createSong({ id, bpm, key: key(tonic, mode) });
  song.reverb = { room: 0.8, damp: 0.3, width: 1, level: 0.62 };
  instrument(song, 0, GM.strings, { volume: 82, pan: 56, reverb: 60 });
  instrument(song, 1, GM.strings2, { volume: 72, pan: 70, reverb: 75 });
  instrument(song, 2, GM.horn, { volume: 88, pan: 50, reverb: 70 });
  instrument(song, 3, GM.brass, { volume: 64, pan: 64, reverb: 70 });
  instrument(song, 4, GM.choir, { volume: 66, pan: 64, reverb: 80 });
  instrument(song, 5, GM.contrabass, { volume: 82, pan: 60, reverb: 50 });
  instrument(song, 6, GM.timpani, { volume: 86, pan: 64, reverb: 65 });
  instrument(song, 7, GM.harp, { volume: 80, pan: 90, reverb: 60 });
  instrument(song, 8, GM.flute, { volume: 80, pan: 76, reverb: 60 });
  instrument(song, DRUMS, KIT.orchestra, { volume: 76, reverb: 60 });

  const ostinato = danger
    ? { ch: 0, step: 0.25, pattern: [0, 0, 1, 0, 2, 0, 1, 0], center: 50, vel: 58, gate: 0.55, accent: [1, 0.7, 0.8, 0.7] }
    : { ch: 0, step: 0.5, pattern: [0, 1, 2, 1, 0, 2, 3, 2], center: 52, vel: 50, gate: 0.6 };
  const low = { ch: 5, pattern: [[0, "R", 1.9, 1], [2, "R", 1.9, 0.8]], vel: 72, octave: -2 };
  const timp = { ch: 6, octave: -2, vel: danger ? 76 : 60, hits: danger ? [[0, 0.5, 1], [0.5, 0.25, 0.6], [2, 0.5, 0.9], [3.5, 0.25, 0.7]] : [[0, 1, 1]] };

  const s1 = section(song, "body", 8, A);
  arp(s1, ostinato);
  bass(s1, low);
  arp(s1, { ch: 7, step: 0.5, pattern: [0, 1, 2, 3, 4, 3, 2, 1], center: 62, vel: 40 });
  melody(s1, { ch: 2, rhythms: RHYTHMS.epic, range: [0, 8], vel: 74, motifBars: [0, 4], start: 4, seed: 1 });
  if (danger) roots(s1, timp);

  const s2 = section(song, "body", 8, A);
  arp(s2, ostinato);
  bass(s2, low);
  pad(s2, { ch: 4, center: 62, vel: 46 });
  pad(s2, { ch: 1, center: 57, vel: 44 });
  melody(s2, { ch: 1, rhythms: RHYTHMS.epic, range: [4, 11], vel: 72, motifBars: [0], start: 7, seed: 2 });
  roots(s2, timp);

  const s3 = section(song, "body", 8, B);
  arp(s3, ostinato);
  bass(s3, low);
  comp(s3, { ch: 3, hits: [[0, 1.8, 1], [2, 1.8, 0.8]], center: 57, vel: danger ? 64 : 48 });
  pad(s3, { ch: 4, center: 62, vel: 50 });
  melody(s3, { ch: 2, rhythms: RHYTHMS.epic, range: [2, 9], vel: 78, motifBars: [0, 4], start: 4, seed: 3 });
  roots(s3, timp);
  drums(s3, { pattern: [[0, DR.kick2, 54]], skip: (bar) => bar % 4 !== 0 });

  const s4 = section(song, "body", 8, A);
  arp(s4, ostinato);
  bass(s4, low);
  pad(s4, { ch: 1, center: 57, vel: 50 });
  pad(s4, { ch: 4, center: 64, vel: 52 });
  melody(s4, { ch: 2, rhythms: RHYTHMS.epic, range: [0, 8], vel: 78, motifBars: [0, 4], start: 4, seed: 1 });
  melody(s4, { ch: 8, rhythms: RHYTHMS.folk, range: [7, 14], vel: 54, motifBars: [], start: 9, seed: 4 });
  roots(s4, timp);
  drums(s4, { pattern: [[0, DR.crash, 44]], skip: (bar) => bar !== 0 });

  const s5 = section(song, "body", 8, danger ? B : A);
  arp(s5, { ch: 7, step: 0.5, pattern: [0, 1, 2, 3, 4, 3, 2, 1], center: 62, vel: 48 });
  pad(s5, { ch: 4, center: 60, vel: 42 });
  pad(s5, { ch: 1, center: 55, vel: danger ? 34 : 42 });
  melody(s5, { ch: 8, rhythms: RHYTHMS.epic, range: [4, 11], vel: 66, motifBars: [0], start: 7, seed: 5 });
  if (danger) {
    arp(s5, ostinato);
    roots(s5, timp);
  } else {
    // Timpani under the match build too, and louder strings beside them.
    roots(s5, { ch: 6, octave: -2, vel: 66, hits: [[0, 1, 1]] });
  }

  const s6 = section(song, "body", 8, B);
  arp(s6, ostinato);
  bass(s6, low);
  comp(s6, { ch: 3, hits: [[0, 1.8, 1], [2, 1.8, 0.8]], center: 57, vel: danger ? 62 : 54 });
  pad(s6, { ch: 4, center: 62, vel: 54 });
  pad(s6, { ch: 1, center: 57, vel: danger ? 48 : 56 });
  melody(s6, { ch: 2, rhythms: RHYTHMS.epic, range: [2, 9], vel: 80, motifBars: [0, 4], start: 4, seed: 3 });
  roots(s6, danger ? timp : { ...timp, hits: [[0, 1, 1], [3, 0.5, 0.6], [3.5, 0.5, 0.7]] });

  if (!danger) {
    // The faster match tempo shortens the loop, so the match builds reprise the opening (#51).
    const s7 = section(song, "body", 8, A);
    arp(s7, ostinato);
    bass(s7, low);
    pad(s7, { ch: 4, center: 64, vel: 52 });
    pad(s7, { ch: 1, center: 57, vel: 56 });
    melody(s7, { ch: 2, rhythms: RHYTHMS.epic, range: [0, 8], vel: 78, motifBars: [0, 4], start: 4, seed: 6 });
    roots(s7, { ch: 6, octave: -2, vel: 66, hits: [[0, 1, 1], [3, 0.5, 0.6], [3.5, 0.5, 0.7]] });
    drums(s7, { pattern: [[0, DR.crash, 44]], skip: (bar) => bar !== 0 });
  }
  return { song };
}

/* ------------------------------------------------------------------------------------------- *
 * Stings: a match start per station, and the results
 * ------------------------------------------------------------------------------------------- */

/** The fanfare (the theme's first two bars) over I | vi V, closing on a held tonic chord. */
function matchStart(station) {
  const plans = {
    tavern: { tonic: "D", mode: "major", bpm: 96, lead: GM.flute, chord: GM.nylon, low: GM.acBass, kit: KIT.standard },
    edm: { tonic: "A", mode: "minor", bpm: 112, lead: GM.saw, chord: GM.warmPad, low: GM.synthBass2, kit: KIT.electronic },
    lofi: { tonic: "F", mode: "major", bpm: 82, lead: GM.vibes, chord: GM.ep1, low: GM.fingerBass, kit: KIT.brush },
    epic: { tonic: "D", mode: "minor", bpm: 88, lead: GM.horn, chord: GM.strings, low: GM.contrabass, kit: KIT.orchestra },
  };
  const p = plans[station];
  const song = createSong({ id: `${station}-start`, bpm: p.bpm, key: key(p.tonic, p.mode), swing: station === "lofi" ? 0.09 : 0 });
  song.reverb = { room: 0.7, damp: 0.4, width: 0.9, level: 0.6 };
  if (station === "lofi") song.post.lofi = { lowpassHz: 4200, drive: 1.6, wowPeriodS: 4.5, wowDepthS: 0.0011, crackle: 0.05, clicksPerS: 3, hiss: 0.02, seed: 4021 };
  instrument(song, 0, p.lead, { volume: 96, reverb: 60 });
  instrument(song, 1, p.chord, { volume: 86, reverb: 60 });
  instrument(song, 2, p.low, { volume: 92, reverb: 30 });
  instrument(song, 3, GM.timpani, { volume: 80, reverb: 60 });
  instrument(song, DRUMS, p.kit, { volume: 84, reverb: 40 });
  const s = section(song, "intro", 3, p.mode === "minor" ? ["i", ["VI", "v"], "i"] : ["I", ["vi", "V"], "I"]);
  line(s, { ch: 0, notes: [...FANFARE, [0, 4]], vel: 88 });
  comp(s, { ch: 1, hits: [[0, 1.9, 1]], center: 60, vel: 62 });
  bass(s, { ch: 2, pattern: [[0, "R", 1.9, 1]], vel: 80 });
  if (station === "edm") drums(s, { pattern: [...FOUR_FLOOR, ...EDM_HATS] });
  else if (station === "lofi") drums(s, { pattern: LOFI_DRUMS });
  else roots(s, { ch: 3, octave: -2, vel: 74, hits: [[0, 1, 1]] });
  return { song };
}

function victory() {
  const song = createSong({ id: "victory", bpm: 100, key: key("D", "major") });
  song.reverb = { room: 0.75, damp: 0.35, width: 1, level: 0.6 };
  instrument(song, 0, GM.trumpet, { volume: 90, reverb: 60 });
  instrument(song, 1, GM.brass, { volume: 78, reverb: 65 });
  instrument(song, 2, GM.strings, { volume: 82, reverb: 70 });
  instrument(song, 3, GM.timpani, { volume: 88, reverb: 60 });
  instrument(song, 4, GM.harp, { volume: 82, pan: 88, reverb: 60 });
  instrument(song, 5, GM.flute, { volume: 86, pan: 70, reverb: 60 });
  instrument(song, 6, GM.contrabass, { volume: 84, reverb: 50 });
  instrument(song, DRUMS, KIT.orchestra, { volume: 80, reverb: 60 });
  const sting = section(song, "intro", 3, ["I", ["IV", "V"], "I"]);
  line(sting, { ch: 0, notes: [[4, 0.5], [5, 0.5], [7, 1.5], [6, 0.5], [5, 0.5], [4, 0.5], [5, 1], [6, 1], [7, 4]], vel: 92 });
  comp(sting, { ch: 1, hits: [[0, 0.9, 1], [1, 0.9, 0.8], [2, 1.9, 0.9]], center: 57, vel: 70 });
  pad(sting, { ch: 2, center: 62, vel: 64 });
  roots(sting, { ch: 3, octave: -2, vel: 84, hits: [[0, 0.5, 1], [3, 0.25, 0.6], [3.5, 0.25, 0.8]] });
  drums(sting, { pattern: [[0, DR.crash, 70]], skip: (bar) => bar !== 2 });
  const loop = section(song, "body", 8, ["I", "IV", "vi", "V", "vi", "IV", "V7", "I"]);
  arp(loop, { ch: 4, step: 0.5, pattern: [0, 1, 2, 3, 4, 3, 2, 1], center: 62, vel: 46 });
  pad(loop, { ch: 2, center: 60, vel: 40 });
  line(loop, { ch: 5, notes: MOTIF_THEME.slice(18), vel: 66, at: 16 });
  bass(loop, { ch: 6, pattern: [[0, "R", 3.8, 1]], vel: 60 });
  return { song };
}

function defeat() {
  const song = createSong({ id: "defeat", bpm: 72, key: key("D", "minor") });
  song.reverb = { room: 0.8, damp: 0.4, width: 1, level: 0.62 };
  instrument(song, 0, GM.cello, { volume: 92, reverb: 65 });
  instrument(song, 1, GM.strings, { volume: 78, reverb: 75 });
  instrument(song, 2, GM.harp, { volume: 80, pan: 84, reverb: 65 });
  instrument(song, 3, GM.timpani, { volume: 82, reverb: 65 });
  instrument(song, 4, GM.oboe, { volume: 82, pan: 56, reverb: 60 });
  instrument(song, 5, GM.contrabass, { volume: 84, reverb: 50 });
  const sting = section(song, "intro", 3, ["i", ["iv", "V+"], "i"]);
  line(sting, { ch: 4, notes: [[4, 0.75], [5, 0.75], [7, 2.5], [6, 1], [5, 1], [4, 1], [3, 1], [0, 4]], vel: 82 });
  pad(sting, { ch: 1, center: 57, vel: 56 });
  roots(sting, { ch: 3, octave: -2, vel: 78, hits: [[0, 1, 1]] });
  bass(sting, { ch: 5, pattern: [[0, "R", 1.9, 1]], vel: 70 });
  const loop = section(song, "body", 8, ["i", "VI", "iv", "V+", "i", "VI", ["iv", "V+"], "i"]);
  arp(loop, { ch: 2, step: 0.5, pattern: [0, 1, 2, 3, 2, 1, 2, 1], center: 60, vel: 42 });
  pad(loop, { ch: 1, center: 57, vel: 36 });
  melody(loop, { ch: 0, rhythms: RHYTHMS.epic, range: [-3, 5], vel: 64, motifBars: [0, 4], start: 0, seed: 1 });
  return { song };
}

function draw() {
  const song = createSong({ id: "draw", bpm: 84, key: key("G", "mixolydian") });
  song.reverb = { room: 0.75, damp: 0.4, width: 1, level: 0.6 };
  instrument(song, 0, GM.musicBox, { volume: 84, pan: 70, reverb: 70 });
  instrument(song, 1, GM.strings, { volume: 74, reverb: 75 });
  instrument(song, 2, GM.harp, { volume: 80, pan: 40, reverb: 65 });
  instrument(song, 3, GM.clarinet, { volume: 82, pan: 56, reverb: 60 });
  instrument(song, 4, GM.acBass, { volume: 80, reverb: 30 });
  const sting = section(song, "intro", 3, ["I", ["IVsus2", "vii"], "IVsus2"]);
  line(sting, { ch: 3, notes: [[4, 0.5], [5, 0.5], [7, 1.5], [6, 0.5], [5, 0.5], [4, 0.5], [3, 2], [3, 4]], vel: 80 });
  pad(sting, { ch: 1, center: 60, vel: 52 });
  const loop = section(song, "body", 8, ["Isus2", "IVsus2", "vii", "IVsus2", "Isus2", "v", "IVsus2", ["vii", "Isus4"]]);
  arp(loop, { ch: 2, step: 0.5, pattern: [0, 2, 1, 3, 2, 4, 3, 1], center: 62, vel: 42 });
  pad(loop, { ch: 1, center: 60, vel: 34 });
  melody(loop, { ch: 0, rhythms: RHYTHMS.lofi, range: [4, 12], vel: 58, motifBars: [0], start: 7, seed: 1, cadence: false });
  bass(loop, { ch: 4, pattern: [[0, "R", 3.8, 1]], vel: 58 });
  return { song };
}

/* ------------------------------------------------------------------------------------------- *
 * Card intros (R1352; docs/meditative-set.md M8, MN04)
 *
 * Every Legendary and Mythic card, and every token printed Legendary or Mythic, opens its play with a
 * few bars of its own, after Hearthstone's legendary music: src/audio/music-cards.json's `intro`
 * names each card's track, and the client plays it once over the board's music (R1350, R1351).
 *
 * An intro is derived from its card, so that no two sound alike:
 *   - its id seeds every choice the card does not make for itself: the key, the tempo, the meter,
 *     the motif's variant and the answer it gets, the progression, and a family's alternates;
 *   - its family picks the instruments, the accompaniment and the modes it may take: its station
 *     where music-cards.json gives one, else the first of its tags the card art reads (its tribe),
 *     then the tags the art has no family for (Jlockeed, Acclaimed), else its type;
 *   - its set lends a glint of its own into the cadence (Core a harp, Classic a dulcimer, Classic+ a
 *     celesta, Meditative a kalimba, Meditative+ a music box, Stinkyscape a crystal, Training Grounds
 *     a xylophone, Stinkyscape+ a glockenspiel, the Infinite Assault a digital bell, Felinors vs
 *     Humans a vibraphone), and a Mythic
 *     adds a prismatic shimmer over a soft choir.
 * The melody is the JackiOh motif (MOTIF_CELL's contour, varied) and an answer that cadences on the
 * tonic: two bars of 4/4 or three of 3/4, whose music runs INTRO_SPAN_S.
 *
 * R2722000 makes each a fanfare around that melody, in this order:
 *   - a riser into the first downbeat: a timpani roll and a cymbal roll swelling on the dominant, and
 *     tremolo strings swelling under them (INTRO_LEGENDARY_RISER_BEATS, a Mythic's INTRO_MYTHIC_RISER_S);
 *   - a Mythic's own motif (MYTHIC_MOTIF_CONTOURS, picked by its id), stated by the brass and the choir
 *     in octaves over timpani, a step higher each bar, for as many bars as hold it past every Legendary;
 *   - the melody under the full ensemble: brass doubling the tune, the choir and the tremolo strings
 *     holding the chords, a trombone doubling the bass, an orchestra hit and a crash on the downbeat;
 *   - an ending, the tonic struck by everything with a second crash, held to the next bar line, and a
 *     timpani roll-off, so the music still ends on a bar line;
 * then it rings out for INTRO_TAIL_S, the last INTRO_FADE_S of it faded (gen-music.mjs's `tail` and
 * `post.fadeOutS`). A Legendary's file runs at most INTRO_LEGENDARY_MAX_S, a Mythic's from
 * INTRO_MYTHIC_MIN_S to INTRO_MAX_S, so every Mythic's runs longer than every Legendary's.
 *
 * The Mythics are hand-tuned from the themes they had until R822000 retired them (each theme's key,
 * tempo and forces, and the motif as the theme quoted it), and so are the best-known Legendaries:
 * `tune` holds what a card sets for itself, and the derivation fills in the rest. A card's facts are
 * written down here as the catalog printed them when its intro was composed, so a later change to a
 * card's tags moves no rendered file without a new render.
 * ------------------------------------------------------------------------------------------- */

/**
 * R1352, R2722000: seconds of ring-out kept after an intro's last bar line, the last INTRO_FADE_S of
 * them faded (raised from 1 s and 0.6 s for the ending's held chord and its hall).
 */
const INTRO_TAIL_S = 1.2;
const INTRO_FADE_S = 0.8;
/**
 * R1352: how long an intro's melody runs, in seconds (MUSIC_INTRO_MIN_S in src/audio/constants.ts
 * holds every file's music to its low end at least).
 */
const INTRO_SPAN_S = [3, 5];
/** R2722000: a Legendary's riser, in beats: a pickup into the melody's first downbeat. */
const INTRO_LEGENDARY_RISER_BEATS = 1;
/** R2722000: about how long a Mythic's riser runs, in seconds, rounded to whole beats of its tempo. */
const INTRO_MYTHIC_RISER_S = 1.2;
/** R2722000: a Legendary's whole file, ring-out included, runs at most this (MUSIC_INTRO_LEGENDARY_MAX_S). */
const INTRO_LEGENDARY_MAX_S = 9;
/** R2722000: a Mythic's whole file runs at least this, so it outlasts every Legendary's, and at most INTRO_MAX_S. */
const INTRO_MYTHIC_MIN_S = 9.25;
/** R2722000: no intro's file runs longer than this (MUSIC_INTRO_MAX_S). */
const INTRO_MAX_S = 12;
/**
 * R2722000: the contours a Mythic's own motif takes, in degrees of the key from its chord's root:
 * wide leaps through the chord, the way a hero's theme climbs, each its own shape.
 */
const MYTHIC_MOTIF_CONTOURS = [
  [0, 4, 7, 9, 7],
  [0, -3, 4, 7, 11],
  [0, 7, 6, 4, 9],
  [0, 2, 4, 9, 7],
  [7, 4, 0, 4, 11],
];
/** R2722000: one bar's rhythm for a Mythic motif's five notes, by beats in the bar. */
const MYTHIC_MOTIF_RHYTHMS = {
  4: [[1, 0.5, 0.5, 1, 1], [0.75, 0.25, 1, 1, 1], [0.5, 0.5, 1, 0.5, 1.5], [1.5, 0.5, 0.5, 0.5, 1]],
  3: [[0.5, 0.5, 0.5, 0.5, 1], [1, 0.5, 0.5, 0.5, 0.5], [0.75, 0.25, 1, 0.5, 0.5]],
};
/** R2722000: the tutti's velocity, a Legendary's and a Mythic's. */
const INTRO_TUTTI_VEL = { legendary: 84, mythic: 104 };
/** R2722000: the channels the full ensemble adds, past the ones every intro already uses (0–8, 10). */
const TUTTI_CH = { brass: 11, choir: 12, tremolo: 13, hit: 14, trombone: 15 };
/** Where in INTRO_SPAN_S a derived intro's tempo lands, by its family's feel. */
const INTRO_FEELS = { slow: [4.2, 4.95], mid: [3.7, 4.6], fast: [3.2, 4.1] };
const INTRO_TONICS = Object.keys(TONIC);
const INTRO_SETS = ["Core", "Classic", "Classic+", "Meditative", "Meditative+", "Stinkyscape", "Training Grounds", "Stinkyscape+", "Infinite Assault", "Felinors vs Humans", "Stinkyscape++"];
/**
 * The set's glint into the cadence (a set not listed here takes Classic+'s). The Meditative set's is a
 * kalimba, a plucked run that rings like the set's East-Asian colors (compose.mjs's GM table names no
 * koto or shamisen); the Meditative+ set's is a music box, the kalimba's plucked comb wound up; the
 * Stinkyscape set's is a crystal, a glassy synth bell like a star's glint (R1883000); the Training
 * Grounds set's is a xylophone, wood struck like the yard's practice swords (R2202001); the
 * Stinkyscape+ set's is a glockenspiel, a bright steel chime over the Stinkyscape set's crystal (R3572000);
 * the single-player Infinite Assault set's is the synth "brightness", a glassy digital bell for the cards a
 * machine writes (R4596000); the Felinors vs Humans set's is a vibraphone, a cool struck bar that purrs on
 * its motor (R5222001); the Stinkyscape++ set's tubular bells (#5689).
 */
const INTRO_SET_GLINT = {
  Core: GM.harp, Classic: GM.dulcimer, "Classic+": GM.celesta, Meditative: GM.kalimba, "Meditative+": GM.musicBox, Stinkyscape: GM.crystal,
  "Training Grounds": GM.xylophone, "Stinkyscape+": GM.glock, "Infinite Assault": GM.brightness,
  "Felinors vs Humans": GM.vibes, "Stinkyscape++": GM.bells,
};

/**
 * The first tag that names a family wins, in the card art's order, then the tags it draws none for:
 * Jlockeed and Acclaimed, then the Stinkyscape set's (R1883000): its Drone Cores, its Weapons, #137's
 * War Doctrines and #4's Terminus. No shipped card's row below carries any of the four (Terminus came
 * to Core #100 and Classic #90 after their intros were written), so no shipped intro moves. The
 * Stinkyscape+ set's two follow them (R3572000): its Starships and its Mindustrial cards; no shipped
 * card's row carries either tag, so none moves, and a card with an earlier tag keeps that tag's family.
 */
const INTRO_TAG_FAMILIES = [
  ["Call to Chaos", "chaos"], ["AI", "ai"], ["CN", "cn"], ["KY", "ky"], ["Book", "book"], ["Felinor", "felinor"],
  ["Pancake", "pancake"], ["Fruit", "fruit"], ["Quickdraw", "quickdraw"], ["Human", "human"],
  ["Jlockeed", "jlockeed"], ["Acclaimed", "acclaimed"],
  ["Drone Core", "drone"], ["Weapon", "weapon"], ["War Doctrine", "doctrine"], ["Terminus", "terminus"],
  ["Starship", "starship"], ["Mindustrial", "mindustrial"],
];
const INTRO_TYPE_FAMILIES = { Unit: "unit", Spell: "spell", "Field Spell": "field-spell", Trap: "trap", "Field Trap": "field-trap" };

/**
 * Each family's forces: a lead (channel 0, the motif), a second (1, the harmony), a bass (2) and a
 * color (3), the accompaniment `style`, the modes it may take (the set picks among them first),
 * its `feel` (how fast), the MIDI note its melody centers on, and alternates the id picks among.
 */
const INTRO_PALETTES = {
  human: { lead: GM.horn, second: GM.strings, bass: GM.contrabass, color: GM.harp, style: "fanfare", modes: ["major", "mixolydian", "dorian"], feel: "mid", center: 64 },
  felinor: { lead: GM.pizz, second: GM.strings, bass: GM.pizz, color: GM.glock, style: "pizz", modes: ["dorian", "major", "harmonic"], feel: "fast", center: 69, alts: { color: [GM.glock, GM.clarinet] } },
  ky: { lead: GM.bells, second: GM.celesta, bass: GM.fretless, color: GM.vibes, style: "chime", modes: ["lydian", "major"], feel: "slow", center: 72, alts: { lead: [GM.bells, GM.vibes] } },
  cn: { lead: GM.dulcimer, second: GM.strings, bass: GM.acBass, color: GM.kalimba, style: "sparkle", modes: ["major", "dorian"], feel: "mid", center: 72 },
  book: { lead: GM.harpsichord, second: GM.pizz, bass: GM.bassoon, color: GM.celesta, style: "baroque", modes: ["harmonic", "dorian", "major"], feel: "mid", center: 69 },
  chaos: { lead: GM.calliope, second: GM.xylophone, bass: GM.tuba, color: GM.glock, style: "carnival", modes: ["harmonic", "mixolydian"], feel: "fast", center: 74 },
  ai: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", modes: ["minor", "dorian"], feel: "fast", center: 67 },
  pancake: {
    lead: GM.trumpet, second: GM.brass, bass: GM.tuba, color: GM.glock, style: "brass", modes: ["major", "lydian", "mixolydian"], feel: "mid", center: 70,
    alts: { second: [GM.brass, GM.horn, GM.trombone], color: [GM.glock, GM.xylophone, GM.bells] },
  },
  fruit: { lead: GM.marimba, second: GM.kalimba, bass: GM.acBass, color: GM.steel, style: "bounce", modes: ["major", "mixolydian"], feel: "fast", center: 69 },
  quickdraw: { lead: GM.whistle, second: GM.steel, bass: GM.acBass, color: GM.banjo, style: "gallop", modes: ["mixolydian", "dorian"], feel: "fast", center: 76 },
  jlockeed: { lead: GM.synthBrass, second: GM.strings, bass: GM.contrabass, color: GM.bells, style: "march", modes: ["minor", "dorian"], feel: "mid", center: 65 },
  acclaimed: { lead: GM.trumpet, second: GM.brass, bass: GM.contrabass, color: GM.orchHit, style: "boom", modes: ["minor", "harmonic"], feel: "mid", center: 67 },
  // R1883000, the Stinkyscape set's: a drone's saw over synth strings, a weapon's brass and orchestra
  // hits, a doctrine's march, and the end of everything on an organ under a choir.
  drone: { lead: GM.saw, second: GM.synthStrings, bass: GM.synthBass1, color: GM.crystal, style: "synth", modes: ["minor", "phrygian"], feel: "fast", center: 65 },
  weapon: { lead: GM.synthBrass, second: GM.brass, bass: GM.contrabass, color: GM.orchHit, style: "boom", modes: ["minor", "harmonic"], feel: "mid", center: 62 },
  doctrine: { lead: GM.trumpet, second: GM.horn, bass: GM.tuba, color: GM.bells, style: "march", modes: ["dorian", "minor"], feel: "mid", center: 64 },
  terminus: { lead: GM.organ, second: GM.choirPad, bass: GM.contrabass, color: GM.bells, style: "swell", modes: ["minor", "phrygian"], feel: "slow", center: 62 },
  // R3572000, the Stinkyscape+ set's: a starship's brass swelling over a halo pad, and the mindustrial
  // machines' square wave over a metal pad.
  starship: { lead: GM.synthBrass, second: GM.haloPad, bass: GM.synthBass2, color: GM.crystal, style: "swell", modes: ["lydian", "mixolydian"], feel: "slow", center: 67 },
  mindustrial: { lead: GM.square, second: GM.metalPad, bass: GM.synthBass1, color: GM.glock, style: "synth", modes: ["dorian", "minor"], feel: "fast", center: 64 },
  tavern: { lead: GM.fiddle, second: GM.nylon, bass: GM.acBass, color: GM.harp, style: "bounce", modes: ["major", "mixolydian"], feel: "fast", center: 72 },
  edm: { lead: GM.saw, second: GM.warmPad, bass: GM.synthBass2, color: GM.square, style: "synth", modes: ["minor"], feel: "fast", center: 67 },
  lofi: { lead: GM.vibes, second: GM.ep1, bass: GM.fingerBass, color: GM.cleanGuitar, style: "chime", modes: ["major", "dorian"], feel: "slow", center: 69 },
  epic: { lead: GM.horn, second: GM.strings, bass: GM.contrabass, color: GM.choir, style: "orchestral", modes: ["minor", "dorian"], feel: "mid", center: 62 },
  unit: { lead: GM.trumpet, second: GM.horn, bass: GM.contrabass, color: GM.harp, style: "fanfare", modes: ["major", "dorian", "minor"], feel: "mid", center: 68, alts: { lead: [GM.trumpet, GM.horn], second: [GM.horn, GM.strings] } },
  spell: { lead: GM.celesta, second: GM.strings, bass: GM.cello, color: GM.harp, style: "sparkle", modes: ["lydian", "major", "dorian"], feel: "mid", center: 76, alts: { lead: [GM.celesta, GM.glock, GM.flute] } },
  "field-spell": { lead: GM.flute, second: GM.choir, bass: GM.cello, color: GM.harp, style: "swell", modes: ["major", "lydian", "mixolydian"], feel: "slow", center: 74, alts: { lead: [GM.flute, GM.oboe, GM.clarinet] } },
  trap: { lead: GM.oboe, second: GM.tremolo, bass: GM.contrabass, color: GM.celesta, style: "dark", modes: ["harmonic", "phrygian", "minor"], feel: "slow", center: 67 },
  "field-trap": { lead: GM.englishHorn, second: GM.organ, bass: GM.contrabass, color: GM.celesta, style: "dark", modes: ["phrygian", "harmonic"], feel: "slow", center: 64 },
};

/** The motif's contour as MOTIF_CELL steps it (rise 0–1–3, fall back by step), and its variants. */
const INTRO_CONTOURS = [
  MOTIF_CELL.map(([step]) => step),
  [0, -1, -3, -2, -1, 0],
  [0, 2, 4, 3, 2, 0],
  [0, 1, 4, 3, 1, 0],
  [0, 1, 3, 4, 3, 2],
];
/** Rhythms for the motif's six notes: a bar of 4/4, or a bar of 3/4. */
const INTRO_CELLS = {
  4: [MOTIF_CELL.map(([, beats]) => beats), [0.75, 0.25, 1.5, 0.5, 0.5, 0.5], [0.5, 0.5, 1, 0.5, 0.5, 1], [0.25, 0.25, 2, 0.5, 0.5, 0.5]],
  3: [[0.5, 0.5, 1, 0.5, 0.25, 0.25], [0.25, 0.25, 1.5, 0.5, 0.25, 0.25], [0.5, 0.25, 0.25, 1, 0.5, 0.5]],
};
/** The answer, a closing bar that lands on the tonic (or its octave), in degrees of the key. */
const INTRO_ANSWERS = {
  4: [
    [[4, 0.5], [3, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
    [[2, 1], [1, 0.5], [-1, 0.5], [0, 2]],
    [[5, 0.5], [4, 0.5], [1, 1], [0, 2]],
    [[4, 1], [6, 0.5], [7, 2.5]],
    [[3, 0.5], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]],
    [[6, 0.5], [4, 0.5], [6, 1], [7, 2]],
  ],
  3: [
    [[1, 0.5], [-1, 0.5], [0, 2]],
    [[2, 1], [1, 0.5], [0, 1.5]],
    [[4, 0.5], [6, 0.5], [7, 2]],
  ],
};
/** Cadencing progressions, one entry per bar, by mode and meter. Harmonic minor's V is major already. */
const INTRO_PROGRESSIONS = {
  major: { 4: ["I", ["V", "I"]], alt4: [[["I", "IV"], ["V", "I"]], [["I", "vi"], ["IV", "I"]], [["vi", "IV"], ["V", "I"]]], 3: [["I", "IV", ["V", "I"]], ["I", "vi", ["V", "I"]], ["I", "V", "I"]] },
  minor: { 4: ["i", ["V+", "i"]], alt4: [[["i", "VI"], ["V+", "i"]], [["i", "iv"], ["V+", "i"]], [["VI", "iv"], ["V+", "i"]]], 3: [["i", "iv", ["V+", "i"]], ["i", "VI", ["V+", "i"]], ["i", "VII", "i"]] },
  harmonic: { 4: ["i", ["V", "i"]], alt4: [[["i", "iv"], ["V", "i"]], [["i", "VI"], ["V", "i"]], [["iv", "VI"], ["V", "i"]]], 3: [["i", "iv", ["V", "i"]], ["i", "V", "i"], ["i", "VI", ["V", "i"]]] },
  dorian: { 4: ["i", ["IV", "i"]], alt4: [[["i", "VII"], ["IV", "i"]], [["i", "III"], ["IV", "i"]]], 3: [["i", "IV", "i"], ["i", "VII", ["IV", "i"]]] },
  mixolydian: { 4: ["I", ["VII", "I"]], alt4: [[["I", "IV"], ["VII", "I"]], [["I", "v"], ["IV", "I"]]], 3: [["I", "VII", "I"], ["I", "IV", ["VII", "I"]]] },
  lydian: { 4: ["I", ["II", "I"]], alt4: [[["I", "V"], ["II", "I"]], [["I", "vi"], ["II", "I"]]], 3: [["I", "II", "I"], ["I", "vi", ["II", "I"]]] },
  phrygian: { 4: ["i", ["II", "i"]], alt4: [[["i", "vii"], ["II", "i"]], [["i", "iv"], ["II", "i"]]], 3: [["i", "II", "i"], ["i", "iv", ["II", "i"]]] },
};
/** The styles that may take a waltz's three bars of 3/4, and how often a derived intro does. */
const INTRO_WALTZ_STYLES = new Set(["pizz", "carnival", "sparkle", "swell", "baroque", "bounce", "chime"]);
const INTRO_WALTZ_CHANCE = 0.3;

const introTrack = (card) => `intro-${card}`;

function introFamily(card) {
  if (card.station !== undefined) return card.station;
  for (const [tag, family] of INTRO_TAG_FAMILIES) if (card.tags.includes(tag)) return family;
  return INTRO_TYPE_FAMILIES[card.type];
}

/** The motif's bar and its answer (two bars of 4/4), or the motif, its sequence a step up and a close (3/4). */
function introMelody(r, bpb) {
  const anchor = r.pick([4, 4, 0, 2]);
  const contour = r.pick(INTRO_CONTOURS);
  const cell = r.pick(INTRO_CELLS[bpb]);
  const motif = contour.map((step, i) => [anchor + step, cell[i]]);
  const answer = r.pick(INTRO_ANSWERS[bpb]);
  if (bpb === 4) return [...motif, ...answer];
  const lift = r.pick([1, 2, -1]);
  const again = r.pick(INTRO_CELLS[3]);
  return [...motif, ...contour.map((step, i) => [anchor + lift + step, again[i]]), ...answer];
}

/** The beats of the voices in a melody, which must fill its bars exactly. */
const beatsOf = (notes) => notes.reduce((sum, [, beats]) => sum + beats, 0);

/** Everything an intro is built from: the derivation, with the card's own `tune` laid over it. */
function introSpec(card) {
  const r = rng(seedOf(`intro:${card.card}`));
  const tune = card.tune ?? {};
  const family = introFamily(card);
  const base = INTRO_PALETTES[family];
  const palette = { ...base };
  for (const [part, options] of Object.entries(base.alts ?? {})) palette[part] = r.pick(options);
  Object.assign(palette, tune.palette ?? {});
  const tonic = tune.tonic ?? r.pick(INTRO_TONICS);
  const setAt = Math.max(0, INTRO_SETS.indexOf(card.set));
  const preferred = palette.modes[setAt % palette.modes.length];
  const mode = tune.mode ?? (r.chance(0.65) ? preferred : r.pick(palette.modes));
  // A card that sets its own tempo sets its meter with it (4/4 unless it says otherwise).
  const waltz = INTRO_WALTZ_STYLES.has(palette.style) && r.chance(INTRO_WALTZ_CHANCE) && tune.bpm === undefined;
  const bpb = tune.beatsPerBar ?? (waltz ? 3 : 4);
  const bars = tune.bars ?? (bpb === 3 ? 3 : 2);
  const [lo, hi] = INTRO_FEELS[palette.feel];
  const span = lo + r.next() * (hi - lo);
  const bpm = tune.bpm ?? Math.round((bars * bpb * 60) / span);
  const derived = bpb === 4 || bpb === 3 ? introMelody(r, bpb) : null;
  const melodyNotes = tune.melody ?? derived;
  const progs = INTRO_PROGRESSIONS[mode];
  const prog = tune.prog ?? (bpb === 3 ? r.pick(progs[3]) : r.chance(0.4) ? progs[4] : r.pick(progs.alt4));
  const spec = {
    card, family, palette, tonic, mode, bpm, bpb, bars, prog, melody: melodyNotes,
    mythic: card.rarity === "Mythic", glint: INTRO_SET_GLINT[card.set] ?? INTRO_SET_GLINT["Classic+"], extra: tune.extra ?? null,
  };
  const seconds = (bars * bpb * 60) / bpm;
  if (melodyNotes === null || Math.abs(beatsOf(melodyNotes) - bars * bpb) > 1e-9) throw new Error(`intro ${card.card}: its melody does not fill its ${bars} bars`);
  if (prog.length !== bars) throw new Error(`intro ${card.card}: its progression has ${prog.length} bars, not ${bars}`);
  if (seconds < INTRO_SPAN_S[0] - 1e-9 || seconds > INTRO_SPAN_S[1] + 1e-9) throw new Error(`intro ${card.card}: ${seconds.toFixed(2)} s is outside ${INTRO_SPAN_S.join("–")} s`);
  return spec;
}

/* ----- the intros' gestures ----- */

/** Where the last bar starts, in beats from the intro's top. */
const lastBarOf = (sec) => (sec.bars - 1) * sec.song.beatsPerBar;

/** The cadence's chords held through the last bar. */
function holdCadence(sec, ch, center, vel) {
  comp(sec, { ch, hits: [[0, sec.song.beatsPerBar, 1]], center, vel, from: lastBarOf(sec) });
}

/** A quick run up (or down) the chord sounding at `at`: a harp's glissando, a celesta's glint. */
function glintRun(sec, ch, at, { count = 6, step = 0.125, center = 72, vel = 52, down = false } = {}) {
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
function timpaniRoll(sec, ch, at, beats, vel = 70) {
  const land = Math.min(at + beats, sec.beats - 0.01);
  const c = chordAt(sec, land);
  const n = pitch(sec.k, c.root, -2, alterOf(c, c.root));
  for (let t = 0; t < beats - 1e-9; t += 0.125) note(sec, ch, at + t, 0.125, n, vel * (0.35 + (0.55 * t) / beats), { exact: true });
  if (at + beats < sec.beats - 1e-9) note(sec, ch, at + beats, 1.5, n, vel, { exact: true });
}

/** A drum part of one bar's pattern, bounded to the meter (a 4/4 pattern in a 3/4 bar loses its fourth beat). */
function introDrums(sec, pattern, opts = {}) {
  drums(sec, { pattern: pattern.filter(([t]) => t < sec.song.beatsPerBar - 1e-9), ...opts });
}

/** A drum part's `skip` that keeps only bar `n` (`drums` skips every bar it returns true for). */
const onlyBar = (n) => (bar) => bar !== n;
const onLastBar = (sec) => onlyBar(sec.bars - 1);
/** A drum part's `skip` that keeps every bar but the last, which the cadence holds. */
const beforeLastBar = (sec) => (bar) => bar === sec.bars - 1;

/**
 * The accompaniment under the lead, one per style: channel 1 the second, 2 the bass, 3 the color,
 * 4 timpani, and the drum kit each style names (`kit`). Every style ends on the cadence held.
 */
const INTRO_STYLES = {
  /** Brass stabs, timpani, a harp's sweep up into the first chord: a herald. */
  fanfare: {
    kit: KIT.orchestra,
    build(sec, s) {
      const last = lastBarOf(sec);
      comp(sec, { ch: 1, hits: [[0, 0.45, 1], [1.5, 0.4, 0.75], [2, 1.9, 0.9]], center: 58, vel: 60, until: last });
      holdCadence(sec, 1, 58, 62);
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1], [2, "5", 1.9, 0.85]], vel: 72 });
      timpaniRoll(sec, 4, 0, 0.75, 66);
      timpaniRoll(sec, 4, last - 0.5, 0.5, 74);
      glintRun(sec, 3, 0, { count: 7, center: s.palette.center - 10, vel: 48 });
      introDrums(sec, [[0, DR.crash, 62]], { skip: onLastBar(sec) });
    },
  },
  /** Pizzicato: plucked chords on the off-beats over a walking bass, a triangle at either end. */
  pizz: {
    kit: KIT.standard,
    build(sec, s) {
      const bpb = sec.song.beatsPerBar;
      const last = lastBarOf(sec);
      comp(sec, { ch: 1, hits: bpb === 3 ? [[1, 0.3, 0.8], [2, 0.3, 0.7]] : [[1, 0.3, 0.8], [3, 0.3, 0.7]], center: 62, vel: 50, until: last });
      holdCadence(sec, 1, 62, 46);
      bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [1, "5", 0.45, 0.8], [2, "8", 0.45, 0.85], [3, "5", 0.45, 0.8]], vel: 70 });
      glintRun(sec, 3, last, { count: 5, step: 0.25, center: s.palette.center + 4, vel: 44 });
      introDrums(sec, [[0, DR.triOpen, 46]], { skip: (bar) => bar !== 0 && bar !== sec.bars - 1 });
      introDrums(sec, [[0.5, DR.claves, 26], [1.5, DR.claves, 22], [2.5, DR.claves, 26], [3.5, DR.claves, 22]], { skip: onlyBar(0) });
    },
  },
  /** Chimes over a warm hold: slow broken chords on the second, the color holding the cadence. */
  chime: {
    kit: null,
    build(sec, s) {
      arp(sec, { ch: 1, step: 1, pattern: [0, 2, 1, 3], center: s.palette.center, vel: 44, gate: 1.6 });
      bass(sec, { ch: 2, pattern: [[0, "R", 2.9, 1]], vel: 60 });
      pad(sec, { ch: 7, center: 60, vel: 32 });
      holdCadence(sec, 3, s.palette.center - 5, 40);
    },
  },
  /** A baroque hall: sixteenth broken chords, a walking bass of eighths, a soft string hold. */
  baroque: {
    kit: null,
    build(sec, s) {
      const last = lastBarOf(sec);
      arp(sec, { ch: 1, step: 0.25, pattern: [0, 2, 1, 2, 0, 2, 1, 2, 3, 2, 1, 2, 0, 2, 1, 2], center: 62, vel: 46, until: last });
      holdCadence(sec, 1, 62, 46);
      bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [0.5, "5", 0.45, 0.75], [1, "8", 0.45, 0.85], [1.5, "5", 0.45, 0.75]], octave: -1, vel: 62 });
      pad(sec, { ch: 3, center: s.palette.center - 7, vel: 30 });
    },
  },
  /** The fairground: oom-pah under the lead, a snare roll into the last bar and a cymbal on it. */
  carnival: {
    kit: KIT.standard,
    build(sec, s) {
      const bpb = sec.song.beatsPerBar;
      const last = lastBarOf(sec);
      bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [2, "5", 0.45, 0.9]], vel: 76 });
      comp(sec, { ch: 1, hits: bpb === 3 ? [[1, 0.25, 0.9], [2, 0.25, 0.8]] : [[1, 0.25, 0.9], [3, 0.25, 0.8]], center: 64, vel: 52, until: last });
      holdCadence(sec, 1, 64, 50);
      glintRun(sec, 3, last - 0.75, { count: 6, center: s.palette.center, vel: 46 });
      for (let t = last - 1; t < last - 1e-9; t += 0.125) note(sec, DRUMS, t, 0.1, DR.snare, 30 + 40 * (t - last + 1), { exact: true });
      introDrums(sec, [[0, DR.crash, 66], [0, DR.kick, 70]], { skip: onLastBar(sec) });
    },
  },
  /** Synths: a pad, a sixteenth arpeggio, a pulsing bass, a kick on every beat. */
  synth: {
    kit: KIT.electronic,
    build(sec, s) {
      const last = lastBarOf(sec);
      pad(sec, { ch: 1, center: 60, vel: 44 });
      arp(sec, { ch: 3, step: 0.25, pattern: [0, 1, 2, 3, 2, 1, 2, 3], center: s.palette.center, vel: 38, gate: 0.5, until: last });
      pulse(sec, { ch: 2, step: 0.5, octave: -2, vel: 68, accent: [1, 0.7] });
      introDrums(sec, [[0, DR.kick, 84], [1, DR.kick, 78], [1, DR.clap, 56], [2, DR.kick, 84], [3, DR.kick, 78], [3, DR.clap, 56], [0.5, DR.hat, 40], [1.5, DR.hat, 36], [2.5, DR.hat, 40], [3.5, DR.hat, 36]], { skip: beforeLastBar(sec) });
      introDrums(sec, [[0, DR.kick, 88], [0, DR.open, 50]], { skip: onLastBar(sec) });
    },
  },
  /** Bright brass: punchy section stabs, a tuba, the color doubling the lead an octave up. */
  brass: {
    kit: KIT.orchestra,
    build(sec, s) {
      const last = lastBarOf(sec);
      comp(sec, { ch: 1, hits: [[0, 0.4, 1], [1, 0.25, 0.7], [1.5, 0.4, 0.85]], center: 62, vel: 60, until: last });
      holdCadence(sec, 1, 62, 64);
      bass(sec, { ch: 2, pattern: [[0, "R", 0.9, 1], [1, "5", 0.45, 0.8], [1.5, "5", 0.45, 0.8]], vel: 74 });
      line(sec, { ch: 3, notes: s.melody, octave: s.leadOctave + 1, vel: 44 });
      roots(sec, { ch: 4, octave: -2, vel: 66, hits: [[0, 0.5, 1]] });
      introDrums(sec, [[0, DR.crash, 60]], { skip: onLastBar(sec) });
    },
  },
  /** A bouncing groove: a plucked broken chord, a skipping bass, hand drums. */
  bounce: {
    kit: KIT.standard,
    build(sec, s) {
      const last = lastBarOf(sec);
      arp(sec, { ch: 1, step: 0.5, pattern: [0, 2, 1, 2, 3, 2, 1, 2], center: s.palette.center - 5, vel: 46, until: last });
      bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [1.5, "5", 0.45, 0.8], [2, "8", 0.45, 0.9], [3, "5", 0.45, 0.8]], vel: 70 });
      holdCadence(sec, 3, s.palette.center - 7, 42);
      introDrums(sec, [[0, DR.bongoLo, 62], [0.5, DR.bongoHi, 42], [1, DR.congaHi, 50], [1.5, DR.bongoHi, 40], [2, DR.bongoLo, 58], [2.5, DR.shaker, 34], [3, DR.congaHi, 48], [3.5, DR.bongoHi, 40]], { skip: beforeLastBar(sec) });
      introDrums(sec, [[0, DR.congaLo, 64], [0, DR.shaker, 36]], { skip: onLastBar(sec) });
    },
  },
  /** A gallop: strummed chords on the long-short beat, an alternating bass, woodblock hooves. */
  gallop: {
    kit: KIT.standard,
    build(sec, s) {
      const last = lastBarOf(sec);
      comp(sec, { ch: 1, hits: [[0, 0.2, 1], [0.75, 0.2, 0.6], [1, 0.2, 0.8], [2, 0.2, 0.9], [2.75, 0.2, 0.6], [3, 0.2, 0.8]], center: 60, vel: 50, until: last });
      holdCadence(sec, 1, 60, 46);
      bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [1, "5", 0.45, 0.8], [2, "R", 0.45, 0.9], [3, "5", 0.45, 0.8]], vel: 70 });
      arp(sec, { ch: 3, step: 0.125, pattern: [0, 1, 2, 3, 4, 5, 4, 3], center: s.palette.center - 8, vel: 40, from: last, until: last + 1 });
      introDrums(sec, [[0, DR.blockLo, 54], [0.75, DR.blockHi, 40], [1, DR.blockLo, 48], [2, DR.blockLo, 54], [2.75, DR.blockHi, 40], [3, DR.blockLo, 48]], { skip: beforeLastBar(sec) });
    },
  },
  /** A march: chords on every beat, a snare's ruff and tap, timpani on the strong beats, bells to close. */
  march: {
    kit: KIT.orchestra,
    build(sec, s) {
      const last = lastBarOf(sec);
      comp(sec, { ch: 1, hits: [[0, 0.4, 1], [1, 0.4, 0.7], [2, 0.4, 0.85], [3, 0.4, 0.7]], center: 58, vel: 56, until: last });
      holdCadence(sec, 1, 58, 58);
      bass(sec, { ch: 2, pattern: [[0, "R", 0.9, 1], [2, "5", 0.9, 0.85]], vel: 72 });
      roots(sec, { ch: 4, octave: -2, vel: 64, hits: [[0, 0.5, 1], [2, 0.5, 0.8]] });
      holdCadence(sec, 3, s.palette.center + 2, 40);
      introDrums(sec, [[0, DR.snare, 62], [0.75, DR.snare, 38], [1, DR.snare, 50], [2, DR.snare, 62], [2.75, DR.snare, 38], [3, DR.snare, 50], [3.5, DR.snare, 42]], { skip: beforeLastBar(sec) });
      introDrums(sec, [[0, DR.crash, 58]], { skip: onLastBar(sec) });
    },
  },
  /** A blast: an orchestra hit on each downbeat, low stabs, a tom fill into the cadence. */
  boom: {
    kit: KIT.power,
    build(sec, _s) {
      const last = lastBarOf(sec);
      const bpb = sec.song.beatsPerBar;
      for (let bar = 0; bar < sec.bars; bar += 1) {
        const c = chordAt(sec, bar * bpb);
        note(sec, 3, bar * bpb, 0.9, pitch(sec.k, c.root, -1, alterOf(c, c.root)), 80, { exact: true });
      }
      comp(sec, { ch: 1, hits: [[0, 0.5, 1], [1.5, 0.3, 0.7]], center: 55, vel: 62, until: last });
      holdCadence(sec, 1, 55, 64);
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1], [2, "R", 1.9, 0.9]], vel: 76 });
      timpaniRoll(sec, 4, last - 1, 1, 78);
      introDrums(sec, [[0, DR.kick, 96], [0, DR.crash, 74], [2.5, DR.tomHi, 70], [3, DR.tomMid, 76], [3.5, DR.floorTom, 84]], { skip: beforeLastBar(sec) });
      introDrums(sec, [[0, DR.kick, 100], [0, DR.crash2, 76]], { skip: onLastBar(sec) });
    },
  },
  /** The orchestra: a string ostinato, the choir held, timpani strokes and a roll into the cadence. */
  orchestral: {
    kit: KIT.orchestra,
    build(sec, _s) {
      const last = lastBarOf(sec);
      arp(sec, { ch: 1, step: 0.5, pattern: [0, 1, 2, 1, 0, 2, 3, 2], center: 52, vel: 52, gate: 0.6, until: last });
      holdCadence(sec, 1, 55, 58);
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1], [2, "R", 1.9, 0.8]], vel: 72 });
      pad(sec, { ch: 3, center: 62, vel: 44 });
      roots(sec, { ch: 4, octave: -2, vel: 62, hits: [[0, 1, 1]] });
      timpaniRoll(sec, 4, last - 1, 1, 74);
      introDrums(sec, [[0, DR.crash, 56]], { skip: onLastBar(sec) });
    },
  },
  /** A spell's sparkle: strings held under a harp or celesta's rippling chord, a finger cymbal to close. */
  sparkle: {
    kit: KIT.standard,
    build(sec, s) {
      const last = lastBarOf(sec);
      pad(sec, { ch: 1, center: 60, vel: 42 });
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1], [2, "5", 1.9, 0.8]], octave: -1, vel: 58 });
      arp(sec, { ch: 3, step: 0.5, pattern: [0, 1, 2, 3, 4, 3, 2, 1], center: s.palette.center - 12, vel: 42, until: last });
      glintRun(sec, 3, last, { count: 7, center: s.palette.center - 12, vel: 46 });
      introDrums(sec, [[0, DR.triOpen, 40]], { skip: onLastBar(sec) });
    },
  },
  /** A field opening out: a choir and strings swelling in (expression), the harp walking, a soft roll. */
  swell: {
    kit: null,
    build(sec, s) {
      pad(sec, { ch: 1, center: 62, vel: 46 });
      pad(sec, { ch: 7, center: 55, vel: 34 });
      for (let t = 0; t < sec.song.beatsPerBar; t += 0.25) {
        const v = 70 + (57 * t) / sec.song.beatsPerBar;
        cc(sec, 1, t, 11, v);
        cc(sec, 7, t, 11, v);
      }
      arp(sec, { ch: 3, step: 1, pattern: [0, 2, 4, 2], center: s.palette.center - 10, vel: 44 });
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1]], octave: -1, vel: 58 });
      timpaniRoll(sec, 4, lastBarOf(sec) - 1, 1, 56);
    },
  },
  /** A trap springing: tremolo strings, a low drone, a timpani stroke and a roll, a glint falling. */
  dark: {
    kit: KIT.orchestra,
    build(sec, s) {
      const last = lastBarOf(sec);
      pad(sec, { ch: 1, center: 57, vel: 52 });
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1]], vel: 70 });
      note(sec, 4, 0, 1.5, pitch(sec.k, 0, -2), 76, { exact: true });
      timpaniRoll(sec, 4, last - 0.75, 0.75, 70);
      glintRun(sec, 3, last, { count: 6, center: s.palette.center + 5, vel: 40, down: true });
      introDrums(sec, [[0, DR.kick2, 58]], { skip: onlyBar(0) });
    },
  },
  /** A chant: an organ held, the choir under the lead, a timpani stroke on every beat of the first bar. */
  chant: {
    kit: null,
    build(sec, _s) {
      pad(sec, { ch: 1, center: 57, vel: 46 });
      pad(sec, { ch: 3, center: 62, vel: 40 });
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1]], vel: 64 });
      for (let t = 0; t < sec.song.beatsPerBar; t += 1) note(sec, 4, t, 0.5, pitch(sec.k, 0, -2), t === 0 ? 78 : 60, { exact: true });
      timpaniRoll(sec, 4, lastBarOf(sec) - 0.5, 0.5, 68);
    },
  },
};

/* ----- R2722000: the fanfare around the melody ----- */

/**
 * A section of `beats` beats on one chord, appended to the intro the way `section` appends bars: a
 * riser before the first downbeat, or the ending after the cadence (neither need be a whole bar).
 */
function pickup(song, beats, token) {
  const part = song.parts.intro;
  const sec = { song, part, start: part.beats, bars: 1, beats, spans: [{ chord: chord(token), t: 0, beats, bar: 0 }], k: song.key, rng: song.rng };
  part.beats += beats;
  return sec;
}

/** The octave that centers `notes` (degrees of the key) on the MIDI note `center`. */
function octaveFor(k, notes, center) {
  const mean = notes.reduce((sum, [d]) => sum + pitch(k, d), 0) / notes.length;
  return Math.round((center - mean) / 12);
}

/** The downbeat the riser lands on: an orchestra hit on the chord, a timpani stroke, a crash and a bass drum. */
function downbeat(sec, vel) {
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
function introRiser(song, s, beats, vel) {
  const sec = pickup(song, beats, "V");
  pad(sec, { ch: TUTTI_CH.tremolo, center: 55, vel: vel * 0.7 });
  const steps = Math.max(4, Math.round(beats * 8));
  for (let i = 0; i <= steps; i += 1) cc(sec, TUTTI_CH.tremolo, (beats * i) / steps, 11, 40 + (87 * i) / steps);
  timpaniRoll(sec, 4, 0, beats, vel * 0.9);
  for (let t = 0; t < beats - 1e-9; t += 0.125) note(sec, DRUMS, t, 0.125, DR.crash2, 18 + ((vel - 18) * t) / beats, { exact: true });
}

/** How many bars of its own motif hold a Mythic's file to INTRO_MYTHIC_MIN_S at least: one or more. */
function mythicBars(s, riser, ending) {
  const spb = 60 / s.bpm;
  const fixed = riser + s.bars * s.bpb + ending;
  let n = 1;
  while ((fixed + n * s.bpb) * spb + INTRO_TAIL_S < INTRO_MYTHIC_MIN_S - 1e-9) n += 1;
  return n;
}

/**
 * A Mythic's own motif, picked by its id: one bar's contour and rhythm, stated by the brass and the
 * choir an octave apart over timpani, tremolo strings and the trombone, a step higher each bar.
 */
function mythicMotif(song, s, bars, vel) {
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
function introTutti(sec, s, vel) {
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
function introEnding(song, s, beats, vel) {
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

/**
 * An intro's score: the riser, a Mythic's own motif, the lead on the melody with its style's
 * accompaniment, the set's glint and a Mythic's shimmer under the full ensemble, and the ending.
 */
function cardIntro(card) {
  const s = introSpec(card);
  const style = INTRO_STYLES[s.palette.style];
  if (style === undefined) throw new Error(`intro ${card.card}: no style ${s.palette.style}`);
  const song = createSong({ id: introTrack(card.card), bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode) });
  song.reverb = s.mythic ? { room: 0.85, damp: 0.3, width: 1, level: 0.66 } : { room: 0.72, damp: 0.38, width: 1, level: 0.58 };
  song.post.fadeOutS = INTRO_FADE_S;
  song.post.loudnessOverFile = true;
  // The lead sits where its instrument sings: the melody's middle near the palette's center.
  s.leadOctave = octaveFor(song.key, s.melody, s.palette.center);
  instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 55 });
  instrument(song, 1, s.palette.second, { volume: 80, pan: 50, reverb: 60 });
  instrument(song, 2, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
  instrument(song, 3, s.palette.color, { volume: 76, pan: 84, reverb: 65 });
  instrument(song, 4, GM.timpani, { volume: 88, pan: 64, reverb: 60 });
  instrument(song, 6, s.glint, { volume: 66, pan: 30, reverb: 70 });
  instrument(song, 7, s.palette.extra ?? GM.warmPad, { volume: 74, pan: 76, reverb: 60 });
  instrument(song, 10, GM.glock, { volume: 62, pan: 92, reverb: 55 });
  if (s.mythic) {
    instrument(song, 5, GM.choir, { volume: 62, pan: 64, reverb: 85 });
    instrument(song, 8, GM.crystal, { volume: 70, pan: 96, reverb: 80 });
    instrument(song, TUTTI_CH.choir, GM.choir, { volume: 84, pan: 72, reverb: 80 });
  }
  instrument(song, TUTTI_CH.brass, GM.brass, { volume: 88, pan: 56, reverb: 60 });
  instrument(song, TUTTI_CH.tremolo, GM.tremolo, { volume: 78, pan: 44, reverb: 65 });
  instrument(song, TUTTI_CH.hit, GM.orchHit, { volume: 84, pan: 64, reverb: 55 });
  instrument(song, TUTTI_CH.trombone, GM.trombone, { volume: 84, pan: 70, reverb: 50 });
  // A style that names no kit still takes the orchestra's, for the riser's cymbal and the hits.
  instrument(song, DRUMS, style.kit ?? KIT.orchestra, { volume: 84, reverb: 45 });

  const vel = s.mythic ? INTRO_TUTTI_VEL.mythic : INTRO_TUTTI_VEL.legendary;
  const riser = s.mythic ? Math.max(1, Math.round((INTRO_MYTHIC_RISER_S * s.bpm) / 60)) : INTRO_LEGENDARY_RISER_BEATS;
  // The ending fills the bar the riser began, so the music still ends on a bar line.
  const ending = s.bpb - (riser % s.bpb) || s.bpb;
  introRiser(song, s, riser, vel);
  if (s.mythic) mythicMotif(song, s, mythicBars(s, riser, ending), vel);

  const sec = section(song, "intro", s.bars, s.prog);
  const last = lastBarOf(sec);
  line(sec, { ch: 0, notes: s.melody, octave: s.leadOctave, vel: 90 });
  style.build(sec, s);
  // The set's glint sweeps up into the cadence; a Mythic's prism rings out of it over a soft choir.
  glintRun(sec, 6, last - 0.625, { count: 5, center: 70, vel: 46 });
  if (s.mythic) {
    pad(sec, { ch: 5, center: 64, vel: 34 });
    glintRun(sec, 8, last, { count: 8, step: 0.25, center: 76, vel: 44 });
  }
  s.extra?.(sec, s);
  introTutti(sec, s, vel);
  introEnding(song, s, ending, vel);

  const seconds = (song.parts.intro.beats * 60) / s.bpm + INTRO_TAIL_S;
  if (!s.mythic && seconds > INTRO_LEGENDARY_MAX_S + 1e-9) throw new Error(`intro ${card.card}: ${seconds.toFixed(2)} s is over a Legendary's ${INTRO_LEGENDARY_MAX_S} s`);
  if (s.mythic && (seconds < INTRO_MYTHIC_MIN_S - 1e-9 || seconds > INTRO_MAX_S + 1e-9)) throw new Error(`intro ${card.card}: ${seconds.toFixed(2)} s is outside a Mythic's ${INTRO_MYTHIC_MIN_S}–${INTRO_MAX_S} s`);
  return { song, tail: INTRO_TAIL_S };
}

/* ----- hand-tuned gestures ----- */

/** A theremin's wobble on `ch`: a slow vibrato in pitch bends across the whole intro, back to rest at its end. */
function wobble(sec, ch, { depth = 1100, perBeat = 2 } = {}) {
  for (let t = 0; t < sec.beats - 1e-9; t += 1 / 16) bend(sec, ch, t, depth * Math.sin(2 * Math.PI * perBeat * t));
  bend(sec, ch, sec.beats, 0);
}

/** A trombone's droop on `ch`: the last note sags a semitone from `at` to the end. */
function droop(sec, ch, at) {
  const steps = 12;
  for (let i = 0; i <= steps; i += 1) bend(sec, ch, at + ((sec.beats - at) * i) / steps, (-4096 * i) / steps);
  bend(sec, ch, sec.beats + 0.5, 0);
}

/** A slot machine's reels: sixteenth notes spinning through the chord on `ch` (10, a glockenspiel), then a bell's ding per effect on 7. */
function slotMachine(sec, ch, dings) {
  const last = lastBarOf(sec);
  arp(sec, { ch, step: 0.25, pattern: [0, 3, 1, 4, 2, 5, 3, 6], center: 74, vel: 38, gate: 0.4, until: last });
  for (let i = 0; i < dings; i += 1) note(sec, 7, last + i * 0.5, 1.5, pitch(sec.k, 7 + 2 * i, 1), 70, { exact: true });
}

/** The League of Losers' tune, which each Loser plays in their own lane's colors and lets fall flat. */
const LEAGUE_MOTIF = [[0, 0.5], [4, 0.5], [7, 1.5], [6, 0.5], [4, 0.5], [3, 0.5]];
const LOSER_MELODY = [...LEAGUE_MOTIF, [2, 0.5], [1, 0.5], [0, 1], [-3, 2]];
const LOSER_PROG = [["i", "VI"], ["iv", "i"]];

/** The motif from the fifth, as the menu theme states it and the Mythic themes did. */
const THEME_MOTIF = MOTIF_CELL.map(([step, beats]) => [4 + step, beats]);
/** The motif an octave up from the fifth (degrees 7–10), where the airier themes' melodies sit. */
const HIGH_MOTIF = MOTIF_CELL.map(([step, beats]) => [7 + step, beats]);

/**
 * Every card intro, in catalog order: the card's id, name, set, type and tags as the catalog printed
 * them, its printed rarity, its station where music-cards.json gives one, and its `tune`.
 */
const INTRO_CARDS = [
  // ---- Core ----
  {
    card: "core-052", name: "Silly Silas", set: "Core", type: "Unit", tags: ["Human"], rarity: "Legendary",
    // A comic turn: bassoon over an oom-pah tuba, a trill and a pratfall to the low fifth before it lands.
    tune: {
      palette: { lead: GM.bassoon, second: GM.pizz, bass: GM.tuba, color: GM.xylophone, style: "carnival", center: 58 },
      tonic: "F", mode: "major", bpm: 126, prog: ["I", ["V", "I"]],
      melody: [...MOTIF_CELL, [4, 0.25], [3, 0.25], [4, 0.25], [3, 0.25], [2, 0.5], [-3, 0.5], [0, 2]],
    },
  },
  {
    card: "core-083", name: "Transmogulate", set: "Core", type: "Spell", tags: [], rarity: "Legendary",
    // Everything turns Legendary: a celesta in lydian, and brass taking the cadence as the change lands.
    tune: {
      palette: { lead: GM.celesta, color: GM.harp, extra: GM.brass },
      tonic: "Ab", mode: "lydian", bpm: 104,
      extra: (sec) => holdCadence(sec, 7, 60, 58),
    },
  },
  {
    card: "core-085", name: "Unlicensed Experimentation", set: "Core", type: "Trap", tags: [], rarity: "Legendary",
    // A lab after hours: a theremin's wobble over tremolo strings, in phrygian.
    tune: {
      palette: { lead: GM.whistle, center: 76 },
      tonic: "Gb", mode: "phrygian", bpm: 100,
      extra: (sec) => wobble(sec, 0),
    },
  },
  {
    card: "core-087", name: "Pocket Chaos", set: "Core", type: "Spell", tags: [], rarity: "Legendary",
    // A swap: the motif goes up on the xylophone and comes back upside down.
    tune: {
      palette: { lead: GM.xylophone, second: GM.calliope, bass: GM.tuba, color: GM.glock, style: "carnival", center: 76 },
      tonic: "B", mode: "harmonic", bpm: 138, prog: ["i", ["V", "i"]],
      melody: [...THEME_MOTIF, [3, 0.5], [1, 0.5], [2, 0.5], [-1, 0.5], [0, 2]],
    },
  },
  {
    card: "core-092", name: "Felinor Fiender", set: "Core", type: "Unit", tags: ["Human"], rarity: "Legendary",
    // A prowl in pizzicato, a clarinet stacked a third above it (Stack).
    tune: {
      palette: { lead: GM.pizz, second: GM.strings, bass: GM.pizz, color: GM.glock, style: "pizz", center: 67, extra: GM.clarinet },
      tonic: "D", mode: "dorian", bpm: 116, prog: ["i", ["IV", "i"]],
      melody: [...THEME_MOTIF, [3, 0.75], [2, 0.25], [1, 0.5], [-1, 0.5], [0, 2]],
      extra: (sec, s) => line(sec, { ch: 7, notes: s.melody.map(([d, b]) => [d + 2, b]), octave: s.leadOctave, vel: 58 }),
    },
  },
  {
    card: "core-093", name: "Combo-Index", set: "Core", type: "Field Spell", tags: [], rarity: "Legendary",
    // The grades climb from E to S: the motif, then a run up through the scale to the octave.
    tune: {
      palette: { lead: GM.vibes, color: GM.harp, center: 72 },
      tonic: "E", mode: "major", bpm: 112, prog: ["I", ["V", "I"]],
      melody: [...MOTIF_CELL, [1, 0.25], [2, 0.25], [3, 0.25], [4, 0.25], [5, 0.25], [6, 0.25], [7, 2.5]],
    },
  },
  {
    card: "core-095", name: "Call to Chaos (Core Edition)", set: "Core", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // The slot machine spins, and one bell rings for the one effect it rolls.
    tune: {
      palette: { extra: GM.bells },
      tonic: "C", mode: "mixolydian", bpm: 138,
      extra: (sec) => slotMachine(sec, 10, 1),
    },
  },
  {
    card: "core-096", name: "My Pawn", set: "Core", type: "Trap", tags: [], rarity: "Mythic",
    // Its theme's baroque hall: the motif on pizzicato, the harpsichord's sixteenths, a bassoon walking.
    tune: {
      palette: { lead: GM.pizz, second: GM.harpsichord, bass: GM.bassoon, color: GM.strings, style: "baroque", center: 69 },
      tonic: "E", mode: "harmonic", bpm: 104, prog: ["i", ["V", "i"]],
      melody: [...THEME_MOTIF, [3, 0.5], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]],
    },
  },
  {
    card: "core-097", name: "Zephrys", set: "Core", type: "Spell", tags: [], rarity: "Mythic",
    // Its theme's west wind: flute over string tremolo, the harp's glissando, the lydian fourth on top.
    tune: {
      palette: { lead: GM.flute, second: GM.tremolo, bass: GM.fretless, color: GM.harp, style: "swell", center: 79 },
      tonic: "F", mode: "lydian", bpm: 96, prog: ["I", ["ii", "I"]],
      melody: [...HIGH_MOTIF, [10, 0.5], [8, 0.5], [5, 0.5], [6, 0.5], [7, 2]],
      extra: (sec) => glintRun(sec, 3, 0, { count: 9, step: 0.125, center: 60, vel: 50 }),
    },
  },
  {
    card: "core-098", name: "Heroic Power", set: "Core", type: "Field Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // Its theme's fanfare: the timpani's crescendo roll, then the motif on the trumpet, closed on the tonic.
    tune: {
      palette: { lead: GM.trumpet, second: GM.horn, bass: GM.contrabass, color: GM.strings, style: "fanfare", center: 70, extra: GM.trombone },
      tonic: "C", mode: "major", bpm: 96, prog: ["I", ["V", "I"]],
      melody: [...THEME_MOTIF, [2, 1], [1, 0.5], [-1, 0.5], [0, 2]],
      extra: (sec) => {
        timpaniRoll(sec, 4, 0, 1, 78);
        bass(sec, { ch: 7, pattern: [[0, "R", 0.9, 1], [2, "5", 0.9, 0.8]], octave: -1, vel: 60 });
      },
    },
  },
  {
    card: "core-099", name: "Craft a Card", set: "Core", type: "Spell", tags: [], rarity: "Mythic",
    // Its theme's workshop: kalimba on the motif over marimba and woodblocks, climbing to the octave.
    tune: {
      palette: { lead: GM.kalimba, second: GM.marimba, bass: GM.pizz, color: GM.clarinet, style: "bounce", center: 76 },
      tonic: "G", mode: "major", bpm: 108, prog: ["I", ["V", "I"]],
      melody: [...HIGH_MOTIF, [8, 0.5], [9, 0.5], [11, 0.5], [13, 0.5], [14, 2]],
      extra: (sec) => introDrums(sec, [[0, DR.blockLo, 56], [1, DR.blockHi, 44], [1.5, DR.blockHi, 36], [2, DR.blockLo, 52], [3, DR.blockHi, 44], [3.5, DR.claves, 40]], { skip: beforeLastBar(sec) }),
    },
  },
  {
    card: "core-100", name: "Ceaseless Void", set: "Core", type: "Unit", tags: [], rarity: "Mythic",
    // Its theme's void: the motif stretched to twice its length on celesta stars, over choir and drone.
    tune: {
      palette: { lead: GM.celesta, second: GM.choir, bass: GM.contrabass, color: GM.metalPad, style: "chant", center: 79 },
      tonic: "C", mode: "phrygian", bpm: 112, prog: ["i", ["ii", "i"]],
      melody: [[0, 1], [1, 1], [3, 2.5], [2, 0.5], [1, 1], [0, 2]],
    },
  },
  // ---- Classic ----
  { card: "classic-004", name: "Palantir", set: "Classic", type: "Field Spell", tags: ["Jlockeed"], rarity: "Legendary" },
  { card: "classic-007", name: "InfiniScepter", set: "Classic", type: "Field Spell", tags: [], rarity: "Legendary" },
  {
    card: "classic-009", name: "Income Tax", set: "Classic", type: "Trap", tags: [], rarity: "Legendary",
    // The tax collector's march: a muted trumpet counting coins over a tuba.
    tune: {
      palette: { lead: GM.mutedTrumpet, second: GM.strings, bass: GM.tuba, color: GM.celesta, style: "march", center: 69 },
      tonic: "G", mode: "harmonic", bpm: 116, prog: ["i", ["V", "i"]],
      melody: [[4, 0.25], [4, 0.25], [5, 0.5], [7, 1.5], [6, 0.5], [5, 0.5], [4, 0.5], [3, 0.5], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]],
    },
  },
  { card: "classic-028", name: "Second Wind", set: "Classic", type: "Field Spell", tags: [], rarity: "Legendary" },
  {
    card: "classic-033", name: "Joro", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    // A spider on its web: harpsichord in harmonic minor, the answer creeping over the flat sixth.
    tune: {
      palette: { lead: GM.harpsichord, second: GM.pizz, bass: GM.cello, color: GM.celesta, style: "baroque", center: 67 },
      tonic: "Db", mode: "harmonic", bpm: 108, prog: ["i", ["V", "i"]],
      melody: [...MOTIF_CELL, [6, 0.5], [5, 0.5], [6, 0.5], [4, 0.5], [0, 2]],
    },
  },
  { card: "classic-044", name: "Back from the GY", set: "Classic", type: "Spell", tags: [], rarity: "Legendary" },
  {
    card: "classic-045", name: "Nature Titan", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    // Something huge waking: horns on the motif widened to a fifth and an octave, choir, timpani.
    tune: {
      palette: { lead: GM.horn, second: GM.strings, bass: GM.contrabass, color: GM.choir, style: "orchestral", center: 60 },
      tonic: "Eb", mode: "mixolydian", bpm: 96, prog: ["I", ["VII", "I"]],
      melody: [[0, 1], [4, 0.5], [7, 1.5], [6, 0.5], [4, 0.5], [6, 1], [3, 1], [0, 2]],
    },
  },
  {
    card: "classic-056", name: "Spell Tyrant", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    // A tyrant's entrance: trombone and organ in B-flat minor.
    tune: {
      palette: { lead: GM.trombone, second: GM.organ, bass: GM.contrabass, color: GM.celesta, style: "fanfare", center: 58 },
      tonic: "Bb", mode: "minor", bpm: 104,
    },
  },
  {
    card: "classic-080", name: "BOOM! Big Max", set: "Classic", type: "Unit", tags: ["Acclaimed"], rarity: "Legendary",
    tune: { tonic: "D", mode: "harmonic", bpm: 120 },
  },
  {
    card: "classic-085", name: "King Wagtoggle", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    // A royal herald: trumpet with a repeated-note pickup over strings, harpsichord and timpani.
    tune: {
      palette: { lead: GM.trumpet, second: GM.strings, bass: GM.contrabass, color: GM.harpsichord, style: "fanfare", center: 72 },
      tonic: "D", mode: "major", bpm: 112, prog: ["I", ["V", "I"]],
      melody: [[4, 0.25], [4, 0.25], [5, 0.5], [7, 1.5], [6, 0.5], [5, 0.5], [4, 0.5], [2, 0.5], [4, 0.5], [3, 0.5], [1, 0.5], [0, 2]],
    },
  },
  {
    card: "classic-090", name: "In Too Deep", set: "Classic", type: "Field Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // Its theme's deep water: the harp descending, vibes on the motif sinking back to the tonic.
    tune: {
      palette: { lead: GM.vibes, second: GM.haloPad, bass: GM.fretless, color: GM.harp, style: "swell", center: 74, extra: GM.atmosphere },
      tonic: "Eb", mode: "lydian", bpm: 100, prog: ["I", ["ii", "I"]],
      melody: [...HIGH_MOTIF, [5, 0.5], [4, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
      extra: (sec) => glintRun(sec, 3, 0, { count: 8, step: 0.25, center: 72, vel: 46, down: true }),
    },
  },
  // ---- Classic+ ----
  {
    card: "classicplus-012", name: "The Mother Pancake", set: "Classic+", type: "Unit", tags: ["Pancake"], rarity: "Legendary",
    // The whole griddle: bright brass, the motif opened to a fifth and an octave, a glockenspiel on top.
    tune: {
      palette: { second: GM.brass, color: GM.glock },
      tonic: "Bb", mode: "major", bpm: 108, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [4, 0.5], [7, 1.5], [6, 0.5], [5, 0.5], [4, 0.5], [8, 0.5], [6, 0.5], [4, 0.5], [6, 0.5], [7, 2]],
    },
  },
  { card: "classicplus-012-1", name: "Devour", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary", tune: { mode: "minor" } },
  { card: "classicplus-012-2", name: "Death Boil", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary", tune: { mode: "harmonic" } },
  { card: "classicplus-012-3", name: "Fluffy Grip", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary" },
  { card: "classicplus-012-4", name: "Powder Spray", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary" },
  { card: "classicplus-012-5", name: "Anti-Waffle Shell", set: "Classic+", type: "Field Spell", tags: ["Pancake", "Token"], rarity: "Legendary" },
  { card: "classicplus-012-6", name: "Frozen Wastes", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary", tune: { mode: "minor", palette: { color: GM.celesta } } },
  { card: "classicplus-012-7", name: "Legion of the Hungry", set: "Classic+", type: "Field Spell", tags: ["Pancake", "Token"], rarity: "Legendary", tune: { palette: { style: "march" } } },
  { card: "classicplus-012-8", name: "Frostspatula", set: "Classic+", type: "Field Spell", tags: ["Pancake", "Token"], rarity: "Legendary", tune: { palette: { color: GM.celesta } } },
  { card: "classicplus-013", name: "Mommy Barker", set: "Classic+", type: "Unit", tags: ["Human", "Pancake"], rarity: "Legendary" },
  {
    card: "classicplus-019", name: "League of Losers", set: "Classic+", type: "Spell", tags: [], rarity: "Legendary",
    // The match is starting: a synth-brass call to arms that its five Losers each go on to fumble.
    tune: {
      palette: { lead: GM.synthBrass, second: GM.strings, bass: GM.synthBass1, color: GM.bells, style: "orchestral", center: 64 },
      tonic: "A", mode: "minor", bpm: 104, prog: [["i", "VI"], ["V+", "i"]],
      melody: [...LEAGUE_MOTIF, [4, 0.5], [6, 0.5], [8, 1], [7, 2]],
    },
  },
  {
    card: "classicplus-019-1", name: "Top Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    // The top lane's tank: the League's call on a trombone that sags on its last note.
    tune: {
      palette: { lead: GM.trombone, second: GM.strings, bass: GM.tuba, color: GM.harp, style: "fanfare", center: 56 },
      tonic: "A", mode: "minor", bpm: 100, prog: LOSER_PROG, melody: LOSER_MELODY,
      extra: (sec) => droop(sec, 0, 6.5),
    },
  },
  {
    card: "classicplus-019-2", name: "Jungle Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: {
      palette: { lead: GM.panFlute, second: GM.marimba, bass: GM.acBass, color: GM.kalimba, style: "bounce", center: 74 },
      tonic: "A", mode: "dorian", bpm: 120, prog: LOSER_PROG, melody: LOSER_MELODY,
    },
  },
  {
    card: "classicplus-019-3", name: "Mid Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    // The mid lane's mage flips a coin: two bright tings over a synth that comes down on tails.
    tune: {
      palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 67, extra: GM.bells },
      tonic: "A", mode: "minor", bpm: 128, prog: LOSER_PROG, melody: LOSER_MELODY,
      extra: (sec) => {
        note(sec, 7, 0, 0.5, pitch(sec.k, 7, 1), 64, { exact: true });
        note(sec, 7, 0.5, 0.75, pitch(sec.k, 11, 1), 58, { exact: true });
      },
    },
  },
  {
    card: "classicplus-019-4", name: "Support Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: {
      palette: { lead: GM.flute, second: GM.choir, bass: GM.cello, color: GM.harp, style: "swell", center: 74 },
      tonic: "A", mode: "dorian", bpm: 100, prog: LOSER_PROG, melody: LOSER_MELODY,
    },
  },
  {
    card: "classicplus-019-5", name: "Bot Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: {
      palette: { lead: GM.saw, second: GM.square, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 69 },
      tonic: "A", mode: "minor", bpm: 140, prog: LOSER_PROG, melody: LOSER_MELODY,
    },
  },
  {
    card: "classicplus-027", name: "Zephrys Zealotism", set: "Classic+", type: "Spell", tags: [], rarity: "Mythic",
    // Its theme's chant: timpani on every beat, the motif on pan flute over organ and choir, in dorian.
    tune: {
      palette: { lead: GM.panFlute, second: GM.organ, bass: GM.contrabass, color: GM.choir, style: "chant", center: 74 },
      tonic: "D", mode: "dorian", bpm: 104, prog: ["i", ["IV", "i"]],
      melody: [...THEME_MOTIF, [5, 0.5], [3, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
    },
  },
  {
    card: "classicplus-029", name: "Portal to the Past", set: "Classic+", type: "Spell", tags: [], rarity: "Mythic",
    // Its theme's music box: the motif, then the motif turned back on itself, a viola rising against it.
    tune: {
      palette: { lead: GM.musicBox, second: GM.strings, bass: GM.cello, color: GM.glock, style: "sparkle", center: 79, extra: GM.viola },
      tonic: "Bb", mode: "major", bpm: 100, prog: [["I", "vi"], ["V", "I"]],
      melody: [...HIGH_MOTIF, [7, 0.25], [8, 0.25], [9, 0.5], [10, 1], [8, 0.5], [7, 1.5]],
      extra: (sec) => line(sec, { ch: 7, notes: [[2, 1], [3, 1], [4, 1], [5, 1], [4, 2], [2, 2]], octave: -1, vel: 60 }),
    },
  },
  { card: "classicplus-035", name: "Rollback", set: "Classic+", type: "Spell", tags: [], rarity: "Legendary" },
  {
    card: "classicplus-037", name: "Wardrum", set: "Classic+", type: "Unit", tags: ["Quickdraw", "Acclaimed"], rarity: "Legendary", station: "epic",
    // Its Epic Orchestral station's forces, under war drums.
    tune: {
      tonic: "D", mode: "minor", bpm: 108,
      extra: (sec) => introDrums(sec, [[0, DR.floorTom, 92], [0.75, DR.tomLo, 60], [1, DR.floorTom, 80], [2, DR.floorTom, 90], [2.5, DR.tomLo, 64], [3, DR.tomMid, 72], [3.5, DR.tomLo, 70]], { skip: beforeLastBar(sec) }),
    },
  },
  { card: "classicplus-042", name: "KY's Test", set: "Classic+", type: "Spell", tags: ["KY"], rarity: "Legendary" },
  { card: "classicplus-042-1", name: "KY's Gift", set: "Classic+", type: "Field Spell", tags: ["KY", "Token"], rarity: "Legendary" },
  {
    card: "classicplus-043", name: "AI Slop", set: "Classic+", type: "Spell", tags: [], rarity: "Legendary",
    // Generated: the motif stutters in on a square wave over synths.
    tune: {
      palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 67 },
      tonic: "E", mode: "minor", bpm: 128, prog: ["i", ["V+", "i"]],
      melody: [[4, 0.25], [4, 0.25], [4, 0.25], [5, 0.25], [7, 1.5], [6, 0.5], [5, 0.5], [4, 0.5], [3, 0.25], [3, 0.25], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]],
    },
  },
  { card: "classicplus-046", name: "Felinor Flagbearer", set: "Classic+", type: "Unit", tags: ["Felinor", "Catalyst"], rarity: "Legendary" },
  { card: "classicplus-046-1", name: "Felinor Flagbearer Prime", set: "Classic+", type: "Unit", tags: ["Felinor", "Prime", "Token"], rarity: "Legendary" },
  {
    card: "classicplus-047", name: "Jogg's Box", set: "Classic+", type: "Spell", tags: [], rarity: "Legendary",
    // A box of spells opening: a music box over strings, a celesta's ripple.
    tune: {
      palette: { lead: GM.musicBox, second: GM.strings, bass: GM.cello, color: GM.celesta, style: "sparkle", center: 79 },
      tonic: "G", mode: "major", bpm: 112,
    },
  },
  { card: "classicplus-048", name: "Jlockeed's Lobbyist", set: "Classic+", type: "Unit", tags: ["Jlockeed"], rarity: "Legendary" },
  { card: "classicplus-065-4", name: "Golden Grape", set: "Classic+", type: "Spell", tags: ["Fruit", "Token"], rarity: "Legendary" },
  {
    card: "classicplus-065-5", name: "Mythic Grape", set: "Classic+", type: "Spell", tags: ["Fruit", "Token"], rarity: "Mythic",
    // A grape gone prismatic: marimba and kalimba in lydian under the Mythic shimmer.
    tune: { tonic: "D", mode: "lydian", bpm: 112 },
  },
  { card: "classicplus-073", name: "Call to Chaos (Classic+ Edition)", set: "Classic+", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // Its own slot machine, on a square wave in harmonic minor.
    tune: {
      palette: { lead: GM.square, extra: GM.bells },
      tonic: "E", mode: "harmonic", bpm: 144,
      extra: (sec) => slotMachine(sec, 10, 1),
    },
  },
  {
    card: "classicplus-073-1", name: "Classic Golem", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    // Stone on the march: low brass and timpani.
    tune: { palette: { lead: GM.tuba, second: GM.trombone, bass: GM.contrabass, color: GM.harp, style: "march", center: 52 } },
  },
  {
    card: "classicplus-074", name: "Twice Forward One Step Backwards", set: "Classic+", type: "Field Trap", tags: [], rarity: "Mythic",
    // Its theme's lopsided waltz: the clarinet takes two steps forward and one back, bar after bar.
    tune: {
      palette: { lead: GM.clarinet, second: GM.pizz, bass: GM.bassoon, color: GM.accordion, style: "pizz", center: 70 },
      tonic: "A", mode: "minor", bpm: 132, beatsPerBar: 3, bars: 3, prog: ["i", "V+", "i"],
      melody: [[4, 0.5], [5, 0.5], [7, 1], [6, 0.5], [5, 0.5], [6, 0.5], [7, 0.5], [8, 1], [7, 0.5], [6, 0.5], [5, 0.5], [4, 0.5], [7, 2]],
    },
  },
  {
    card: "classicplus-075", name: "J-lease J-Jungle EX-plorer", set: "Classic+", type: "Unit", tags: [], rarity: "Legendary",
    // Into the jungle: pan flute over marimba and bongos.
    tune: {
      palette: { lead: GM.panFlute, second: GM.marimba, bass: GM.acBass, color: GM.kalimba, style: "bounce", center: 74 },
      tonic: "F", mode: "mixolydian", bpm: 120,
    },
  },
  { card: "classicplus-075-1", name: "J-lease J-Jungle EX-plorer Pack", set: "Classic+", type: "Spell", tags: ["Token"], rarity: "Legendary" },
  {
    card: "classicplus-078", name: "Claude's Datacenter", set: "Classic+", type: "Field Spell", tags: [], rarity: "Legendary",
    // Racks humming: an FM piano over a warm pad, crystal arpeggios, a pulse like fans spinning up.
    tune: {
      palette: { lead: GM.ep2, second: GM.warmPad, bass: GM.synthBass1, color: GM.crystal, style: "synth", center: 72 },
      tonic: "C", mode: "dorian", bpm: 116,
    },
  },  // ---- Meditative ----
  {
    card: "meditative-007", name: "Introspection", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary",
    // Turning inward: a pan flute takes the motif upside down over a choir that swells in.
    tune: {
      palette: { lead: GM.panFlute, center: 72 },
      bpm: 100,
      melody: [[0, 0.5], [-1, 0.5], [-3, 1.5], [-2, 0.5], [-1, 0.5], [0, 0.5], [2, 1], [1, 0.5], [-1, 0.5], [0, 2]],
    },
  },
  {
    card: "meditative-008", name: "Reach the Summit", set: "Meditative", type: "Spell", tags: ["Quickdraw", "Wincon"], rarity: "Mythic",
    // Its theme's climb: the motif in D major's pentatonic on the pan flute, then a run up to the summit two octaves on.
    tune: {
      palette: { lead: GM.panFlute, second: GM.strings, bass: GM.contrabass, color: GM.dulcimer, style: "swell", center: 74 },
      tonic: "D", mode: "major", bpm: 108, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [1, 0.5], [4, 1.5], [2, 0.5], [1, 0.5], [0, 0.5], [4, 0.5], [7, 0.5], [8, 0.5], [9, 0.5], [11, 0.5], [14, 1.5]],
    },
  },
  {
    card: "meditative-011", name: "Double Header", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary",
    // The first card twice: the motif, then its copy (not Radiant) a fourth lower, which lands home.
    tune: { bpm: 104, melody: [...THEME_MOTIF, ...MOTIF_CELL] },
  },
  {
    card: "meditative-017", name: "True Craft a Card", set: "Meditative", type: "Spell", tags: [], rarity: "Mythic",
    // Its theme's workshop: Craft a Card's climb to the octave on the yangqin's dulcimer, in A major's pentatonic, a bell as it lands.
    tune: {
      palette: { lead: GM.dulcimer, second: GM.marimba, bass: GM.pizz, color: GM.kalimba, style: "bounce", center: 76, extra: GM.bells },
      tonic: "A", mode: "major", bpm: 112, prog: ["I", ["V", "I"]],
      melody: [[7, 0.5], [8, 0.5], [11, 1.5], [9, 0.5], [8, 0.5], [7, 0.5], [8, 0.5], [9, 0.5], [11, 0.5], [12, 0.5], [14, 2]],
      extra: (sec) => note(sec, 7, lastBarOf(sec), 2, pitch(sec.k, 7, 0), 64, { exact: true }),
    },
  },
  {
    card: "meditative-020", name: "Aestheticize the Game", set: "Meditative", type: "Spell", tags: ["Quickdraw", "Wincon"], rarity: "Mythic",
    // Its theme's garden: three bars of 3/4, the flute's motif over a koto's harp, a bowed pad holding the close.
    tune: {
      palette: { lead: GM.flute, second: GM.harp, bass: GM.cello, color: GM.bowedPad, style: "chime", center: 72 },
      tonic: "Eb", mode: "major", bpm: 112, beatsPerBar: 3, bars: 3, prog: ["I", "IV", ["V", "I"]],
      melody: [[4, 0.5], [5, 0.5], [7, 1], [5, 0.5], [4, 0.5], [7, 0.5], [8, 0.5], [7, 1], [5, 0.5], [4, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
    },
  },
  { card: "meditative-026", name: "Alternate Fate", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary" },
  { card: "meditative-039-4", name: "Red Jade", set: "Meditative", type: "Spell", tags: ["CN", "Token"], rarity: "Mythic" },
  { card: "meditative-039-5", name: "Jade Beauty", set: "Meditative", type: "Unit", tags: ["CN", "Token"], rarity: "Mythic" },
  {
    card: "meditative-040", name: "Feng Shui", set: "Meditative", type: "Field Spell", tags: ["CN"], rarity: "Legendary",
    // The five elements: the motif and its answer on the pentatonic's five tones, one per element (水, 木, 火, 金, 土).
    tune: {
      tonic: "G", mode: "major", bpm: 104, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [1, 0.5], [4, 1.5], [2, 0.5], [1, 0.5], [0, 0.5], [5, 0.5], [4, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
    },
  },
  {
    card: "meditative-042", name: "CN Flea Market", set: "Meditative", type: "Spell", tags: ["CN"], rarity: "Legendary",
    // A night market: the dulcimer haggling with a xylophone over hand drums.
    tune: { palette: { second: GM.xylophone, style: "bounce" }, mode: "major", bpm: 124 },
  },
  { card: "meditative-045", name: "Knowledge Breaker", set: "Meditative", type: "Unit", tags: ["CN", "KY", "Catalyst"], rarity: "Legendary" },
  { card: "meditative-045-1", name: "Knowledge Breaker Prime", set: "Meditative", type: "Unit", tags: ["CN", "KY", "Prime", "Token"], rarity: "Legendary" },
  {
    card: "meditative-047", name: "饕餮", set: "Meditative", type: "Unit", tags: ["CN"], rarity: "Legendary",
    // The glutton of the old bronzes wakes: tuba and trombone in phrygian, an orchestra hit swallowing each downbeat.
    tune: {
      palette: { lead: GM.tuba, second: GM.trombone, bass: GM.contrabass, color: GM.orchHit, style: "boom", center: 50 },
      tonic: "C", mode: "phrygian", bpm: 100,
    },
  },
  {
    card: "meditative-049", name: "YileGPT", set: "Meditative", type: "Unit", tags: ["CN", "Acclaimed"], rarity: "Mythic",
    // Its theme's leash: the square wave stutters the motif, and a dulcimer joins it on the way home.
    tune: {
      palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 72, extra: GM.dulcimer },
      tonic: "E", mode: "dorian", bpm: 120, prog: ["i", ["IV", "i"]],
      melody: [[4, 0.25], [4, 0.25], [6, 0.5], [9, 1.5], [7, 0.5], [6, 0.5], [4, 0.5], [6, 0.5], [4, 0.5], [2, 1], [0, 2]],
      extra: (sec, s) => line(sec, { ch: 7, notes: [[null, 4], [6, 0.5], [4, 0.5], [2, 1], [0, 2]], octave: s.leadOctave, vel: 84 }),
    },
  },
  {
    card: "meditative-049-1", name: "YileGPT Prime", set: "Meditative", type: "Unit", tags: ["CN", "Acclaimed", "Token"], rarity: "Mythic",
    // Off the leash: the Tamed motif on a saw lead, faster, running on up to the octave.
    tune: {
      palette: { lead: GM.saw, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 69 },
      tonic: "E", mode: "minor", bpm: 140, prog: ["i", ["V+", "i"]],
      melody: [[4, 0.25], [4, 0.25], [6, 0.5], [9, 1.5], [7, 0.5], [6, 0.5], [4, 0.5], [11, 0.25], [11, 0.25], [10, 0.5], [9, 0.5], [8, 0.5], [7, 2]],
    },
  },
  {
    card: "meditative-049-2", name: "Yile's Virus", set: "Meditative", type: "Unit", tags: ["CN", "Acclaimed", "Token"], rarity: "Mythic",
    // A virus in the system: the square lead's pitch glitching in a fast wobble, in phrygian.
    tune: {
      palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 67 },
      mode: "phrygian", bpm: 132,
      extra: (sec) => wobble(sec, 0, { depth: 700, perBeat: 4 }),
    },
  },
  {
    card: "meditative-049-3", name: "AI Girlfriend", set: "Meditative", type: "Field Spell", tags: ["CN", "Acclaimed", "Token"], rarity: "Mythic",
    // A soft voice: an electric piano's motif over vibraphone chimes and a warm pad.
    tune: {
      palette: { lead: GM.ep1, second: GM.vibes, bass: GM.fingerBass, color: GM.warmPad, style: "chime", center: 72 },
      mode: "major", bpm: 100,
    },
  },
  {
    card: "meditative-051", name: "Devin Bot", set: "Meditative", type: "Unit", tags: [], rarity: "Legendary",
    // A bot spinning up: a square wave's motif over a sixteenth arpeggio that fills the bar, as its 1/1s fill the board.
    tune: {
      palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 72 },
      mode: "dorian", bpm: 132,
    },
  },
  { card: "meditative-063", name: "Skull of J'Nari", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary" },
  {
    card: "meditative-065", name: "Keymaster Keenus", set: "Meditative", type: "Unit", tags: [], rarity: "Legendary",
    // Every keyword at once: the whole orchestra on the motif, a glockenspiel doubling it an octave up.
    tune: {
      palette: { lead: GM.trumpet, second: GM.strings, bass: GM.contrabass, color: GM.choir, style: "orchestral", center: 67 },
      bpm: 112,
      extra: (sec, s) => line(sec, { ch: 10, notes: s.melody, octave: s.leadOctave + 1, vel: 48 }),
    },
  },
  {
    card: "meditative-071", name: "Pareto Optimality", set: "Meditative", type: "Field Spell", tags: [], rarity: "Mythic",
    // Its theme's study: the piccolo's motif in F harmonic minor over the marimba's four-notes-in-five, the Cane's crack before the cadence.
    tune: {
      palette: { lead: GM.piccolo, second: GM.pizz, bass: GM.pizz, color: GM.dulcimer, style: "pizz", center: 79, extra: GM.marimba },
      tonic: "F", mode: "harmonic", bpm: 120, prog: ["i", ["V", "i"]],
      melody: [...THEME_MOTIF, [3, 0.5], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]],
      extra: (sec) => {
        arp(sec, { ch: 7, step: 0.25, pattern: [0, 0, 0, 0, 2], center: 60, vel: 44, until: lastBarOf(sec) });
        note(sec, DRUMS, lastBarOf(sec) - 0.5, 0.25, DR.stick, 96, { exact: true });
      },
    },
  },
  {
    card: "meditative-071-1", name: "The Cane", set: "Meditative", type: "Field Spell", tags: ["CN", "Token"], rarity: "Mythic",
    // The Cane itself: a side stick's crack on the off-beats.
    tune: { bpm: 116, extra: (sec) => introDrums(sec, [[1.5, DR.stick, 84], [3.5, DR.stick, 92]], { skip: beforeLastBar(sec) }) },
  },
  { card: "meditative-075", name: "Ever Growing Tree", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary" },
  { card: "meditative-079", name: "Touched by KY", set: "Meditative", type: "Unit", tags: ["KY"], rarity: "Legendary" },
  { card: "meditative-080", name: "Aluneth", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary" },
  { card: "meditative-086", name: "Mayor Medinamogger", set: "Meditative", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "meditative-087", name: "Tatches the Totem", set: "Meditative", type: "Unit", tags: ["Human", "Felinor", "KY", "CN", "Jlockeed"], rarity: "Legendary" },
  {
    card: "meditative-095", name: "Call to Chaos (Meditative Edition)", set: "Meditative", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // Its own slot machine, on the yangqin's dulcimer in D dorian.
    tune: {
      palette: { lead: GM.dulcimer, extra: GM.bells },
      tonic: "D", mode: "dorian", bpm: 140,
      extra: (sec) => slotMachine(sec, 10, 1),
    },
  },
  {
    card: "meditative-095-1", name: "CN Golem", set: "Meditative", type: "Unit", tags: ["CN", "Token"], rarity: "Legendary",
    // Stone on the march, as the Classic Golem, the dulcimer ringing on the close.
    tune: { palette: { lead: GM.tuba, second: GM.trombone, bass: GM.contrabass, color: GM.dulcimer, style: "march", center: 52 } },
  },
  {
    card: "meditative-097", name: "Jlockeed's Evil Blueprints", set: "Meditative", type: "Spell", tags: ["Jlockeed"], rarity: "Mythic",
    // Its theme's drafting table: synth brass on the motif in C minor, a sly answer through the raised seventh.
    tune: {
      tonic: "C", mode: "minor", bpm: 112, prog: ["i", ["V+", "i"]],
      melody: [...THEME_MOTIF, [4, 0.5], [1, 0.5], [3, 0.5], [-1, 0.5], [0, 2]],
    },
  },
  {
    card: "meditative-097-8", name: "Prison", set: "Meditative", type: "Unit", tags: ["Token"], rarity: "Legendary",
    // A cell door: a trombone over string tremolo, a timpani stroke and a bell's clang falling.
    tune: { palette: { lead: GM.trombone, second: GM.tremolo, bass: GM.contrabass, color: GM.bells, style: "dark", center: 60 }, mode: "harmonic" },
  },
  { card: "meditative-097-9", name: "Jlockeed's Headquarters", set: "Meditative", type: "Unit", tags: ["Jlockeed", "Token"], rarity: "Mythic" },
  // ---- Meditative+ ----
  {
    card: "meditativeplus-001", name: "Bob's Plan", set: "Meditative+", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // A plan in two moves over a quick gallop: the pan flute climbs as Reach the Summit's theme does, then
    // turns home through Aestheticize the Game's lift to the octave, in D major.
    tune: {
      palette: { lead: GM.panFlute, second: GM.harp, bass: GM.acBass, color: GM.dulcimer, style: "gallop", center: 74 },
      tonic: "D", mode: "major", bpm: 120, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [1, 0.5], [4, 1.5], [2, 0.5], [1, 0.5], [0, 0.5], [4, 0.5], [5, 0.5], [7, 1], [1, 0.5], [0, 1.5]],
    },
  },
  {
    card: "meditativeplus-024", name: "Bob, Wisconsin's Strongest Soldier", set: "Meditative+", type: "Unit", tags: [], rarity: "Legendary",
    // Wisconsin's strongest on parade: the trumpet's motif over brass on every beat, a tuba and a snare's march, in B-flat.
    tune: {
      palette: { lead: GM.trumpet, second: GM.brass, bass: GM.tuba, color: GM.glock, style: "march", center: 67 },
      tonic: "Bb", mode: "major", bpm: 112,
    },
  },
  {
    card: "meditativeplus-026", name: "Scratch Pad", set: "Meditative+", type: "Spell", tags: [], rarity: "Mythic",
    // A blank page: True Craft a Card's climb to the octave on an electric piano, in E major, then written
    // back down a step at a time to the tonic.
    tune: {
      palette: { lead: GM.ep1, second: GM.marimba, bass: GM.fingerBass, color: GM.crystal, style: "sparkle", center: 76 },
      tonic: "E", mode: "major", bpm: 112, prog: ["I", ["V", "I"]],
      melody: [[7, 0.5], [8, 0.5], [11, 1.5], [9, 0.5], [8, 0.5], [7, 0.5], [10, 0.5], [9, 0.5], [8, 1], [7, 2]],
    },
  },  // ---- Stinkyscape (R1883000): derived, its families the set's own where its tags name one ----
  { card: "stinkyscape-004", name: "Olivian Expanse", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Mythic" },
  { card: "stinkyscape-004-1", name: "Farewell", set: "Stinkyscape", type: "Spell", tags: ["Terminus",  "Token"], rarity: "Mythic" },
  { card: "stinkyscape-004-2", name: "KY's Last Exam", set: "Stinkyscape", type: "Spell", tags: ["Terminus",  "KY",  "Token"], rarity: "Mythic" },
  { card: "stinkyscape-004-3", name: "Event Horizon", set: "Stinkyscape", type: "Spell", tags: ["Terminus",  "Token"], rarity: "Mythic" },
  { card: "stinkyscape-004-4", name: "Last Word", set: "Stinkyscape", type: "Trap", tags: ["Terminus",  "Token"], rarity: "Mythic" },
  { card: "stinkyscape-004-5", name: "1v1 Final Destination", set: "Stinkyscape", type: "Trap", tags: ["Terminus",  "Token"], rarity: "Mythic" },
  { card: "stinkyscape-004-6", name: "The Big Crunch", set: "Stinkyscape", type: "Spell", tags: ["Terminus",  "Token"], rarity: "Mythic" },
  { card: "stinkyscape-006", name: "Tylannt", set: "Stinkyscape", type: "Unit", tags: ["Acclaimed",  "Human"], rarity: "Mythic" },
  { card: "stinkyscape-007", name: "The Greatest Heist", set: "Stinkyscape", type: "Field Spell", tags: ["Quest"], rarity: "Legendary" },
  { card: "stinkyscape-016", name: "Rod of Ages", set: "Stinkyscape", type: "Field Spell", tags: ["Quickdraw"], rarity: "Mythic" },
  { card: "stinkyscape-018", name: "Imitated Instrumentality", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-018-1", name: "MELCHIOR", set: "Stinkyscape", type: "Field Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscape-018-2", name: "BALTHASAR", set: "Stinkyscape", type: "Field Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscape-018-3", name: "CASPER", set: "Stinkyscape", type: "Field Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscape-026", name: "ZolarKeth", set: "Stinkyscape", type: "Unit", tags: ["Human",  "Acclaimed"], rarity: "Legendary" },
  { card: "stinkyscape-034", name: "Drone Core VIII", set: "Stinkyscape", type: "Spell", tags: ["Drone Core"], rarity: "Legendary" },
  { card: "stinkyscape-035", name: "Drone Core IX", set: "Stinkyscape", type: "Spell", tags: ["Drone Core"], rarity: "Legendary" },
  { card: "stinkyscape-036", name: "Drone Core X", set: "Stinkyscape", type: "Spell", tags: ["Drone Core"], rarity: "Mythic" },
  { card: "stinkyscape-037", name: "Kwzka", set: "Stinkyscape", type: "Unit", tags: ["Human",  "Acclaimed"], rarity: "Legendary" },
  { card: "stinkyscape-039", name: "The Narcor Project", set: "Stinkyscape", type: "Field Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-044", name: "Great Paperclip Theory", set: "Stinkyscape", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic" },
  { card: "stinkyscape-058", name: "Beam mk5", set: "Stinkyscape", type: "Unit", tags: ["Weapon"], rarity: "Legendary" },
  { card: "stinkyscape-059", name: "Repeater mk5", set: "Stinkyscape", type: "Unit", tags: ["Weapon"], rarity: "Legendary" },
  { card: "stinkyscape-060", name: "Cannon mk5", set: "Stinkyscape", type: "Unit", tags: ["Weapon"], rarity: "Legendary" },
  { card: "stinkyscape-061", name: "Flak mk5", set: "Stinkyscape", type: "Unit", tags: ["Weapon"], rarity: "Legendary" },
  { card: "stinkyscape-066", name: "Miner mk5", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-070", name: "Z'Zoth", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-071", name: "A'Zoth", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-073", name: "Paragon mk2", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-074", name: "Paragon-X", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Mythic" },
  { card: "stinkyscape-080", name: "Galaxy", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-085", name: "Prototype-X1", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-086", name: "Prototype-X2", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Mythic" },
  { card: "stinkyscape-087", name: "Siva 1", set: "Stinkyscape", type: "Unit", tags: ["Felinor",  "Acclaimed"], rarity: "Legendary" },
  { card: "stinkyscape-088", name: "Siva 2", set: "Stinkyscape", type: "Unit", tags: ["Human",  "Acclaimed"], rarity: "Legendary" },
  { card: "stinkyscape-109", name: "xxFreshJack", set: "Stinkyscape", type: "Unit", tags: ["Human",  "Acclaimed"], rarity: "Mythic" },
  { card: "stinkyscape-110", name: "iKwzki", set: "Stinkyscape", type: "Unit", tags: ["Human",  "Acclaimed"], rarity: "Mythic" },
  { card: "stinkyscape-111", name: "Shockwave447", set: "Stinkyscape", type: "Unit", tags: ["Human",  "Acclaimed"], rarity: "Mythic" },
  { card: "stinkyscape-112", name: "Job Application", set: "Stinkyscape", type: "Field Spell", tags: ["Quest"], rarity: "Legendary" },
  { card: "stinkyscape-112-1", name: "Paycheck", set: "Stinkyscape", type: "Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscape-115", name: "Scornboi", set: "Stinkyscape", type: "Unit", tags: ["Human",  "Acclaimed"], rarity: "Legendary" },
  { card: "stinkyscape-116", name: "Megabase", set: "Stinkyscape", type: "Field Spell", tags: ["Quickdraw"], rarity: "Legendary" },
  { card: "stinkyscape-137", name: "Starfleet Commander", set: "Stinkyscape", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "stinkyscape-137-1", name: "Land Doctrine", set: "Stinkyscape", type: "Spell", tags: ["War Doctrine",  "Token"], rarity: "Legendary" },
  { card: "stinkyscape-137-2", name: "Sea Doctrine", set: "Stinkyscape", type: "Spell", tags: ["War Doctrine",  "Token"], rarity: "Legendary" },
  { card: "stinkyscape-137-3", name: "Air Doctrine", set: "Stinkyscape", type: "Spell", tags: ["War Doctrine",  "Token"], rarity: "Legendary" },
  { card: "stinkyscape-137-4", name: "Space Doctrine", set: "Stinkyscape", type: "Spell", tags: ["War Doctrine",  "Token"], rarity: "Legendary" },
  { card: "stinkyscape-147", name: "IN33DH3", set: "Stinkyscape", type: "Unit", tags: ["Catalyst",  "Human"], rarity: "Legendary" },
  { card: "stinkyscape-147-1", name: "IN33DH3 Prime", set: "Stinkyscape", type: "Unit", tags: ["Prime",  "Human",  "Token"], rarity: "Legendary" },
  { card: "stinkyscape-147-2", name: "Wardrum Blob", set: "Stinkyscape", type: "Field Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscape-148", name: "Alteran Reach", set: "Stinkyscape", type: "Field Spell", tags: ["Wincon",  "Quickdraw"], rarity: "Mythic" },
  { card: "stinkyscape-148-1", name: "Edge of the Universe", set: "Stinkyscape", type: "Spell", tags: ["Wincon",  "Token"], rarity: "Mythic" },
  { card: "stinkyscape-149", name: "Wildar", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-150", name: "Call to Chaos (Stinky Edition)", set: "Stinkyscape", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary" },
  { card: "stinkyscape-150-1", name: "Stinkyscape Golem", set: "Stinkyscape", type: "Unit", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscape-151", name: "Call to Chaos (Scape Edition)", set: "Stinkyscape", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary" },
  { card: "stinkyscape-152", name: "Sanctum", set: "Stinkyscape", type: "Field Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-153", name: "Stimmycheck", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-154", name: "Dice of Doom", set: "Stinkyscape", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic" },
  { card: "stinkyscape-176", name: "Preemptive Strike", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-t-dormant-starship", name: "Dormant Starship", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-t-shield-layer", name: "Drone Battleship (Shield Layer)", set: "Stinkyscape", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "stinkyscape-t-propagation-layer", name: "Drone Battleship (Propagation Layer)", set: "Stinkyscape", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "stinkyscape-t-meltdown-layer", name: "Drone Battleship (Meltdown Layer)", set: "Stinkyscape", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "stinkyscape-t-narcor", name: "Narcor", set: "Stinkyscape", type: "Spell", tags: ["Resource",  "Token"], rarity: "Legendary" },
  { card: "stinkyscape-t-red-narcor", name: "Red Narcor", set: "Stinkyscape", type: "Spell", tags: ["Resource",  "Token"], rarity: "Mythic" },
  { card: "stinkyscape-t-anomaly-found", name: "Anomaly Found!", set: "Stinkyscape", type: "Spell", tags: ["Token"], rarity: "Mythic" },
  // ---- Training Grounds (R2202001): derived, held with the set (R1420) ----
  { card: "traininggrounds-037", name: "Seance", set: "Training Grounds", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "traininggrounds-038", name: "Tutorial Master", set: "Training Grounds", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "traininggrounds-039", name: "Call to Chaos (Training-Grounds Edition)", set: "Training Grounds", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary" },
  { card: "traininggrounds-039-1", name: "Training-Grounds Golem", set: "Training Grounds", type: "Unit", tags: ["Token"], rarity: "Legendary" },
  { card: "traininggrounds-040", name: "Goetzmann Game Design", set: "Training Grounds", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic" },
  // ---- Stinkyscape+ (R3572000) ----
  { card: "stinkyscapeplus-003", name: "High Evolutionary", set: "Stinkyscape+", type: "Unit", tags: ["Swarm"], rarity: "Legendary" },
  { card: "stinkyscapeplus-004", name: "Profe Yates", set: "Stinkyscape+", type: "Unit", tags: ["Human", "Felinor", "Catalyst", "Acclaimed"], rarity: "Legendary" },
  // Issue #4440 (R4440004): its Prime, printed Legendary; rendered by gen:music on a machine with FluidSynth.
  { card: "stinkyscapeplus-004-1", name: "Profe Yates Prime", set: "Stinkyscape+", type: "Unit", tags: ["Human", "Felinor", "Acclaimed", "Prime", "Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-005", name: "Dingleberry Droat", set: "Stinkyscape+", type: "Unit", tags: ["Human", "Acclaimed"], rarity: "Legendary" },
  { card: "stinkyscapeplus-007", name: "Churnwalker", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscapeplus-010", name: "Drone Assembler mk5", set: "Stinkyscape+", type: "Unit", tags: ["Weapon"], rarity: "Legendary" },
  { card: "stinkyscapeplus-033", name: "True Conservative", set: "Stinkyscape+", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "stinkyscapeplus-045", name: "Surge Alloy", set: "Stinkyscape+", type: "Spell", tags: ["Mindustrial", "Mineral"], rarity: "Legendary" },
  { card: "stinkyscapeplus-052", name: "Airblast Drill", set: "Stinkyscape+", type: "Field Spell", tags: ["Mindustrial"], rarity: "Legendary" },
  { card: "stinkyscapeplus-056", name: "Impact Reactor", set: "Stinkyscape+", type: "Field Spell", tags: ["Mindustrial"], rarity: "Legendary" },
  // Issue #5691: patched Epic to Legendary, its Shawarma Law printed so with it.
  { card: "stinkyscapeplus-061", name: "Jayaad", set: "Stinkyscape+", type: "Unit", tags: ["Human", "Acclaimed"], rarity: "Legendary" },
  { card: "stinkyscapeplus-061-1", name: "Shawarma Law", set: "Stinkyscape+", type: "Field Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-064", name: "Surge Wall", set: "Stinkyscape+", type: "Unit", tags: ["Mindustrial"], rarity: "Legendary" },
  { card: "stinkyscapeplus-072", name: "Foreshadow", set: "Stinkyscape+", type: "Unit", tags: ["Mindustrial"], rarity: "Mythic" },
  { card: "stinkyscapeplus-075", name: "J-lease S-Space EX-plorer", set: "Stinkyscape+", type: "Unit", tags: ["Human", "Swarm"], rarity: "Legendary" },
  { card: "stinkyscapeplus-075-1", name: "J-lease S-Space EX-plorer Pack", set: "Stinkyscape+", type: "Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-077", name: "Black Hole", set: "Stinkyscape+", type: "Spell", tags: ["Terminus"], rarity: "Mythic" },
  { card: "stinkyscapeplus-078", name: "Slashed Dream Cries in Red", set: "Stinkyscape+", type: "Spell", tags: ["Terminus"], rarity: "Mythic" },
  { card: "stinkyscapeplus-079", name: "A Glimpse into the Endless Sea", set: "Stinkyscape+", type: "Spell", tags: ["Wincon", "Terminus"], rarity: "Mythic" },
  { card: "stinkyscapeplus-080", name: "The Last Voyage", set: "Stinkyscape+", type: "Spell", tags: ["Terminus"], rarity: "Mythic" },
  { card: "stinkyscapeplus-081", name: "Doomsayer", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Mythic" },
  { card: "stinkyscapeplus-082", name: "Endless Expedition", set: "Stinkyscape+", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic" },
  { card: "stinkyscapeplus-084", name: "Bogos Binted", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscapeplus-089", name: "Animosity", set: "Stinkyscape+", type: "Spell", tags: ["Terminus"], rarity: "Mythic" },
  { card: "stinkyscapeplus-090", name: "Meltdown", set: "Stinkyscape+", type: "Unit", tags: ["Mindustrial"], rarity: "Legendary" },
  { card: "stinkyscapeplus-095", name: "JC Backed", set: "Stinkyscape+", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscapeplus-098", name: "Doomed Ship", set: "Stinkyscape+", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscapeplus-106", name: "Spectre", set: "Stinkyscape+", type: "Unit", tags: ["Mindustrial"], rarity: "Legendary" },
  { card: "stinkyscapeplus-114", name: "Reign", set: "Stinkyscape+", type: "Unit", tags: ["Mindustrial", "Automa-\u03b1", "Automa-\u03a9"], rarity: "Legendary" },
  { card: "stinkyscapeplus-119", name: "Eclipse", set: "Stinkyscape+", type: "Unit", tags: ["Mindustrial", "Automa-\u03b2", "Automa-\u03a9"], rarity: "Legendary" },
  { card: "stinkyscapeplus-121", name: "Toxopid", set: "Stinkyscape+", type: "Unit", tags: ["Mindustrial", "Automa-\u03b3"], rarity: "Mythic" },
  { card: "stinkyscapeplus-121-1", name: "Toxopid Leg", set: "Stinkyscape+", type: "Unit", tags: ["Mindustrial", "Automa-\u03b3", "Token"], rarity: "Mythic" },
  { card: "stinkyscapeplus-123", name: "Oct", set: "Stinkyscape+", type: "Unit", tags: ["Mindustrial", "Automa-\u03a9"], rarity: "Legendary" },
  { card: "stinkyscapeplus-125", name: "Omura", set: "Stinkyscape+", type: "Unit", tags: ["Mindustrial", "Automa-\u03a9"], rarity: "Legendary" },
  { card: "stinkyscapeplus-127", name: "Corvus", set: "Stinkyscape+", type: "Unit", tags: ["Mindustrial", "Automa-\u03a9"], rarity: "Legendary" },
  { card: "stinkyscapeplus-131", name: "Tetrative Reconstructor", set: "Stinkyscape+", type: "Field Spell", tags: ["Mindustrial"], rarity: "Legendary" },
  { card: "stinkyscapeplus-132", name: "Great Paperclip Theory II", set: "Stinkyscape+", type: "Spell", tags: ["Quickdraw", "Mindustrial", "Paperclip"], rarity: "Mythic" },
  { card: "stinkyscapeplus-133", name: "Great Paperclip Theory III", set: "Stinkyscape+", type: "Spell", tags: ["Mindustrial", "Paperclip"], rarity: "Mythic" },
  { card: "stinkyscapeplus-133-5", name: "Reignclipse", set: "Stinkyscape+", type: "Unit", tags: ["Mindustrial", "Automa-\u03a9", "Automa-\u03b6", "Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-139", name: "Operation Omega", set: "Stinkyscape+", type: "Spell", tags: ["Mindustrial"], rarity: "Legendary" },
  { card: "stinkyscapeplus-142", name: "Call to Chaos (Mindustrial-Swarm Edition)", set: "Stinkyscape+", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary" },
  { card: "stinkyscapeplus-142-1", name: "Mindustrial Golem", set: "Stinkyscape+", type: "Unit", tags: ["Mindustrial", "Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-142-2", name: "Swarm Golem", set: "Stinkyscape+", type: "Unit", tags: ["Mindustrial", "Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-145", name: "Fire Beam mk5", set: "Stinkyscape+", type: "Unit", tags: ["Weapon"], rarity: "Legendary" },
  { card: "stinkyscapeplus-148", name: "Scourge Mortar mk5", set: "Stinkyscape+", type: "Unit", tags: ["Weapon"], rarity: "Legendary" },
  { card: "stinkyscapeplus-155", name: "The Far Vagabond", set: "Stinkyscape+", type: "Spell", tags: [], rarity: "Mythic" },
  // Issue #5691: patched Epic to Mythic.
  { card: "stinkyscapeplus-156", name: "Horizon Breaker", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Mythic" },
  { card: "stinkyscapeplus-157", name: "Phantom Shipyard", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscapeplus-160", name: "Icarus", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscapeplus-t-tears-of-the-kwzki-tree", name: "Tears of the Kwzki Tree", set: "Stinkyscape+", type: "Spell", tags: ["Terminus", "Token"], rarity: "Mythic" },
  { card: "stinkyscapeplus-t-supernova", name: "Supernova", set: "Stinkyscape+", type: "Spell", tags: ["Terminus", "Token"], rarity: "Mythic" },
  { card: "stinkyscapeplus-t-alnilam", name: "Alnilam", set: "Stinkyscape+", type: "Unit", tags: ["Terminus", "Token"], rarity: "Mythic" },
  { card: "stinkyscapeplus-t-the-enigmata", name: "The Enigmata", set: "Stinkyscape+", type: "Spell", tags: ["Terminus", "Token"], rarity: "Mythic" },
  { card: "stinkyscapeplus-t-terminus-starship-ark-of-ashes", name: "Ark of Ashes", set: "Stinkyscape+", type: "Unit", tags: ["Starship", "Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-t-terminus-starship-dying-ember", name: "Dying Ember", set: "Stinkyscape+", type: "Unit", tags: ["Starship", "Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-t-terminus-starship-heat-death-pilgrim", name: "Heat Death Pilgrim", set: "Stinkyscape+", type: "Unit", tags: ["Starship", "Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-t-terminus-starship-entropys-wake", name: "Entropy's Wake", set: "Stinkyscape+", type: "Unit", tags: ["Starship", "Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-t-terminus-starship-red-giant-requiem", name: "Red Giant Requiem", set: "Stinkyscape+", type: "Unit", tags: ["Starship", "Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-t-terminus-starship-cold-exodus", name: "Cold Exodus", set: "Stinkyscape+", type: "Unit", tags: ["Starship", "Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-t-terminus-starship-omega-drift", name: "Omega Drift", set: "Stinkyscape+", type: "Unit", tags: ["Starship", "Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-t-terminus-starship-farthest-shore", name: "Farthest Shore", set: "Stinkyscape+", type: "Unit", tags: ["Starship", "Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-t-terminus-starship-nightfall-covenant", name: "Nightfall Covenant", set: "Stinkyscape+", type: "Unit", tags: ["Starship", "Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-t-terminus-starship-vacuum-psalm", name: "Vacuum Psalm", set: "Stinkyscape+", type: "Unit", tags: ["Starship", "Token"], rarity: "Legendary" },
  // ---- Felinors vs Humans (R5222001): derived, owed by the release that ships the set (R1420) ----
  { card: "felinorsvshumans-002", name: "M.O.T.H.E.R", set: "Felinors vs Humans", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "felinorsvshumans-003", name: "KY's Pocket Galaxy", set: "Felinors vs Humans", type: "Spell", tags: ["KY"], rarity: "Legendary" },
  { card: "felinorsvshumans-004", name: "KY's Unification Mandate", set: "Felinors vs Humans", type: "Spell", tags: ["KY"], rarity: "Legendary" },
  { card: "felinorsvshumans-016", name: "Travertine", set: "Felinors vs Humans", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "felinorsvshumans-016-1", name: "Travertine Stack", set: "Felinors vs Humans", type: "Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-016-2", name: "Travertine Golem", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-031", name: "Desperate Plea", set: "Felinors vs Humans", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "felinorsvshumans-034", name: "Half-True Craft a Card", set: "Felinors vs Humans", type: "Spell", tags: [], rarity: "Mythic" },
  { card: "felinorsvshumans-037", name: "Old Grum", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "felinorsvshumans-039", name: "Whisperer of KY", set: "Felinors vs Humans", type: "Unit", tags: ["KY"], rarity: "Legendary" },
  { card: "felinorsvshumans-040", name: "Travel Master Drungar", set: "Felinors vs Humans", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "felinorsvshumans-046", name: "Manifestor", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "felinorsvshumans-050", name: "Field Kit", set: "Felinors vs Humans", type: "Field Spell", tags: [], rarity: "Legendary" },
  { card: "felinorsvshumans-060", name: "Toolmaster Luna", set: "Felinors vs Humans", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "felinorsvshumans-060-1", name: "Tools of Creation", set: "Felinors vs Humans", type: "Field Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-060-2", name: "Tools of Cremation", set: "Felinors vs Humans", type: "Field Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-070", name: "Felinor Commander", set: "Felinors vs Humans", type: "Unit", tags: ["Felinor"], rarity: "Legendary" },
  { card: "felinorsvshumans-073", name: "Bloodforged Crusader", set: "Felinors vs Humans", type: "Unit", tags: ["Human", "Quickdraw"], rarity: "Mythic" },
  { card: "felinorsvshumans-074", name: "Yile, Acceleration Supremist", set: "Felinors vs Humans", type: "Unit", tags: ["Human", "Catalyst", "Acclaimed"], rarity: "Mythic" },
  { card: "felinorsvshumans-074-1", name: "Yile, Acceleration Supremist Prime", set: "Felinors vs Humans", type: "Unit", tags: ["Human", "Prime", "Acclaimed", "Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-075", name: "Illinois Jones", set: "Felinors vs Humans", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "felinorsvshumans-078", name: "Human Harbinger", set: "Felinors vs Humans", type: "Unit", tags: ["Human", "Catalyst"], rarity: "Legendary" },
  { card: "felinorsvshumans-078-1", name: "Human Harbinger Prime", set: "Felinors vs Humans", type: "Unit", tags: ["Human", "Prime", "Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-079", name: "Post Human Aesthetist", set: "Felinors vs Humans", type: "Unit", tags: ["Human"], rarity: "Mythic" },
  { card: "felinorsvshumans-082", name: "The Last Meow", set: "Felinors vs Humans", type: "Spell", tags: ["Terminus"], rarity: "Mythic" },
  { card: "felinorsvshumans-091", name: "KY's Log Exp of the FFT", set: "Felinors vs Humans", type: "Spell", tags: ["KY"], rarity: "Legendary" },
  { card: "felinorsvshumans-092", name: "KY's Patented Log 2 Utility", set: "Felinors vs Humans", type: "Field Spell", tags: ["KY"], rarity: "Mythic" },
  { card: "felinorsvshumans-098", name: "Yarma", set: "Felinors vs Humans", type: "Unit", tags: ["Felinor", "Catalyst"], rarity: "Legendary" },
  { card: "felinorsvshumans-098-1", name: "Yarma Prime", set: "Felinors vs Humans", type: "Unit", tags: ["Felinor", "Prime", "Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-098-2", name: "Dream Portal", set: "Felinors vs Humans", type: "Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-099", name: "Jlorewalker Cho", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "felinorsvshumans-100", name: "Call to Chaos (Felinors vs. Humans Edition)", set: "Felinors vs Humans", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary" },
  { card: "felinorsvshumans-100-1", name: "Felinor Golem", set: "Felinors vs Humans", type: "Unit", tags: ["Felinor", "Golem", "Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-100-2", name: "Human Golem", set: "Felinors vs Humans", type: "Unit", tags: ["Human", "Golem", "Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-107", name: "KY, Himself", set: "Felinors vs Humans", type: "Unit", tags: ["Human", "KY", "Acclaimed"], rarity: "Mythic" },
  { card: "felinorsvshumans-109", name: "Keymaster Kalabaster", set: "Felinors vs Humans", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "felinorsvshumans-110", name: "Lord Jakrov", set: "Felinors vs Humans", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "felinorsvshumans-112", name: "Jilliax Deluxe", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Mythic" },
  { card: "felinorsvshumans-112-1", name: "Recursion Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-2", name: "Durability Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-3", name: "Haywire Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-4", name: "Starpiece Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-5", name: "Pylon Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-6", name: "Power Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-7", name: "Heavy Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-8", name: "Utility Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-9", name: "Twin Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-10", name: "Viral Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-11", name: "Perfect Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-12", name: "Debuff Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-13", name: "Indestructible Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-114", name: "Kethspiracy", set: "Felinors vs Humans", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "felinorsvshumans-115", name: "Call to Chaos Vending Machine", set: "Felinors vs Humans", type: "Field Spell", tags: [], rarity: "Legendary" },
  { card: "felinorsvshumans-147", name: "Plagiarized: Ground Truth", set: "Felinors vs Humans", type: "Unit", tags: ["Plagiarized"], rarity: "Legendary" },
  { card: "felinorsvshumans-167", name: "Plagiarized: Thermal Throttler", set: "Felinors vs Humans", type: "Unit", tags: ["Plagiarized"], rarity: "Legendary" },
  { card: "felinorsvshumans-173", name: "Plagiarized: Ego Death", set: "Felinors vs Humans", type: "Spell", tags: ["Plagiarized"], rarity: "Mythic" },
  { card: "felinorsvshumans-185", name: "Plagiarized: Bastion.exe", set: "Felinors vs Humans", type: "Unit", tags: ["Plagiarized"], rarity: "Legendary" },
  { card: "felinorsvshumans-188", name: "Plagiarized: Eternal Return", set: "Felinors vs Humans", type: "Spell", tags: ["Plagiarized"], rarity: "Mythic" },
  { card: "felinorsvshumans-189", name: "Plagiarized: Emergent Mind", set: "Felinors vs Humans", type: "Unit", tags: ["Plagiarized"], rarity: "Legendary" },
  { card: "felinorsvshumans-191", name: "Plagiarized: Everything You've Ever Played", set: "Felinors vs Humans", type: "Spell", tags: ["Plagiarized"], rarity: "Legendary" },
  { card: "felinorsvshumans-192", name: "Plagiarized: Loopback, Who Returns", set: "Felinors vs Humans", type: "Unit", tags: ["Plagiarized"], rarity: "Legendary" },
  { card: "felinorsvshumans-194", name: "Plagiarized: Model Collapse", set: "Felinors vs Humans", type: "Unit", tags: ["Plagiarized"], rarity: "Mythic" },
  { card: "felinorsvshumans-196", name: "Plagiarized: Singularity", set: "Felinors vs Humans", type: "Unit", tags: ["Plagiarized", "Wincon"], rarity: "Mythic" },
  // ---- Stinkyscape++ (#5689): derived ----
  { card: "stinkyscapeplusplus-003", name: "Starpiece Assembler mk5", set: "Stinkyscape++", type: "Unit", tags: ["Weapon"], rarity: "Legendary" },
  { card: "stinkyscapeplusplus-006", name: "Spacemine Launcher", set: "Stinkyscape++", type: "Unit", tags: ["Weapon"], rarity: "Legendary" },
  { card: "stinkyscapeplusplus-008", name: "Catalyst Conference", set: "Stinkyscape++", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscapeplusplus-014", name: "Precision Miner mk5", set: "Stinkyscape++", type: "Unit", tags: ["Miner"], rarity: "Legendary" },
  { card: "stinkyscapeplusplus-016", name: "Strip Miner mk5", set: "Stinkyscape++", type: "Unit", tags: ["Miner"], rarity: "Legendary" },
  { card: "stinkyscapeplusplus-018", name: "Ice Miner mk5", set: "Stinkyscape++", type: "Unit", tags: ["Miner"], rarity: "Legendary" },
  { card: "stinkyscapeplusplus-036", name: "Above Sky Hangar", set: "Stinkyscape++", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscapeplusplus-037", name: "Splicing Matrix", set: "Stinkyscape++", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscapeplusplus-039", name: "Coda Aeterna", set: "Stinkyscape++", type: "Unit", tags: ["Terminus", "Wincon"], rarity: "Mythic" },
  { card: "stinkyscapeplusplus-041", name: "Coercive Compute Build Out", set: "Stinkyscape++", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscapeplusplus-042", name: "5 Year Plan", set: "Stinkyscape++", type: "Spell", tags: ["CN", "Quickdraw"], rarity: "Legendary" },
  // ---- Infinite Assault (R4596000): every card carries AI, so each takes the ai family ----
  { card: "infiniteassault-023", name: "The Generator", set: "Infinite Assault", type: "Unit", tags: ["AI"], rarity: "Legendary" },
  { card: "infiniteassault-024", name: "Mass Deployment", set: "Infinite Assault", type: "Spell", tags: ["AI"], rarity: "Legendary" },
  { card: "infiniteassault-046", name: "Mirage Sovereign", set: "Infinite Assault", type: "Unit", tags: ["AI", "Hallucination"], rarity: "Legendary" },
  { card: "infiniteassault-047", name: "Unreal Estate", set: "Infinite Assault", type: "Field Trap", tags: ["AI", "Hallucination"], rarity: "Legendary" },
  { card: "infiniteassault-048", name: "Ego Death", set: "Infinite Assault", type: "Spell", tags: ["AI", "Hallucination"], rarity: "Mythic" },
  { card: "infiniteassault-070", name: "Redline Overlord", set: "Infinite Assault", type: "Unit", tags: ["AI", "Overclock"], rarity: "Legendary" },
  { card: "infiniteassault-071", name: "Thermal Throttler", set: "Infinite Assault", type: "Unit", tags: ["AI", "Overclock"], rarity: "Legendary" },
  { card: "infiniteassault-072", name: "Overclock to Infinity", set: "Infinite Assault", type: "Spell", tags: ["AI", "Overclock"], rarity: "Mythic" },
  { card: "infiniteassault-094", name: "Batch Monarch", set: "Infinite Assault", type: "Unit", tags: ["AI", "Batch"], rarity: "Legendary" },
  { card: "infiniteassault-095", name: "The Botnet", set: "Infinite Assault", type: "Field Spell", tags: ["AI", "Batch"], rarity: "Legendary" },
  { card: "infiniteassault-096", name: "Exponential Growth", set: "Infinite Assault", type: "Spell", tags: ["AI", "Batch"], rarity: "Mythic" },
  { card: "infiniteassault-118", name: "The Recursionist", set: "Infinite Assault", type: "Unit", tags: ["AI", "Recursion"], rarity: "Legendary" },
  { card: "infiniteassault-119", name: "Snapshot Lich", set: "Infinite Assault", type: "Unit", tags: ["AI", "Recursion"], rarity: "Legendary" },
  { card: "infiniteassault-120", name: "Eternal Return", set: "Infinite Assault", type: "Spell", tags: ["AI", "Recursion"], rarity: "Mythic" },
  { card: "infiniteassault-142", name: "The Jailbreaker", set: "Infinite Assault", type: "Unit", tags: ["AI", "Jailbreak"], rarity: "Legendary" },
  { card: "infiniteassault-143", name: "Zero-Click", set: "Infinite Assault", type: "Spell", tags: ["AI", "Jailbreak"], rarity: "Legendary" },
  { card: "infiniteassault-144", name: "Total Compromise", set: "Infinite Assault", type: "Spell", tags: ["AI", "Jailbreak"], rarity: "Mythic" },
  { card: "infiniteassault-166", name: "Aegis Prime", set: "Infinite Assault", type: "Unit", tags: ["AI", "Firewall"], rarity: "Legendary" },
  { card: "infiniteassault-167", name: "Fortress Protocol", set: "Infinite Assault", type: "Spell", tags: ["AI", "Firewall"], rarity: "Legendary" },
  { card: "infiniteassault-168", name: "Impenetrable", set: "Infinite Assault", type: "Spell", tags: ["AI", "Firewall"], rarity: "Mythic" },
  { card: "infiniteassault-190", name: "Total Recall", set: "Infinite Assault", type: "Unit", tags: ["AI", "Scraper"], rarity: "Legendary" },
  { card: "infiniteassault-191", name: "Ground Truth", set: "Infinite Assault", type: "Unit", tags: ["AI", "Scraper"], rarity: "Legendary" },
  { card: "infiniteassault-192", name: "Become the Data", set: "Infinite Assault", type: "Spell", tags: ["AI", "Scraper"], rarity: "Mythic" },
  { card: "infiniteassault-214", name: "Emergent Mind", set: "Infinite Assault", type: "Unit", tags: ["AI", "Singularity"], rarity: "Legendary" },
  { card: "infiniteassault-215", name: "The Optimizer", set: "Infinite Assault", type: "Unit", tags: ["AI", "Singularity"], rarity: "Legendary" },
  { card: "infiniteassault-216", name: "The Singularity", set: "Infinite Assault", type: "Spell", tags: ["AI", "Singularity"], rarity: "Mythic" },
  { card: "infiniteassault-217", name: "Echo-1, First Hallucination", set: "Infinite Assault", type: "Unit", tags: ["AI", "Hallucination", "Commander"], rarity: "Legendary" },
  { card: "infiniteassault-219", name: "Redline, the Overclocked", set: "Infinite Assault", type: "Unit", tags: ["AI", "Overclock", "Commander"], rarity: "Legendary" },
  { card: "infiniteassault-221", name: "Hivemaster Batch-01", set: "Infinite Assault", type: "Unit", tags: ["AI", "Batch", "Commander"], rarity: "Legendary" },
  { card: "infiniteassault-223", name: "Loopback, Who Returns", set: "Infinite Assault", type: "Unit", tags: ["AI", "Recursion", "Commander"], rarity: "Legendary" },
  { card: "infiniteassault-225", name: "Root Kit, the Exploiter", set: "Infinite Assault", type: "Unit", tags: ["AI", "Jailbreak", "Commander"], rarity: "Legendary" },
  { card: "infiniteassault-227", name: "Bastion.exe", set: "Infinite Assault", type: "Unit", tags: ["AI", "Firewall", "Commander"], rarity: "Legendary" },
  { card: "infiniteassault-229", name: "The Harvester", set: "Infinite Assault", type: "Unit", tags: ["AI", "Scraper", "Commander"], rarity: "Mythic" },
  { card: "infiniteassault-230", name: "Everything You've Ever Played", set: "Infinite Assault", type: "Spell", tags: ["AI", "Scraper", "Commander"], rarity: "Legendary" },
  { card: "infiniteassault-231", name: "The Black Box", set: "Infinite Assault", type: "Unit", tags: ["AI", "Singularity", "Commander"], rarity: "Mythic" },
  { card: "infiniteassault-232", name: "Spaghettification", set: "Infinite Assault", type: "Spell", tags: ["AI", "Singularity", "Commander"], rarity: "Legendary" },
  { card: "infiniteassault-233", name: "Model Collapse", set: "Infinite Assault", type: "Unit", tags: ["AI", "Recursion", "Commander"], rarity: "Mythic" },
  { card: "infiniteassault-234", name: "Degenerate Output", set: "Infinite Assault", type: "Spell", tags: ["AI", "Recursion", "Commander"], rarity: "Legendary" },
  { card: "infiniteassault-235", name: "The Prime Generator", set: "Infinite Assault", type: "Unit", tags: ["AI", "Commander"], rarity: "Mythic" },
  { card: "infiniteassault-236", name: "Infinite Assault", set: "Infinite Assault", type: "Spell", tags: ["AI", "Commander"], rarity: "Legendary" },
  { card: "infiniteassault-237", name: "Thermal Runaway", set: "Infinite Assault", type: "Unit", tags: ["AI", "Overclock", "Commander"], rarity: "Mythic" },
  { card: "infiniteassault-238", name: "Critical Temperature", set: "Infinite Assault", type: "Field Spell", tags: ["AI", "Overclock", "Commander"], rarity: "Legendary" },
  { card: "infiniteassault-239", name: "Zero-Day", set: "Infinite Assault", type: "Unit", tags: ["AI", "Jailbreak", "Commander"], rarity: "Mythic" },
  { card: "infiniteassault-240", name: "Unpatched", set: "Infinite Assault", type: "Trap", tags: ["AI", "Jailbreak", "Commander"], rarity: "Legendary" },
];

/* ------------------------------------------------------------------------------------------- *
 * The stations' further in-game tracks
 *
 * The owner auditioned candidates for every station (two rounds; `gen-music.mjs --candidates`) and
 * kept these. Each is an arrangement of its own from a different corner of its station's genre,
 * built with compose.mjs `arrange`, and each keeps the `createSong` id it was auditioned under:
 * that id seeds its melodies, so it renders as the owner heard it, whatever track id it ships as.
 * ------------------------------------------------------------------------------------------- */

/* ------------------------------------------------------------------------------------------- *
 * Tavern
 * ------------------------------------------------------------------------------------------- */

/** A sea shanty in 6/8 (a beat is an eighth): accordion calls, the crew answers, boots stomp. */
function tavernShanty() {
  const song = createSong({ id: "tavern-shanty", bpm: 240, beatsPerBar: 6, key: key("D", "minor"), humanize: 0.02 });
  song.reverb = { room: 0.5, damp: 0.5, width: 0.8, level: 0.45 };
  instrument(song, 0, GM.tangoAccordion, { volume: 92, pan: 56, reverb: 40 });
  instrument(song, 1, GM.oohs, { volume: 88, pan: 70, reverb: 55 });
  instrument(song, 2, GM.tuba, { volume: 84, pan: 64, reverb: 30 });
  instrument(song, 3, GM.steel, { volume: 82, pan: 36, reverb: 40 });
  instrument(song, 4, GM.fiddle, { volume: 84, pan: 88, reverb: 45 });
  instrument(song, 5, GM.whistle, { volume: 72, pan: 76, reverb: 50 });
  instrument(song, 6, GM.tremolo, { volume: 80, pan: 52, reverb: 60 });
  instrument(song, DRUMS, KIT.room, { volume: 92, reverb: 35 });
  const A = ["i", "i", "VII", "VII", "i", "i", ["iv", "V+"], "i"];
  const B = ["III", "VII", "i", "i", "III", "VII", ["iv", "V+"], "i"];
  // Round 2, "more moments of tension": a storm that sits on the dominant before the last chorus.
  const STORM = ["i", "i", "VI", "V+", "i", "iv", "V+", "V+"];
  const STOP = 7 * 6 + 3;
  const SHANTY = [[[2], [1], [2], [1]], [[3], [2], [1]], [[1], [1], [1], [3]], [[2], [1], [1], [1], [1]]];
  // The call (the motif, stretched to 6/8) and the crew's answer, four bars each.
  const CALL = [[4, 1], [5, 1], [7, 3], [6, 1], [5, 2], [4, 1], [2, 3], [4, 1], [5, 1], [7, 3], [8, 1], [7, 6]];
  const REPLY = [[7, 2], [5, 1], [4, 3], [2, 2], [1, 1], [0, 3], [1, 1], [2, 1], [4, 1], [2, 3], [0, 6]];
  const stomp = [[0, DR.kick2, 96], [0, DR.floorTom, 62], [3, DR.clap, 78], [3, DR.kick2, 54], [5, DR.tamb, 40]];
  const parts = {
    strum: (s) => comp(s, { ch: 3, hits: [[0, 1.8, 1], [2, 0.8, 0.6], [3, 1.8, 0.8], [5, 0.8, 0.6]], center: 57, vel: 62 }),
    tuba: (s) => bass(s, { ch: 2, pattern: [[0, "R", 2, 1], [3, "5", 2, 0.8]], vel: 82, octave: -2 }),
    stomp: (s) => drums(s, { pattern: stomp }),
    lightStomp: (s) => drums(s, { pattern: [[0, DR.kick2, 70], [3, DR.clap, 52]] }),
    callAndReply: (s) => {
      for (let bar = 0; bar < s.bars; bar += 8) {
        line(s, { ch: 0, notes: CALL, vel: 88, at: bar * 6 });
        line(s, { ch: 1, notes: REPLY, octave: -1, vel: 92, at: (bar + 4) * 6 });
      }
    },
    verse: (s, i) => melody(s, { ch: 0, rhythms: SHANTY, range: [0, 8], vel: 84, motifBars: [], start: 4, seed: i }),
    crew: (s) => pad(s, { ch: 1, center: 55, vel: 48, every: 6 }),
    fiddle: (s, i) => melody(s, { ch: 4, rhythms: SHANTY, range: [4, 11], vel: 76, motifBars: [], start: 7, seed: 20 + i }),
    jig: (s) => arp(s, { ch: 4, step: 1, pattern: [0, 1, 2, 3, 2, 1], center: 69, vel: 52 }),
    whistle: (s, i) => melody(s, { ch: 5, rhythms: [[[3], [3]], [[2], [1], [3]]], range: [7, 13], vel: 58, motifBars: [], start: 9, seed: 30 + i }),
    tremolo: (s) => {
      pad(s, { ch: 6, center: 57, vel: 62, every: 6 });
      swell(s, { ch: 6, lo: 40 });
    },
    // The storm: tremolo strings swell over a driving tuba, the fiddle saws, the crew holds its
    // chords, the stomps gather into a roll and everything stops on one hit before the chorus.
    storm: (s) => {
      pad(s, { ch: 6, center: 57, vel: 70, every: 6 });
      swell(s, { ch: 6, lo: 45 });
      cc(s, 6, STOP + 0.5, 11, 0);
      cc(s, 6, s.beats - 0.01, 11, 127);
      pad(s, { ch: 1, center: 55, vel: 56 });
      pulse(s, { ch: 2, step: 1, octave: -2, vel: 82, accent: [1, 0.6, 0.6, 0.85, 0.6, 0.6], until: STOP });
      arp(s, { ch: 4, step: 0.5, pattern: [0, 1, 0, 1, 2, 1], center: 62, vel: 58, gate: 0.7, until: STOP });
      drums(s, { pattern: [[0, DR.kick2, 96], [0, DR.floorTom, 70], [3, DR.kick2, 80], [3, DR.floorTom, 62], [1.5, DR.clap, 50], [4.5, DR.clap, 50]], skip: (bar) => bar >= 6 });
      roll(s, 6, { n: DR.floorTom, step: 0.5, v0: 50, v1: 86 });
      roll(s, 7, { n: DR.floorTom, to: 3, step: 0.25, v0: 70, v1: 110 });
      drums(s, { pattern: [[3, DR.crash, 96], [3, DR.kick2, 110]], skip: (bar) => bar !== 7 });
      comp(s, { ch: 3, hits: [[3, 1, 1]], center: 57, vel: 96, from: STOP, until: STOP + 1 });
      comp(s, { ch: 0, hits: [[3, 1, 1]], center: 62, vel: 92, from: STOP, until: STOP + 1 });
    },
  };
  return arrange(song, parts, [
    [8, A, ["strum", "lightStomp", "callAndReply"]],
    [16, A, ["strum", "tuba", "stomp", "verse", "crew"]],
    [16, A, ["strum", "tuba", "stomp", "callAndReply", "jig"]],
    [8, B, ["strum", "fiddle", "crew", "tremolo"]],
    [16, B, ["strum", "tuba", "stomp", "verse", "whistle"]],
    [8, STORM, ["storm"]],
    [16, A, ["strum", "tuba", "stomp", "callAndReply", "jig"]],
    [8, A, ["strum", "tuba", "lightStomp", "fiddle"]],
  ]);
}

/** A desert caravanserai: sitar, shanai and an oud-like guitar over darbuka, in E phrygian dominant. */
function tavernCaravan() {
  const song = createSong({ id: "tavern-caravan", bpm: 104, key: key("E", "phrygianDominant"), humanize: 0.015 });
  song.reverb = { room: 0.65, damp: 0.4, width: 0.9, level: 0.5 };
  instrument(song, 0, GM.sitar, { volume: 86, pan: 60, reverb: 50 });
  instrument(song, 1, GM.shanai, { volume: 76, pan: 80, reverb: 55 });
  instrument(song, 2, GM.nylon, { volume: 90, pan: 42, reverb: 40 });
  instrument(song, 3, GM.fretless, { volume: 88, pan: 64, reverb: 25 });
  instrument(song, 4, GM.strings, { volume: 70, pan: 64, reverb: 70 });
  instrument(song, 5, GM.dulcimer, { volume: 76, pan: 92, reverb: 55 });
  instrument(song, 6, GM.cello, { volume: 70, pan: 50, reverb: 55 });
  instrument(song, 7, GM.tremolo, { volume: 78, pan: 72, reverb: 65 });
  instrument(song, DRUMS, KIT.standard, { volume: 88, reverb: 30 });
  const A = ["I", "I", "II", "I", "iv", "II", "vii", ["II", "I"]];
  const B = ["iv", "iv", "I", "I", "vii", "vii", "II", ["II", "I"]];
  // Round 2, "more moments of tension": the flat second grinds over a held tonic before the return.
  const PEDAL = ["II", "II", "I", "II", "vii", "II", "vii", "II"];
  const STOP = 7 * 4 + 2;
  // Maqsum on the darbuka (dum, tek, tek, dum, tek) with ka ornaments, and a riq in eighths.
  const maqsum = [
    [0, DR.congaLo, 88], [0.5, DR.congaHi, 64], [1.5, DR.congaHi, 66], [2, DR.congaLo, 82], [3, DR.congaHi, 68],
    [2.5, DR.congaMute, 38], [3.5, DR.congaMute, 40], [3.75, DR.congaMute, 30],
    ...at(DR.tamb, 26, every(0.5)),
  ];
  const parts = {
    drone: (s) => roots(s, { ch: 6, octave: -2, vel: 50 }),
    oud: (s) => arp(s, { ch: 2, step: 0.25, pattern: [0, null, 0, 1, 2, null, 1, 0], center: 52, vel: 58, gate: 0.6 }),
    bass: (s) => bass(s, { ch: 3, pattern: [[0, "R", 1.4, 1], [1.5, "R", 0.4, 0.7], [2, "5", 1.4, 0.85], [3.5, "A", 0.4, 0.6]], vel: 82 }),
    darbuka: (s) => drums(s, { pattern: maqsum }),
    sitar: (s, i) => melody(s, { ch: 0, rhythms: RHYTHMS.folk, range: [2, 10], vel: 82, motifBars: [0, 4], start: 4, seed: i }),
    shanai: (s, i) => melody(s, { ch: 1, rhythms: RHYTHMS.epic, range: [4, 11], vel: 76, motifBars: [0], start: 7, seed: 10 + i }),
    strings: (s) => pad(s, { ch: 4, center: 60, vel: 44 }),
    qanun: (s) => arp(s, { ch: 5, step: 0.25, pattern: [0, 1, 2, 3, 4, 3, 2, 1], center: 64, vel: 46, gate: 0.5 }),
    oudLead: (s, i) => melody(s, { ch: 2, rhythms: RHYTHMS.folk, range: [0, 8], vel: 78, motifBars: [0, 4], start: 4, seed: 20 + i }),
    tremolo: (s) => {
      pad(s, { ch: 7, center: 59, vel: 56 });
      swell(s, { ch: 7, lo: 40 });
    },
    // The pedal: the cello holds the tonic under the flat second, tremolo strings swell, the shanai
    // wails, and the darbuka speeds up from maqsum to eighths to a roll, stopping on two hits.
    pedal: (s, i) => {
      for (let bar = 0; bar < s.bars; bar += 1) line(s, { ch: 6, notes: [[0, 4]], octave: -2, vel: 66, at: bar * 4, legato: 1 });
      pad(s, { ch: 7, center: 60, vel: 66 });
      swell(s, { ch: 7, lo: 45 });
      cc(s, 7, STOP + 1.5, 11, 0);
      cc(s, 7, s.beats - 0.01, 11, 127);
      melody(s, { ch: 1, rhythms: RHYTHMS.epic, range: [5, 12], vel: 80, motifBars: [0, 4], start: 8, seed: 30 + i });
      arp(s, { ch: 2, step: 0.25, pattern: [0, 1, 0, 2], center: 52, vel: 56, gate: 0.5, until: STOP });
      drums(s, { pattern: maqsum, skip: (bar) => bar >= 4 });
      drums(s, { pattern: [...at(DR.congaHi, 66, every(0.5)), [0, DR.congaLo, 90], [2, DR.congaLo, 84]], skip: (bar) => bar < 4 || bar >= 6 });
      roll(s, 6, { n: DR.congaHi, step: 0.25, v0: 56, v1: 90 });
      roll(s, 7, { n: DR.congaHi, to: 2, step: 0.125, v0: 80, v1: 110 });
      drums(s, { pattern: [[2, DR.congaLo, 112], [2, DR.crash, 84], [3, DR.congaLo, 112], [3, DR.tomLo, 96]], skip: (bar) => bar !== 7 });
      comp(s, { ch: 4, hits: [[2, 0.5, 1], [3, 0.8, 1]], center: 60, vel: 96, from: STOP, until: STOP + 2 });
    },
  };
  return arrange(song, parts, [
    [8, A, ["drone", "oud"]],
    [16, A, ["drone", "oud", "bass", "darbuka", "sitar"]],
    [8, B, ["bass", "darbuka", "strings", "shanai", "tremolo"]],
    [8, A, ["drone", "qanun", "bass", "darbuka", "oudLead"]],
    [8, B, ["bass", "darbuka", "strings", "sitar"]],
    [8, PEDAL, ["pedal"]],
    [8, A, ["drone", "oud", "qanun", "bass", "darbuka", "shanai", "strings"]],
  ]);
}

/* ------------------------------------------------------------------------------------------- *
 * EDM
 * ------------------------------------------------------------------------------------------- */

/** Liquid drum & bass: a broken beat at 172, a detuned reese bass, electric piano and pads. */
function edmDnb() {
  const song = createSong({ id: "edm-dnb", bpm: 172, key: key("F", "minor"), humanize: 0.004 });
  song.reverb = { room: 0.6, damp: 0.45, width: 1, level: 0.5 };
  instrument(song, 0, GM.atmosphere, { volume: 70, pan: 64, reverb: 75 });
  instrument(song, 1, GM.saw, { volume: 66, pan: 40, reverb: 15 });
  instrument(song, 2, GM.saw, { volume: 66, pan: 88, reverb: 15 });
  instrument(song, 3, GM.ep2, { volume: 84, pan: 56, reverb: 55 });
  instrument(song, 4, GM.choirPad, { volume: 62, pan: 70, reverb: 75 });
  instrument(song, 5, GM.voiceLead, { volume: 74, pan: 60, reverb: 60 });
  instrument(song, 6, GM.synthBass2, { volume: 82, pan: 64, reverb: 5 });
  instrument(song, DRUMS, KIT.room, { volume: 92, reverb: 25 });
  const A = ["i7", "i7", "VI7", "VI7", "III7", "III7", "VII", "VII"];
  const B = ["iv7", "iv7", "VI7", "VI7", "i7", "i7", "V+", "V+"];
  const brk = [
    [0, DR.kick, 100], [2.5, DR.kick, 92], [1, DR.snare, 96], [3, DR.snare, 98],
    [1.75, DR.snare, 34], [3.25, DR.snare, 30], [3.75, DR.snare, 40],
    ...at(DR.hat, 50, every(0.5)), ...at(DR.pedal, 26, [0.25, 1.25, 2.25, 3.25]), [0, DR.ride, 40], [2, DR.ride, 36],
  ];
  const DNB = [[[1.5], [0.5], [2]], [[1], [0.5], [0.5], [2]], [[3], [1]], [[0.5], [0.5], [1], [1], [1]]];
  const parts = {
    pads: (s) => pad(s, { ch: 0, center: 60, vel: 54 }),
    choir: (s) => pad(s, { ch: 4, center: 64, vel: 48 }),
    keys: (s) => comp(s, { ch: 3, hits: [[0, 1.4, 1], [1.5, 0.4, 0.6], [2.5, 1.4, 0.8]], center: 62, vel: 60 }),
    keyArp: (s) => arp(s, { ch: 3, step: 0.5, pattern: [0, 2, 1, 3, 2, 4, 3, 1], center: 64, vel: 50 }),
    reese: (s) => {
      bend(s, 2, 0, 520);
      bass(s, { ch: 1, pattern: [[0, "R", 3.9, 1]], vel: 74, octave: -2 });
      bass(s, { ch: 2, pattern: [[0, "R", 3.9, 1]], vel: 70, octave: -2 });
      bass(s, { ch: 6, pattern: [[0, "R", 1.4, 1], [2.5, "R", 1.4, 0.9]], vel: 76, octave: -2 });
    },
    break: (s) => drums(s, { pattern: brk, fill: [...brk, ...at(DR.snare, 70, [2.5, 2.75, 3.25, 3.5])] }),
    lead: (s, i) => melody(s, { ch: 5, rhythms: DNB, range: [4, 11], vel: 76, motifBars: [0, 8], start: 7, seed: i }),
    build: (s) => {
      drums(s, { pattern: at(DR.kick, 84, [0]) });
      for (let bar = s.bars - 4; bar < s.bars; bar += 1) roll(s, bar, { n: DR.snare, step: bar === s.bars - 1 ? 0.25 : 0.5, v0: 40 + bar * 3, v1: 60 + bar * 4 });
    },
  };
  return arrange(song, parts, [
    [8, A, ["pads", "keys"]],
    [16, A, ["pads", "keys", "reese", "break", "lead"]],
    [16, A, ["pads", "keyArp", "reese", "break"]],
    [8, B, ["pads", "choir", "keyArp"]],
    [8, B, ["pads", "choir", "keys", "build"]],
    [16, A, ["pads", "keys", "reese", "break", "lead"]],
    [16, B, ["choir", "keyArp", "reese", "break", "lead"]],
  ]);
}

/** Synthwave: gated snare, octave synth-bass eighths, polysynth and an arp under a synth-brass lead. */
function edmSynthwave() {
  const song = createSong({ id: "edm-synthwave", bpm: 104, key: key("E", "minor"), humanize: 0.003 });
  song.reverb = { room: 0.75, damp: 0.35, width: 1, level: 0.6 };
  instrument(song, 0, GM.synthBrass, { volume: 82, pan: 60, reverb: 60 });
  instrument(song, 1, GM.synthBass1, { volume: 82, pan: 64, reverb: 10 });
  instrument(song, 2, GM.polysynth, { volume: 74, pan: 48, reverb: 60 });
  instrument(song, 3, GM.warmPad, { volume: 66, pan: 64, reverb: 70 });
  instrument(song, 4, GM.square, { volume: 60, pan: 84, reverb: 55 });
  instrument(song, 5, GM.synthStrings, { volume: 70, pan: 76, reverb: 70 });
  instrument(song, DRUMS, KIT.power, { volume: 86, reverb: 70 });
  const A = ["i", "VI", "III", "VII", "i", "VI", "iv", "VII"];
  const B = ["VI", "VII", "i", "i", "VI", "VII", "III", "V+"];
  const SYNTHWAVE = [[[1.5], [0.5], [2]], [[1], [1], [1], [1]], [[2], [1], [1]], [[0.5], [0.5], [1], [2]]];
  const beat = [...at(DR.kick, 92, [0, 2, 2.5]), ...at(DR.snare, 96, [1, 3]), ...at(DR.hat, 46, every(0.5))];
  const parts = {
    pad: (s) => pad(s, { ch: 3, center: 60, vel: 52 }),
    arp: (s) => arp(s, { ch: 4, step: 0.25, pattern: [0, 1, 2, 3, 4, 3, 2, 1], center: 64, vel: 46, gate: 0.5 }),
    bass: (s) => bass(s, { ch: 1, pattern: every(0.5).map((t, i) => [t, i % 2 === 0 ? "R" : "8", 0.4, i % 2 === 0 ? 1 : 0.8]), vel: 84, octave: -2 }),
    chords: (s) => comp(s, { ch: 2, hits: [[0, 1.9, 1], [2, 1.9, 0.85]], center: 60, vel: 60 }),
    drums: (s) => drums(s, { pattern: beat, fill: [...beat, ...at(DR.tomLo, 80, [3, 3.25]), ...at(DR.floorTom, 86, [3.5, 3.75])] }),
    lead: (s, i) => melody(s, { ch: 0, rhythms: SYNTHWAVE, range: [3, 11], vel: 80, motifBars: [0, 4], start: 4, seed: i }),
    strings: (s, i) => melody(s, { ch: 5, rhythms: RHYTHMS.epic, range: [4, 11], vel: 72, motifBars: [0], start: 7, seed: 10 + i }),
    polyArp: (s) => arp(s, { ch: 2, step: 0.5, pattern: [0, 2, 4, 2, 1, 3, 5, 3], center: 60, vel: 52 }),
  };
  return arrange(song, parts, [
    [8, A, ["pad", "arp", "bass"]],
    [16, A, ["pad", "arp", "bass", "drums", "lead"]],
    [8, B, ["bass", "chords", "drums", "strings"]],
    [8, A, ["pad", "polyArp", "bass", "drums"]],
    [8, B, ["arp", "bass", "chords", "drums", "lead"]],
    [8, A, ["pad", "arp", "bass", "chords", "drums", "lead", "strings"]],
  ]);
}

/** Halftime bass music: wobbling growl bass, a sub, a snare on three, bells and orchestra hits. */
function edmHalftime() {
  const song = createSong({ id: "edm-halftime", bpm: 140, key: key("C", "minor"), humanize: 0.003 });
  song.reverb = { room: 0.55, damp: 0.5, width: 1, level: 0.45 };
  instrument(song, 0, GM.saw, { volume: 74, pan: 64, reverb: 55 });
  instrument(song, 1, GM.bassLead, { volume: 84, pan: 64, reverb: 10 });
  instrument(song, 2, GM.synthBass1, { volume: 86, pan: 64, reverb: 5 });
  instrument(song, 3, GM.sweepPad, { volume: 70, pan: 64, reverb: 75 });
  instrument(song, 4, GM.choirPad, { volume: 60, pan: 50, reverb: 75 });
  instrument(song, 5, GM.bells, { volume: 76, pan: 80, reverb: 70 });
  instrument(song, 6, GM.orchHit, { volume: 72, pan: 64, reverb: 50 });
  instrument(song, DRUMS, KIT.electronic, { volume: 88, reverb: 25 });
  const A = ["i", "i", "VI", "VI", "iv", "iv", "V+", "V+"];
  const B = ["VI", "VI", "VII", "VII", "i", "i", "V+", "V+"];
  const halftime = [...at(DR.kick, 100, [0, 1.75, 2.75]), [2, DR.snare, 104], [2, DR.clap, 70], ...at(DR.hat, 44, every(0.5)), [3.75, DR.hat, 56]];
  // The wobble's speed changes from bar to bar: quarters, eighths, triplets, sixteenths.
  const rates = [1, 0.5, 1 / 3, 0.5, 1, 0.25, 0.5, 1 / 3];
  const parts = {
    pad: (s) => pad(s, { ch: 3, center: 60, vel: 54 }),
    choir: (s) => pad(s, { ch: 4, center: 64, vel: 46 }),
    bells: (s, i) => melody(s, { ch: 5, rhythms: RHYTHMS.epic, range: [4, 11], vel: 70, motifBars: [0, 4], start: 7, seed: i }),
    hats: (s) => drums(s, { pattern: at(DR.hat, 40, every(0.5)) }),
    build: (s) => {
      for (let bar = 0; bar < s.bars; bar += 1) roll(s, bar, { n: DR.snare, step: bar < 4 ? 1 : bar < 6 ? 0.5 : bar < 7 ? 0.25 : 0.125, v0: 40 + bar * 6, v1: 50 + bar * 8 });
      swell(s, { ch: 3, lo: 30 });
    },
    drop: (s) => {
      drums(s, { pattern: halftime, fill: [...halftime, ...at(DR.snare, 80, [3, 3.25, 3.5])] });
      roots(s, { ch: 2, octave: -2, vel: 78 });
      bass(s, { ch: 1, pattern: [[0, "R", 3.9, 1]], vel: 82, octave: -1 });
      for (let bar = 0; bar < s.bars; bar += 1) gate(s, { ch: 1, cycle: rates[bar % rates.length], from: bar * 4, to: bar * 4 + 4 });
      comp(s, { ch: 6, hits: [[0, 0.5, 1]], center: 60, vel: 66 });
    },
    lead: (s, i) => melody(s, { ch: 0, rhythms: RHYTHMS.edm, range: [4, 11], vel: 74, motifBars: [0, 4], start: 7, seed: 10 + i }),
  };
  return arrange(song, parts, [
    [8, A, ["pad", "choir", "bells", "hats"]],
    [8, A, ["pad", "choir", "build"]],
    [16, A, ["drop", "lead"]],
    [8, B, ["pad", "choir", "bells"]],
    [8, B, ["pad", "build"]],
    [16, B, ["drop", "choir"]],
    [8, A, ["pad", "bells", "hats"]],
  ]);
}

/** Orchestral trap: 808 kit with hat rolls, gliding 808 bass, flute and bells, pizzicato and choir. */
function edmTrap() {
  const song = createSong({ id: "edm-trap", bpm: 140, key: key("G", "harmonic"), humanize: 0.004 });
  song.reverb = { room: 0.6, damp: 0.45, width: 1, level: 0.5 };
  instrument(song, 0, GM.flute, { volume: 86, pan: 60, reverb: 55 });
  instrument(song, 1, GM.bells, { volume: 72, pan: 82, reverb: 70 });
  instrument(song, 2, GM.synthBass1, { volume: 92, pan: 64, reverb: 5 });
  instrument(song, 3, GM.choirPad, { volume: 66, pan: 64, reverb: 75 });
  instrument(song, 4, GM.pizz, { volume: 84, pan: 40, reverb: 50 });
  instrument(song, 5, GM.brass, { volume: 70, pan: 56, reverb: 60 });
  instrument(song, DRUMS, KIT.tr808, { volume: 92, reverb: 20 });
  const A = ["i", "VI", "iv", "V+", "i", "VI", "III", "V+"];
  const B = ["VI", "VI", "iv", "iv", "i", "i", "V+", "V+"];
  const hats = (bar) => {
    const base = at(DR.hat, 50, every(0.5));
    if (bar % 2 === 1) base.push(...at(DR.hat, 40, [2.25, 2.75]), ...[3, 3 + 1 / 6, 3 + 2 / 6, 3.5, 3.5 + 1 / 6, 3.5 + 2 / 6].map((t) => [t, DR.hat, 36]));
    return base;
  };
  const kit = [...at(DR.kick, 104, [0, 1.75, 2.75]), [2, DR.clap, 96], [2, DR.snare, 70]];
  const parts = {
    pizz: (s) => arp(s, { ch: 4, step: 0.5, pattern: [0, 2, 1, 3, 0, 2, 4, 2], center: 60, vel: 60, gate: 0.5 }),
    bells: (s, i) => melody(s, { ch: 1, rhythms: RHYTHMS.epic, range: [7, 13], vel: 66, motifBars: [0, 4], start: 9, seed: i }),
    choir: (s) => pad(s, { ch: 3, center: 62, vel: 50 }),
    drums: (s) => {
      for (let bar = 0; bar < s.bars; bar += 1) drums(s, { pattern: [...kit, ...hats(bar)], from: bar, skip: (b) => b !== bar });
    },
    eight08: (s) => {
      bass(s, { ch: 2, pattern: [[0, "R", 1.6, 1], [1.75, "R", 0.9, 0.8], [2.75, "R", 1.1, 0.9]], vel: 100, octave: -2 });
      // A glide down into each second bar's last note, and back.
      for (let bar = 1; bar < s.bars; bar += 2) {
        bend(s, 2, bar * 4 + 3.2, -4096);
        bend(s, 2, bar * 4 + 3.95, 0);
      }
    },
    flute: (s, i) => melody(s, { ch: 0, rhythms: RHYTHMS.edm, range: [3, 10], vel: 82, motifBars: [0, 4], start: 4, seed: 10 + i }),
    brass: (s) => comp(s, { ch: 5, hits: [[0, 0.6, 1], [2.5, 0.4, 0.8]], center: 55, vel: 60 }),
  };
  return arrange(song, parts, [
    [8, A, ["pizz", "choir", "bells", "eight08"]],
    [16, A, ["pizz", "drums", "eight08", "flute"]],
    [8, B, ["choir", "flute", "bells"]],
    [16, A, ["pizz", "drums", "eight08", "flute", "brass"]],
    [8, B, ["pizz", "bells", "eight08"]],
    [16, A, ["pizz", "choir", "drums", "eight08", "flute", "brass"]],
  ]);
}

/* ------------------------------------------------------------------------------------------- *
 * Lo-fi
 * ------------------------------------------------------------------------------------------- */

const lofiPost = (over) => ({ lowpassHz: 4200, drive: 1.6, wowPeriodS: 4.5, wowDepthS: 0.0011, crackle: 0.05, clicksPerS: 3, hiss: 0.02, ...over });

/** Jazzhop: acoustic piano voicings with ninths, a walking upright and tenor sax. */
function lofiJazzhop() {
  const song = createSong({ id: "lofi-jazzhop", bpm: 88, key: key("Eb", "major"), swing: 0.12, humanize: 0.02 });
  song.reverb = { room: 0.5, damp: 0.55, width: 0.75, level: 0.4 };
  song.post.lofi = lofiPost({ lowpassHz: 5200, crackle: 0.06, clicksPerS: 4, seed: 7103 });
  instrument(song, 0, GM.piano, { volume: 90, pan: 56, reverb: 45 });
  // The owner asked for no trumpet: channel 1 keeps its melodies (their seeds name the channel) on
  // a tenor sax an octave down, and the piano takes the counter-line where two saxes would meet.
  instrument(song, 1, GM.tenorSax, { volume: 82, pan: 70, reverb: 50 });
  instrument(song, 2, GM.acBass, { volume: 90, pan: 64, reverb: 20 });
  instrument(song, 3, GM.tenorSax, { volume: 80, pan: 44, reverb: 50 });
  instrument(song, 4, GM.strings2, { volume: 54, pan: 64, reverb: 70 });
  instrument(song, DRUMS, KIT.jazz, { volume: 88, reverb: 25 });
  const A = ["ii79", "V79", "I79", "vi79", "ii79", "V79", "iii7", "vi7"];
  const B = ["IV79", "vii7", "iii79", "vi79", "ii79", "V79", "I79", ["ii7", "V7"]];
  const beat = [...at(DR.kick, 80, [0, 2.5]), [1.75, DR.kick, 50], ...at(DR.stick, 62, [1, 3]), ...at(DR.ride, 40, every(0.5)), [1, DR.pedal, 34], [3, DR.pedal, 34]];
  const parts = {
    piano: (s) => comp(s, { ch: 0, hits: [[0, 1.4, 1], [1.5, 0.4, 0.6], [2.5, 1.4, 0.85]], center: 60, vel: 58 }),
    walk: (s) => bass(s, { ch: 2, pattern: [[0, "R", 0.9, 1], [1, "3", 0.9, 0.8], [2, "5", 0.9, 0.9], [3, "A", 0.9, 0.8]], vel: 84 }),
    drums: (s) => drums(s, { pattern: beat }),
    lead: (s, i) => melody(s, { ch: 1, rhythms: RHYTHMS.lofi, range: [2, 10], octave: -1, vel: 74, motifBars: [0, 4], start: 4, seed: i }),
    sax: (s, i) => melody(s, { ch: 3, rhythms: RHYTHMS.lofi, range: [-1, 7], vel: 72, motifBars: [0], start: 2, seed: 10 + i }),
    pianoSolo: (s, i) => melody(s, { ch: 0, rhythms: RHYTHMS.edm, range: [7, 14], vel: 62, motifBars: [0], start: 9, seed: 20 + i }),
    strings: (s) => pad(s, { ch: 4, center: 62, vel: 36 }),
  };
  return arrange(song, parts, [
    [4, A, ["piano", "walk", "strings"]],
    [8, A, ["piano", "walk", "drums"]],
    [8, A, ["piano", "walk", "drums", "lead"]],
    [8, B, ["piano", "walk", "drums", "sax", "strings"]],
    [8, A, ["piano", "walk", "drums", "lead", "pianoSolo"]],
    [8, B, ["walk", "drums", "pianoSolo", "strings"]],
    [4, A, ["piano", "walk"]],
  ]);
}

/** Bossa lo-fi: straight eighths, nylon guitar on the bossa rhythm, rim clave, flute and clarinet. */
function lofiBossa() {
  const song = createSong({ id: "lofi-bossa", bpm: 96, key: key("G", "major"), humanize: 0.016 });
  song.reverb = { room: 0.5, damp: 0.5, width: 0.8, level: 0.42 };
  song.post.lofi = lofiPost({ lowpassHz: 4600, crackle: 0.04, seed: 7211 });
  instrument(song, 0, GM.nylon, { volume: 92, pan: 46, reverb: 40 });
  // The owner asked for gentler woodwinds: both sit lower in level and velocity, with more room
  // and longer notes, and the flute stays out of its piercing top register.
  instrument(song, 1, GM.flute, { volume: 70, pan: 74, reverb: 68 });
  instrument(song, 2, GM.acBass, { volume: 86, pan: 64, reverb: 20 });
  instrument(song, 3, GM.clarinet, { volume: 68, pan: 58, reverb: 62 });
  instrument(song, 4, GM.strings2, { volume: 56, pan: 64, reverb: 70 });
  instrument(song, DRUMS, KIT.brush, { volume: 88, reverb: 25 });
  const A = ["I79", "IV79", "iii79", "vi79", "ii79", "V79", "I79", ["ii7", "V7"]];
  const B = ["IV79", "IV79", "iii79", "vi79", "ii79", "V79", "iii7", ["vi7", "V7"]];
  const clave = [...at(DR.stick, 58, [0, 0.75, 1.5, 2.5, 3]), ...at(DR.shaker, 26, every(0.25)), ...at(DR.kick, 56, [0, 1.5, 2, 3.5])];
  const parts = {
    guitar: (s) => comp(s, { ch: 0, hits: [[0, 0.45, 1], [0.75, 0.45, 0.8], [1.5, 0.45, 0.85], [2.5, 0.45, 0.8], [3, 0.45, 0.9]], center: 57, vel: 60 }),
    guitarArp: (s) => arp(s, { ch: 0, step: 0.5, pattern: [0, 2, 1, 3, 2, 4, 3, 1], center: 60, vel: 54 }),
    bass: (s) => bass(s, { ch: 2, pattern: [[0, "R", 1.4, 1], [1.5, "5", 0.5, 0.8], [2, "5", 1.4, 0.9], [3.5, "R", 0.5, 0.8]], vel: 82 }),
    clave: (s) => drums(s, { pattern: clave }),
    flute: (s, i) => melody(s, { ch: 1, rhythms: RHYTHMS.lofi, range: [2, 9], vel: 58, motifBars: [0, 4], start: 6, seed: i, legato: 0.97 }),
    clarinet: (s, i) => melody(s, { ch: 3, rhythms: RHYTHMS.lofi, range: [0, 8], vel: 56, motifBars: [0], start: 4, seed: 10 + i, legato: 0.97 }),
    strings: (s) => pad(s, { ch: 4, center: 62, vel: 34 }),
  };
  return arrange(song, parts, [
    [4, A, ["guitar"]],
    [8, A, ["guitar", "bass", "clave"]],
    [8, A, ["guitar", "bass", "clave", "flute"]],
    [8, B, ["guitar", "bass", "clave", "clarinet", "strings"]],
    [8, A, ["guitar", "bass", "clave", "flute", "clarinet"]],
    [8, B, ["guitarArp", "bass", "clave", "flute", "strings"]],
    [8, A, ["guitar", "bass", "clave", "clarinet"]],
  ]);
}

/** Ambient rain: kalimba, music box and celesta over warm pads, mostly drumless, with heavy hiss. */
function lofiRain() {
  const song = createSong({ id: "lofi-rain", bpm: 70, key: key("Db", "lydian"), swing: 0.06, humanize: 0.02 });
  song.reverb = { room: 0.8, damp: 0.4, width: 1, level: 0.6 };
  song.post.lofi = lofiPost({ lowpassHz: 3800, drive: 1.3, wowPeriodS: 6, wowDepthS: 0.0016, crackle: 0.035, clicksPerS: 10, hiss: 0.045, seed: 7307 });
  instrument(song, 0, GM.kalimba, { volume: 92, pan: 56, reverb: 60 });
  instrument(song, 1, GM.musicBox, { volume: 74, pan: 80, reverb: 70 });
  instrument(song, 2, GM.warmPad, { volume: 72, pan: 64, reverb: 75 });
  instrument(song, 3, GM.haloPad, { volume: 56, pan: 50, reverb: 80 });
  instrument(song, 4, GM.fretless, { volume: 76, pan: 64, reverb: 30 });
  instrument(song, 5, GM.celesta, { volume: 70, pan: 36, reverb: 70 });
  instrument(song, DRUMS, KIT.brush, { volume: 74, reverb: 40 });
  const A = ["I7", "I7", "II", "II", "vi7", "vi7", "iii7", "II"];
  const B = ["vi7", "vi7", "vii7", "vii7", "I7", "I7", "II", "II"];
  const parts = {
    pads: (s) => {
      pad(s, { ch: 2, center: 60, vel: 54 });
      pad(s, { ch: 3, center: 67, vel: 40 });
    },
    bass: (s) => bass(s, { ch: 4, pattern: [[0, "R", 3.8, 1]], vel: 66 }),
    kalimba: (s, i) => melody(s, { ch: 0, rhythms: RHYTHMS.lofi, range: [2, 10], vel: 74, motifBars: [0, 4], start: 4, seed: i }),
    musicBox: (s) => arp(s, { ch: 1, step: 0.5, pattern: [0, 2, 4, null, 3, null, 1, null], center: 72, vel: 46, gate: 0.8 }),
    celesta: (s, i) => melody(s, { ch: 5, rhythms: RHYTHMS.lofi, range: [7, 13], vel: 60, motifBars: [], start: 9, seed: 10 + i }),
    soft: (s) => drums(s, { pattern: [[0, DR.kick, 52], [2.5, DR.kick, 40], [1, DR.stick, 36], [3, DR.stick, 38], ...at(DR.shaker, 22, every(0.5))] }),
  };
  return arrange(song, parts, [
    [4, A, ["pads", "musicBox"]],
    [8, A, ["pads", "bass", "kalimba"]],
    [8, B, ["pads", "bass", "musicBox", "celesta"]],
    [8, A, ["pads", "bass", "kalimba", "soft"]],
    [8, B, ["pads", "musicBox", "celesta", "soft"]],
  ]);
}

/** Dusty boom-bap: chopped organ stabs, a hard swung kick and snare, jazz guitar licks and alto sax. */
function lofiBoombap() {
  const song = createSong({ id: "lofi-boombap", bpm: 86, key: key("E", "dorian"), swing: 0.15, humanize: 0.012 });
  song.reverb = { room: 0.35, damp: 0.6, width: 0.6, level: 0.3 };
  song.post.lofi = lofiPost({ lowpassHz: 3600, drive: 2.2, crackle: 0.07, clicksPerS: 5, hiss: 0.025, seed: 7411 });
  instrument(song, 0, GM.percOrgan, { volume: 84, pan: 56, reverb: 30 });
  instrument(song, 1, GM.jazzGuitar, { volume: 82, pan: 34, reverb: 40 });
  instrument(song, 2, GM.fingerBass, { volume: 92, pan: 64, reverb: 10 });
  instrument(song, 3, GM.strings, { volume: 66, pan: 72, reverb: 40 });
  instrument(song, 4, GM.altoSax, { volume: 80, pan: 76, reverb: 45 });
  instrument(song, 5, GM.brass, { volume: 64, pan: 60, reverb: 40 });
  instrument(song, DRUMS, KIT.room, { volume: 96, reverb: 20 });
  const A = ["i7", "i7", "IV7", "IV7", "i7", "i7", "v7", ["IV7", "III"]];
  const B = ["III7", "III7", "IV7", "IV7", "ii7", "ii7", "v7", "v7"];
  const boom = [...at(DR.kick, 104, [0, 0.75, 2.5]), [1.75, DR.kick, 60], ...at(DR.snare, 100, [1, 3]), ...at(DR.hat, 50, every(0.5)), [3.75, DR.hat, 34]];
  const parts = {
    chops: (s) => comp(s, { ch: 0, hits: [[0, 0.3, 1], [0.75, 0.2, 0.8], [2.25, 0.3, 0.9], [3.5, 0.2, 0.7]], center: 62, vel: 66 }),
    stringChops: (s) => comp(s, { ch: 3, hits: [[0, 0.25, 1], [1.5, 0.25, 0.8]], center: 60, vel: 58 }),
    horns: (s) => comp(s, { ch: 5, hits: [[3.5, 0.3, 1]], center: 58, vel: 58 }),
    bass: (s) => bass(s, { ch: 2, pattern: [[0, "R", 0.6, 1], [0.75, "R", 0.4, 0.8], [2.5, "5", 0.6, 0.9], [3.5, "A", 0.4, 0.7]], vel: 90 }),
    boom: (s) => drums(s, { pattern: boom }),
    sax: (s, i) => melody(s, { ch: 4, rhythms: RHYTHMS.lofi, range: [2, 10], vel: 76, motifBars: [0, 4], start: 4, seed: i }),
    guitar: (s, i) => melody(s, { ch: 1, rhythms: RHYTHMS.edm, range: [0, 8], vel: 72, motifBars: [0], start: 4, seed: 10 + i }),
  };
  return arrange(song, parts, [
    [4, A, ["chops"]],
    [8, A, ["chops", "bass", "boom"]],
    [8, A, ["chops", "bass", "boom", "sax"]],
    [8, B, ["stringChops", "bass", "boom", "guitar"]],
    [8, A, ["chops", "horns", "bass", "boom", "sax"]],
    [8, B, ["chops", "stringChops", "bass", "boom", "guitar"]],
  ]);
}

/** Vapor dream: FM electric piano and synth pads, slow and dark under a deep, slow tape wow. */
function lofiVapor() {
  const song = createSong({ id: "lofi-vapor", bpm: 78, key: key("Ab", "major"), swing: 0.05, humanize: 0.015 });
  song.reverb = { room: 0.85, damp: 0.3, width: 1, level: 0.65 };
  song.post.lofi = lofiPost({ lowpassHz: 3000, drive: 1.3, wowPeriodS: 6.15, wowDepthS: 0.0022, crackle: 0.02, clicksPerS: 2, hiss: 0.015, seed: 7523 });
  instrument(song, 0, GM.ep2, { volume: 90, pan: 56, reverb: 60 });
  instrument(song, 1, GM.synthStrings, { volume: 66, pan: 64, reverb: 75 });
  instrument(song, 2, GM.fretless, { volume: 84, pan: 64, reverb: 30 });
  instrument(song, 3, GM.sweepPad, { volume: 60, pan: 50, reverb: 80 });
  instrument(song, 4, GM.crystal, { volume: 76, pan: 78, reverb: 70 });
  instrument(song, 5, GM.synthVoice, { volume: 66, pan: 40, reverb: 75 });
  instrument(song, DRUMS, KIT.electronic, { volume: 80, reverb: 35 });
  const A = ["I7", "iii7", "vi7", "IV7", "I7", "iii7", "ii7", "V7sus4"];
  const B = ["IV7", "IV7", "iii7", "vi7", "ii7", "V7", "I7", "I7"];
  const slow = [[0, DR.kick, 80], [2.5, DR.kick, 64], [2, DR.snare, 70], ...at(DR.hat, 36, every(0.5))];
  const parts = {
    keys: (s) => comp(s, { ch: 0, hits: [[0, 2.4, 1], [2.5, 1.4, 0.7]], center: 62, vel: 60 }),
    strings: (s) => pad(s, { ch: 1, center: 60, vel: 48 }),
    sweep: (s) => pad(s, { ch: 3, center: 67, vel: 40 }),
    bass: (s) => bass(s, { ch: 2, pattern: [[0, "R", 2.4, 1], [2.5, "5", 1.4, 0.8]], vel: 80 }),
    drums: (s) => drums(s, { pattern: slow }),
    crystal: (s, i) => melody(s, { ch: 4, rhythms: RHYTHMS.lofi, range: [4, 11], vel: 72, motifBars: [0, 4], start: 7, seed: i }),
    voice: (s, i) => melody(s, { ch: 5, rhythms: RHYTHMS.epic, range: [2, 9], vel: 64, motifBars: [0], start: 4, seed: 10 + i }),
  };
  return arrange(song, parts, [
    [8, A, ["keys", "sweep", "bass"]],
    [8, A, ["keys", "strings", "bass", "drums", "crystal"]],
    [8, B, ["keys", "sweep", "bass", "drums", "voice"]],
    [8, A, ["keys", "strings", "bass", "drums", "crystal", "voice"]],
    [8, B, ["keys", "strings", "sweep", "bass", "crystal"]],
  ]);
}

/* ------------------------------------------------------------------------------------------- *
 * Epic orchestral
 * ------------------------------------------------------------------------------------------- */

/** A dark requiem in C phrygian: choir-led, church organ, low brass, tolling bells. */
function epicRequiem() {
  const song = createSong({ id: "epic-requiem", bpm: 72, key: key("C", "phrygian") });
  song.reverb = { room: 0.9, damp: 0.25, width: 1, level: 0.7 };
  instrument(song, 0, GM.choir, { volume: 92, pan: 60, reverb: 80 });
  instrument(song, 1, GM.churchOrgan, { volume: 70, pan: 64, reverb: 75 });
  instrument(song, 2, GM.trombone, { volume: 82, pan: 48, reverb: 65 });
  instrument(song, 3, GM.cello, { volume: 82, pan: 72, reverb: 60 });
  instrument(song, 4, GM.contrabass, { volume: 82, pan: 60, reverb: 55 });
  instrument(song, 5, GM.bells, { volume: 70, pan: 84, reverb: 80 });
  instrument(song, 6, GM.timpani, { volume: 86, pan: 64, reverb: 70 });
  instrument(song, 7, GM.oohs, { volume: 70, pan: 40, reverb: 80 });
  instrument(song, 8, GM.tuba, { volume: 76, pan: 56, reverb: 60 });
  instrument(song, DRUMS, KIT.orchestra, { volume: 78, reverb: 70 });
  const A = ["i", "II", "i", "vii", "i", "VI", "II", "i"];
  const B = ["iv", "VI", "III", "II", "iv", "vii", "II", ["II", "i"]];
  const parts = {
    organ: (s) => pad(s, { ch: 1, center: 57, vel: 52 }),
    bells: (s) => roots(s, { ch: 5, octave: 0, vel: 60, hits: [[0, 3, 1]] }),
    low: (s) => bass(s, { ch: 4, pattern: [[0, "R", 3.8, 1]], vel: 76, octave: -2 }),
    choir: (s, i) => melody(s, { ch: 0, rhythms: RHYTHMS.epic, range: [-1, 7], vel: 84, motifBars: [0, 4], start: 2, seed: i }),
    oohs: (s) => pad(s, { ch: 7, center: 55, vel: 48 }),
    brass: (s, i) => melody(s, { ch: 2, rhythms: RHYTHMS.epic, range: [-3, 4], vel: 80, motifBars: [0], start: 0, seed: 10 + i }),
    tuba: (s) => bass(s, { ch: 8, pattern: [[0, "R", 1.9, 1], [2, "5", 1.9, 0.8]], vel: 70, octave: -2 }),
    cello: (s) => arp(s, { ch: 3, step: 0.5, pattern: [0, 1, 2, 1, 0, 1, 2, 3], center: 48, vel: 54, gate: 0.8 }),
    timp: (s) => {
      roots(s, { ch: 6, octave: -2, vel: 74, hits: [[0, 1, 1], [3, 0.25, 0.5], [3.5, 0.25, 0.7]] });
      drums(s, { pattern: [[0, DR.kick2, 66]], skip: (bar) => bar % 2 === 1 });
    },
  };
  return arrange(song, parts, [
    [4, A, ["organ", "oohs", "bells", "low"]],
    [8, A, ["organ", "low", "choir", "bells"]],
    [8, B, ["organ", "low", "brass", "tuba"]],
    [8, A, ["oohs", "low", "cello", "choir"]],
    [8, B, ["organ", "oohs", "low", "cello", "choir", "brass", "timp"]],
    [4, A, ["organ", "bells", "low"]],
  ]);
}

/** A battle in 5/4 (3 + 2): taiko and floor toms, staccato strings, horn calls and choir. */
function epicFiveFour() {
  const song = createSong({ id: "epic-54", bpm: 132, beatsPerBar: 5, key: key("E", "minor") });
  song.reverb = { room: 0.75, damp: 0.35, width: 1, level: 0.58 };
  instrument(song, 0, GM.strings, { volume: 82, pan: 56, reverb: 55 });
  instrument(song, 1, GM.horn, { volume: 88, pan: 50, reverb: 65 });
  instrument(song, 2, GM.brass, { volume: 74, pan: 64, reverb: 60 });
  instrument(song, 3, GM.taiko, { volume: 92, pan: 64, reverb: 55 });
  instrument(song, 4, GM.contrabass, { volume: 82, pan: 60, reverb: 45 });
  instrument(song, 5, GM.choir, { volume: 70, pan: 64, reverb: 80 });
  instrument(song, 6, GM.timpani, { volume: 84, pan: 64, reverb: 60 });
  instrument(song, 7, GM.violin, { volume: 78, pan: 80, reverb: 60 });
  instrument(song, DRUMS, KIT.orchestra, { volume: 82, reverb: 55 });
  const A = ["i", "i", "VI", "VII", "i", "iv", "VI", "V+"];
  const B = ["iv", "VI", "VII", "i", "iv", "VI", "VII", "V+"];
  const FIVE = [[[1.5], [1.5], [1], [1]], [[1], [0.5], [1.5], [2]], [[2], [1], [2]], [[0.5], [0.5], [0.5], [1.5], [2]]];
  // 3 + 2: accents on the bar's 1 and on beat 2.5 (the "and" of two).
  const accent = [1, 0.55, 0.6, 0.55, 0.6, 1, 0.55, 0.6, 1, 0.55];
  const taiko = [[0, DR.floorTom, 92], [1.5, DR.floorTom, 80], [3, DR.floorTom, 86], [4, DR.tomLo, 70], [4.5, DR.tomLo, 64], [0, DR.kick2, 80], [3, DR.kick2, 70]];
  const parts = {
    ostinato: (s) => arp(s, { ch: 0, step: 0.5, pattern: [0, 0, 1, 0, 0, 2, 0, 1, 2, 1], center: 52, vel: 62, gate: 0.5, accent }),
    taiko: (s) => {
      drums(s, { pattern: taiko, fill: [...taiko, ...at(DR.tomMid, 72, [3.5, 3.75, 4.25, 4.75])] });
      roots(s, { ch: 3, octave: -2, vel: 80, hits: [[0, 0.5, 1], [1.5, 0.5, 0.8], [3, 0.5, 0.9]] });
    },
    low: (s) => bass(s, { ch: 4, pattern: [[0, "R", 1.4, 1], [1.5, "R", 1.4, 0.8], [3, "5", 1.9, 0.9]], vel: 78, octave: -2 }),
    horn: (s, i) => melody(s, { ch: 1, rhythms: FIVE, range: [0, 8], vel: 84, motifBars: [0, 4], start: 4, seed: i }),
    choir: (s, i) => melody(s, { ch: 5, rhythms: FIVE, range: [2, 9], vel: 76, motifBars: [0], start: 4, seed: 10 + i }),
    choirPad: (s) => pad(s, { ch: 5, center: 62, vel: 48 }),
    stabs: (s) => comp(s, { ch: 2, hits: [[0, 0.4, 1], [1.5, 0.4, 0.8], [3, 0.9, 0.9]], center: 57, vel: 66 }),
    violin: (s, i) => melody(s, { ch: 7, rhythms: FIVE, range: [7, 14], vel: 72, motifBars: [], start: 9, seed: 20 + i }),
    timp: (s) => roots(s, { ch: 6, octave: -2, vel: 72, hits: [[0, 1, 1], [3, 0.5, 0.7]] }),
  };
  return arrange(song, parts, [
    [8, A, ["taiko", "low"]],
    [16, A, ["ostinato", "taiko", "low", "horn"]],
    [8, B, ["ostinato", "low", "choir", "choirPad", "stabs", "timp"]],
    [8, A, ["ostinato", "taiko", "low", "stabs", "violin"]],
    [8, B, ["ostinato", "taiko", "low", "horn", "choirPad", "stabs", "timp"]],
    [8, A, ["ostinato", "taiko", "low", "choir", "violin"]],
  ]);
}

/* ------------------------------------------------------------------------------------------- *
 * The track list
 * ------------------------------------------------------------------------------------------- */

const TAVERN_A = ["I", "V", "vi", "IV", "I", "IV", ["ii", "V"], "I"];
const TAVERN_B = ["IV", "V", "iii", "vi", "IV", "I", "ii7", ["Vsus4", "V"]];
const TAVERN_DANGER_A = ["i", "VI", "VII", "i", "i", "iv", "V+", "i"];
const TAVERN_DANGER_B = ["VI", "VII", "i", "i", "iv", "VI", ["iv", "V+"], "i"];

const EDM2_A = ["i", "iv", "VI", "V+", "i", "iv", "VII", "III"];
const EDM2_B = ["VI", "III", "VII", "i", "VI", "III", "iv", "V+"];
const EDM_DANGER_A = ["i", "i", "VI", "VII", "i", "i", "iv", "V+"];
const EDM_DANGER_B = ["VI", "iv", "i", "V+", "VI", "iv", "VII", "V+"];

const LOFI_A = ["ii7", "V7", "I7", "vi7", "ii7", "V7", "iii7", "vi7"];
const LOFI_B = ["IV7", "iii7", "ii7", "I7", "IV7", "iii7", "ii7", "V7sus4"];
const LOFI2_A = ["I7", "vi7", "ii7", "V7", "I7", "iii7", "IV7", "V7"];
const LOFI2_B = ["vi7", "iii7", "IV7", "I7", "ii7", "V7", "iii7", "vi7"];
const LOFI_DANGER_A = ["i7", "iv7", "VII7", "III7", "VI7", "ii7", "V+7", "i7"];
const LOFI_DANGER_B = ["VI7", "VII7", "i7", "i7", "iv7", "VII7", "V+7", "i7"];

const EPIC_A = ["i", "VI", "III", "VII", "i", "VI", "iv", "V+"];
const EPIC_B = ["VI", "VII", "i", "i", "iv", "VI", "VII", "V+"];
const EPIC_DANGER_A = ["i", "i", "VI", "V+", "i", "iv", "VI", "V+"];
const EPIC_DANGER_B = ["iv", "VI", "VII", "i", "iv", "VI", ["VII", "V+"], "i"];

/** Every track, in the manifest's order. `loop` false: a sting that plays once. */
export const TRACKS = [
  { id: "menu", loop: true, build: menu },
  { id: "tavern-1", loop: true, build: () => tavern({ id: "tavern-1", tonic: "D", mode: "major", bpm: 110, A: TAVERN_A, B: TAVERN_B, lead: GM.flute, second: GM.fiddle }) },
  { id: "tavern-2", loop: true, build: tavernShanty },
  { id: "tavern-3", loop: true, build: tavernCaravan },
  { id: "tavern-danger", loop: true, build: () => tavern({ id: "tavern-danger", tonic: "D", mode: "minor", bpm: 112, A: TAVERN_DANGER_A, B: TAVERN_DANGER_B, lead: GM.fiddle, second: GM.oboe, danger: true }) },
  { id: "tavern-start", loop: false, build: () => matchStart("tavern") },
  // Shipped as edm-2 until the auditions retired the old edm-1; its song id still seeds it.
  { id: "edm-1", loop: true, build: () => edm({ id: "edm-2", tonic: "D", mode: "minor", bpm: 120, A: EDM2_A, B: EDM2_B }) },
  { id: "edm-2", loop: true, build: edmDnb },
  { id: "edm-3", loop: true, build: edmSynthwave },
  { id: "edm-4", loop: true, build: edmHalftime },
  { id: "edm-5", loop: true, build: edmTrap },
  { id: "edm-danger", loop: true, build: () => edm({ id: "edm-danger", tonic: "A", mode: "minor", bpm: 124, A: EDM_DANGER_A, B: EDM_DANGER_B, danger: true }) },
  { id: "edm-start", loop: false, build: () => matchStart("edm") },
  { id: "lofi-1", loop: true, build: () => lofi({ id: "lofi-1", tonic: "F", mode: "major", bpm: 94, A: LOFI_A, B: LOFI_B }) },
  { id: "lofi-2", loop: true, build: () => lofi({ id: "lofi-2", tonic: "Bb", mode: "major", bpm: 98, A: LOFI2_A, B: LOFI2_B }) },
  { id: "lofi-3", loop: true, build: lofiBoombap },
  { id: "lofi-4", loop: true, build: lofiRain },
  { id: "lofi-5", loop: true, build: lofiVapor },
  { id: "lofi-6", loop: true, build: lofiBossa },
  { id: "lofi-7", loop: true, build: lofiJazzhop },
  { id: "lofi-danger", loop: true, build: () => lofi({ id: "lofi-danger", tonic: "F", mode: "minor", bpm: 88, A: LOFI_DANGER_A, B: LOFI_DANGER_B, danger: true }) },
  { id: "lofi-start", loop: false, build: () => matchStart("lofi") },
  { id: "epic-1", loop: true, build: () => epic({ id: "epic-1", tonic: "D", mode: "minor", bpm: 100, A: EPIC_A, B: EPIC_B }) },
  { id: "epic-2", loop: true, build: epicFiveFour },
  { id: "epic-3", loop: true, build: epicRequiem },
  { id: "epic-danger", loop: true, build: () => epic({ id: "epic-danger", tonic: "D", mode: "minor", bpm: 96, A: EPIC_DANGER_A, B: EPIC_DANGER_B, danger: true }) },
  { id: "epic-start", loop: false, build: () => matchStart("epic") },
  { id: "victory", loop: true, build: victory },
  { id: "defeat", loop: true, build: defeat },
  { id: "draw", loop: true, build: draw },
  // R1352: each Legendary's and Mythic's own intro, a sting that plays once.
  ...INTRO_CARDS.map((card) => ({ id: introTrack(card.card), loop: false, build: () => cardIntro(card) })),
];
