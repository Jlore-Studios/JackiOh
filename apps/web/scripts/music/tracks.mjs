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
// Every Legendary and Mythic card, tokens printed so included, has an intro of its own (R1352, R5827000,
// built in intros/): a few bars in its family's own idiom (R5825000 lists them), derived from the card
// and hand-tuned where it matters.

import {
  DR, DRUMS, GM, KIT, RHYTHMS,
  arp, arrange, at, bass, bend, cc, comp, createSong, drums, every, instrument, line, melody, pad, pulse, pump, roll, roots, section, sectionIn, swell, wobble as gate,
} from "./compose.mjs";
import { key } from "./theory.mjs";
import { BATTLEGROUNDS_TRACKS } from "./battlegrounds.mjs";
import { INTRO_TRACKS } from "./intros/index.mjs";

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
  // R9953000: the mode's own, which play nowhere else.
  ...BATTLEGROUNDS_TRACKS,
  // R1352: each Legendary's and Mythic's own intro, a sting that plays once.
  ...INTRO_TRACKS,
];
