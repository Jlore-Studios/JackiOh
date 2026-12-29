// Battlegrounds' own music (SPEC §10.11 "Battlegrounds", R9953000, R9953001): three tavern tunes, three
// fights and four stings, each tune written out by hand. None of it plays outside the mode.
//
// A TAVERN track is two stems of one tune that take each other's place: `house`, three choruses of a
// 16-bar tune, and `tense`, the same tune in the minor over a low pulse, for the last rounds.
//
// A FIGHT is five stems that play together, and the player opens them as the fight grows
// (apps/web/src/battlegrounds/fightMusic.ts): `pulse` (the ostinato and the stomps, alone at first),
// `drive` (bass, kit and chords), `theme`, `peak` (brass and everything loud) and `tense` (tremolo and a
// low pulse, for a close fight or a late round). `pulse`, `drive` and `tense` turn every 8 bars, and the
// harmony with them; `theme` and `peak` are 16 bars long. One bar of hits opens `pulse`.
//
// Every fight is in D, E or A minor and every sting on D, so a sting lands from any fight and leads into
// any tavern (G, D or A).

import { DR, DRUMS, GM, KIT, arp, at, bass, comp, createSong, drums, every, instrument, line, note, pad, pulse, roll, roots, section } from "./compose.mjs";
import { key } from "./theory.mjs";

/** A third of a beat: the eighth of 6/8 and 12/8, and a swung quaver's half. */
const T = 1 / 3;
const TAVERN_RMS_DB = -20;
/** A fight with every stem open. Its opening stem alone sits about 9 dB under it. */
const FIGHT_RMS_DB = -18;

/**
 * Each part's volume by its score and channel. The SoundFont's instruments lie as much as 25 dB apart, so these
 * are set from each part rendered alone: the lead, then what answers it, chords 6 or so dB under, the bass 8 and pads 11.
 */
const LEVELS = {
  "bg-tavern-1.house": { 0: 53, 1: 86, 2: 71, 3: 72, 4: 80, 5: 58, 6: 60, 7: 66, 9: 125 },
  "bg-tavern-1.tense": { 0: 54, 1: 93, 2: 75, 3: 63, 5: 74, 6: 70, 7: 118, 9: 122 },
  "bg-tavern-2.house": { 0: 63, 1: 83, 2: 84, 3: 78, 4: 73, 5: 76, 6: 93, 9: 116 },
  "bg-tavern-2.tense": { 0: 60, 1: 82, 2: 83, 3: 66, 4: 68, 5: 67, 6: 74, 9: 87 },
  "bg-tavern-3.house": { 0: 118, 1: 64, 2: 75, 3: 60, 4: 47, 5: 67, 6: 80, 9: 127 },
  "bg-tavern-3.tense": { 0: 102, 1: 66, 2: 81, 3: 60, 4: 48, 6: 59, 9: 90 },
  "bg-combat-1.pulse": { 1: 74, 9: 60, 10: 116 },
  "bg-combat-1.drive": { 2: 56, 3: 61, 9: 60 },
  "bg-combat-1.theme": { 0: 77, 3: 70, 7: 53 },
  "bg-combat-1.peak": { 4: 47, 6: 82, 8: 40, 9: 53 },
  "bg-combat-1.tense": { 5: 43, 9: 74, 10: 127 },
  "bg-combat-2.pulse": { 1: 96, 2: 61, 9: 127, 10: 127 },
  "bg-combat-2.drive": { 1: 83, 3: 63, 8: 76, 9: 62 },
  "bg-combat-2.theme": { 0: 45, 5: 50, 10: 58 },
  "bg-combat-2.peak": { 2: 44, 4: 49, 5: 41, 6: 50, 9: 69 },
  "bg-combat-2.tense": { 1: 69, 3: 113, 7: 40, 9: 84 },
  "bg-combat-3.pulse": { 1: 67, 9: 107, 10: 66 },
  "bg-combat-3.drive": { 2: 53, 3: 60, 9: 89 },
  "bg-combat-3.theme": { 0: 54, 4: 66 },
  "bg-combat-3.peak": { 5: 118, 6: 45, 8: 88, 9: 66 },
  "bg-combat-3.tense": { 2: 66, 7: 47, 9: 85, 10: 69 },
  "bg-won": { 0: 59, 1: 61, 2: 55, 3: 89, 4: 46, 8: 70, 9: 94, 11: 62 },
  "bg-lost": { 2: 67, 3: 119, 6: 62, 8: 84, 10: 87 },
  "bg-out": { 2: 65, 3: 100, 4: 64, 5: 63, 7: 55, 8: 69, 9: 110, 10: 77 },
  "bg-first": { 0: 58, 1: 65, 2: 58, 3: 97, 4: 58, 5: 66, 7: 54, 8: 76, 9: 98, 11: 72 },
};

/** Seats the band: `parts` is [channel, General MIDI program, pan, reverb]. */
function band(song, parts) {
  for (const [ch, program, pan, reverb] of parts) {
    const volume = LEVELS[song.id][ch];
    if (volume !== undefined) instrument(song, ch, program, { volume, pan, reverb });
  }
}

/** Lines written in thirds of a beat. */
const thirds = (notes) => notes.map(([degree, n, scale]) => (scale === undefined ? [degree, n * T] : [degree, n * T, scale]));
/** The same line, each note moved by `steps` of the scale. */
const moved = (notes, steps) => notes.map(([degree, ...rest]) => [degree === null ? null : degree + steps, ...rest]);
/** A line's first `beats` beats and the rest of it, cut between two notes. */
function halves(notes, beats) {
  let i = 0;
  for (let t = 0; t < beats - 1e-6; i += 1) t += notes[i][1];
  return [notes.slice(0, i), notes.slice(i)];
}
/** The last bar with a crescendo of `n`, for a section that leads somewhere. */
const gather = (s, n, from = 2, v1 = 84) => roll(s, s.bars - 1, { n, from, step: 0.25, v0: 34, v1 });

/* ------------------------------------------------------------------------------------------- *
 * The tavern
 * ------------------------------------------------------------------------------------------- */

const beatsOf = (notes) => notes.reduce((sum, [, beats]) => sum + beats, 0);

/** A line that has to fill its bars exactly, or the parts under it drift from it. */
function tune(name, bars, beatsPerBar, notes) {
  const beats = beatsOf(notes);
  if (Math.abs(beats - bars * beatsPerBar) > 1e-6) throw new Error(`${name}: ${beats} beats in ${bars} bars of ${beatsPerBar}`);
  return notes;
}

/* The Copper Kettle: G major, 4/4 at 100. The game's motif opens it. */
const KETTLE_A = ["I", "vi", "IV", "V", "I", "iii", ["IV", "V"], "I"];
const KETTLE_B = ["IV", "I", "ii7", "V", "vi", "iii", "IV", "V7"];
const KETTLE_MINOR = ["i", "VI", "iv", "V+", "i", "III", ["iv", "V+"], "i", "iv", "i", "VI", "V+", "i", "III", "iv", "V+"];
const KETTLE_TUNE_A = tune("kettle A", 8, 4, [
  [4, 0.5], [5, 0.5], [7, 1.5], [6, 0.5], [5, 0.5], [4, 0.5],
  [2, 1.5], [1, 0.5], [0, 2],
  [5, 0.5], [4, 0.5], [3, 1], [0, 1], [2, 0.5], [3, 0.5],
  [4, 1.5], [3, 0.5], [1, 2],
  [4, 0.5], [5, 0.5], [7, 1.5], [8, 0.5], [9, 0.5], [8, 0.5],
  [9, 1], [6, 1], [4, 2],
  [5, 1], [7, 0.5], [5, 0.5], [6, 1], [4, 1],
  [7, 3], [null, 1],
]);
const KETTLE_TUNE_B = tune("kettle B", 8, 4, [
  [7, 1.5], [8, 0.5], [9, 1], [7, 1],
  [8, 0.5], [7, 0.5], [4, 2], [null, 1],
  [5, 1.5], [6, 0.5], [8, 1], [7, 1],
  [6, 1.5], [5, 0.5], [4, 2],
  [7, 1.5], [8, 0.5], [9, 1], [11, 1],
  [9, 1.5], [8, 0.5], [6, 2],
  [7, 1], [5, 1], [3, 1], [5, 1],
  [8, 1.5], [6, 0.5], [4, 1], [null, 1],
]);
/** Guide tones under the tune, moving by step. */
const KETTLE_UNDER_A = tune("kettle under A", 8, 4, [[2, 2], [4, 2], [4, 4], [3, 2], [5, 2], [4, 2], [3, 2], [2, 2], [4, 2], [4, 2], [1, 2], [3, 2], [3, 2], [2, 4]]);
const KETTLE_UNDER_B = tune("kettle under B", 8, 4, [[5, 4], [4, 2], [2, 2], [3, 2], [5, 2], [4, 2], [1, 2], [2, 2], [4, 2], [4, 2], [2, 2], [3, 4], [3, 2], [1, 2]]);

function kettle(stem) {
  const tense = stem === "tense";
  const song = createSong({ id: `bg-tavern-1.${stem}`, bpm: 100, key: key("G", tense ? "minor" : "major") });
  song.reverb = { room: 0.55, damp: 0.5, width: 0.85, level: 0.5 };
  band(song, [
    [0, GM.clarinet, 58, 50],
    [1, GM.nylon, 40, 35],
    [2, GM.acBass, 64, 20],
    [3, GM.fiddle, 78, 55],
    [4, GM.harp, 92, 55],
    [5, GM.strings, 64, 65],
    [6, tense ? GM.tremolo : GM.flute, 72, 60],
    [7, tense ? GM.timpani : GM.cello, 50, 45],
    [DRUMS, tense ? KIT.standard : KIT.brush, 64, 25],
  ]);
  const picking = { ch: 1, step: 0.5, pattern: [0, 2, 3, 2, 4, 2, 3, 2], center: 55, vel: 56, accent: [1, 0.72, 0.84, 0.72] };
  const stroll = { ch: 2, pattern: [[0, "R", 1.8, 1], [2, "5", 1.3, 0.86], [3.5, "A", 0.45, 0.66]], vel: 78 };
  const brushes = [[0, DR.kick, 48], ...at(DR.hat, 34, [0.5, 1.5, 2.5, 3.5]), [1, DR.snare, 40], [2, DR.kick, 40], [3, DR.snare, 44], [3.5, DR.shaker, 26]];

  if (tense) {
    const s = section(song, "body", 16, KETTLE_MINOR);
    const twoBars = { ch: 7, octave: -2, vel: 66, hits: [[0, 0.4, 1], [0.5, 0.4, 0.6], [2, 0.4, 0.8], [2.5, 0.4, 0.5]] };
    line(s, { ch: 0, notes: [...KETTLE_TUNE_A, ...KETTLE_TUNE_B], vel: 74 });
    line(s, { ch: 3, notes: KETTLE_UNDER_B, vel: 60, at: 32 });
    arp(s, { ...picking, vel: 50 });
    bass(s, { ch: 2, pattern: [[0, "R", 0.9, 1], [1, "R", 0.9, 0.7], [2, "R", 0.9, 0.86], [3, "5", 0.9, 0.72]], vel: 78 });
    pad(s, { ch: 6, center: 62, vel: 40 });
    pad(s, { ch: 5, center: 55, vel: 40 });
    roots(s, twoBars);
    drums(s, { pattern: [...at(DR.stick, 26, every(0.5)), [1, DR.tamb, 26], [3, DR.tamb, 32]] });
    gather(s, DR.tomLo, 2, 62);
    return song;
  }

  const one = section(song, "body", 16, [...KETTLE_A, ...KETTLE_B]);
  arp(one, picking);
  bass(one, stroll);
  line(one, { ch: 0, notes: [...KETTLE_TUNE_A, ...KETTLE_TUNE_B], vel: 76 });
  drums(one, { pattern: brushes, vel: 0.8, from: 8 });

  const two = section(song, "body", 16, [...KETTLE_A, ...KETTLE_B]);
  arp(two, picking);
  bass(two, stroll);
  arp(two, { ch: 4, step: 1, pattern: [2, 3, 4, 3], center: 67, vel: 40 });
  line(two, { ch: 3, notes: [...KETTLE_TUNE_A, ...KETTLE_TUNE_B], vel: 72 });
  line(two, { ch: 0, notes: [...KETTLE_UNDER_A, ...KETTLE_UNDER_B], vel: 58 });
  drums(two, { pattern: brushes });

  const three = section(song, "body", 16, [...KETTLE_A, ...KETTLE_B]);
  arp(three, { ...picking, vel: 50 });
  bass(three, stroll);
  pad(three, { ch: 5, center: 60, vel: 42 });
  line(three, { ch: 6, notes: KETTLE_TUNE_A, vel: 74 });
  line(three, { ch: 7, notes: KETTLE_UNDER_A, octave: -1, vel: 62 });
  line(three, { ch: 3, notes: KETTLE_TUNE_B, vel: 70, at: 32 });
  line(three, { ch: 6, notes: moved(halves(KETTLE_TUNE_B, 16)[0], 2), vel: 58, at: 32 });
  line(three, { ch: 7, notes: KETTLE_UNDER_B, octave: -1, vel: 62, at: 32 });
  arp(three, { ch: 4, step: 0.5, pattern: [0, 1, 2, 3, 4, 3, 2, 1], center: 67, vel: 34 });
  drums(three, { pattern: brushes, skip: (bar) => bar >= 14 });
  return song;
}

/* Rain on the Road: D mixolydian, a slow jig (6/8, two beats a bar) at 72. */
const RAIN_A = ["I", "I", "VII", "IV", "I", "VII", "IV", "I"];
const RAIN_B = ["IV", "I", "ii", "VII", "IV", "I", "VII", "I"];
const RAIN_MINOR = ["i", "i", "VII", "iv", "i", "VII", "iv", "i", "VI", "i", "iv", "VII", "VI", "i", "VII", "i"];
const RAIN_TUNE_A = tune("rain A", 8, 2, thirds([
  [7, 2], [8, 1], [9, 2], [7, 1],
  [11, 2], [9, 1], [8, 1], [7, 1], [5, 1],
  [6, 2], [8, 1], [10, 2], [8, 1],
  [10, 3], [9, 1], [8, 1], [7, 1],
  [7, 2], [8, 1], [9, 2], [11, 1],
  [13, 2], [12, 1], [10, 2], [8, 1],
  [7, 1], [8, 1], [7, 1], [5, 2], [3, 1],
  [4, 2], [6, 1], [7, 3],
]));
const RAIN_TUNE_B = tune("rain B", 8, 2, thirds([
  [12, 2], [10, 1], [12, 1], [13, 1], [12, 1],
  [11, 2], [9, 1], [7, 3],
  [8, 2], [10, 1], [12, 2], [10, 1],
  [13, 2], [12, 1], [10, 3],
  [14, 2], [12, 1], [10, 2], [12, 1],
  [11, 2], [9, 1], [7, 2], [9, 1],
  [10, 2], [8, 1], [6, 2], [8, 1],
  [7, 3], [null, 1], [4, 1], [6, 1],
]));
/** Sixths and thirds under the second half, for two to play. */
const RAIN_UNDER_B = tune("rain under B", 8, 2, [[7, 2], [9, 1], [4, 1], [5, 2], [8, 1], [6, 1], [7, 1], [5, 1], [9, 1], [4, 1], [6, 1], [3, 1], [2, 2]]);

function rain(stem) {
  const tense = stem === "tense";
  const song = createSong({ id: `bg-tavern-2.${stem}`, bpm: 72, beatsPerBar: 2, key: key("D", tense ? "minor" : "mixolydian") });
  song.reverb = { room: 0.6, damp: 0.45, width: 0.9, level: 0.55 };
  band(song, [
    [0, GM.flute, 70, 60],
    [1, GM.fiddle, 48, 50],
    [2, GM.harp, 88, 50],
    [3, GM.accordion, 38, 45],
    [4, GM.acBass, 64, 20],
    [5, GM.steel, 44, 35],
    [6, tense ? GM.tremolo : GM.cello, 58, 55],
    [DRUMS, KIT.standard, 64, 30],
  ]);
  const ripple = { ch: 2, step: T, pattern: [0, 2, 3, 4, 3, 2], center: 57, vel: 54, accent: [1, 0.7, 0.8] };
  const strum = { ch: 5, hits: [[0, 0.6, 1], [2 * T, 0.3, 0.6], [1, 0.6, 0.85], [1 + 2 * T, 0.3, 0.6]], center: 57, vel: 46 };
  const step = { ch: 4, pattern: [[0, "R", 0.9, 1], [1, "5", 0.6, 0.8], [1 + 2 * T, "A", 0.3, 0.6]], vel: 80 };
  const bodhran = [[0, DR.tomLo, 58], [2 * T, DR.bongoLo, 34], [1, DR.tomLo, 46], [1 + T, DR.bongoLo, 30], [1 + 2 * T, DR.bongoLo, 38]];
  const shaker = every(T, 2).map((t, i) => [t, DR.shaker, i % 3 === 0 ? 34 : 22]);

  if (tense) {
    const beat = { pattern: [...bodhran, [T, DR.bongoLo, 28], [0, DR.floorTom, 58], [1, DR.floorTom, 46]] };
    const dark = (parts) => {
      const s = section(song, "body", 16, RAIN_MINOR);
      parts(s);
      arp(s, { ...ripple, vel: 48 });
      bass(s, { ch: 4, pattern: [[0, "R", 0.6, 1], [2 * T, "R", 0.3, 0.6], [1, "R", 0.6, 0.86], [1 + 2 * T, "5", 0.3, 0.66]], vel: 82 });
      pad(s, { ch: 6, center: 57, vel: 48 });
      drums(s, beat);
      return s;
    };
    dark((s) => {
      line(s, { ch: 1, notes: [...RAIN_TUNE_A, ...RAIN_TUNE_B], vel: 74 });
    });
    const more = dark((s) => {
      line(s, { ch: 0, notes: [...RAIN_TUNE_A, ...RAIN_TUNE_B], vel: 74 });
      line(s, { ch: 1, notes: RAIN_UNDER_B, vel: 60, at: 16 });
      pad(s, { ch: 3, center: 55, vel: 40 });
      comp(s, strum);
    });
    roll(more, 15, { n: DR.floorTom, from: 1, step: T / 2, v0: 34, v1: 70 });
    return song;
  }

  const one = section(song, "body", 16, [...RAIN_A, ...RAIN_B]);
  arp(one, ripple);
  bass(one, step);
  line(one, { ch: 0, notes: [...RAIN_TUNE_A, ...RAIN_TUNE_B], vel: 76 });
  drums(one, { pattern: shaker, from: 8 });

  const two = section(song, "body", 16, [...RAIN_A, ...RAIN_B]);
  arp(two, { ...ripple, vel: 46 });
  comp(two, strum);
  bass(two, step);
  pad(two, { ch: 3, center: 60, vel: 40 });
  line(two, { ch: 1, notes: [...RAIN_TUNE_A, ...RAIN_TUNE_B], vel: 72 });
  drums(two, { pattern: [...bodhran, ...shaker] });

  const three = section(song, "body", 16, [...RAIN_A, ...RAIN_B]);
  arp(three, ripple);
  comp(three, { ...strum, vel: 42 });
  bass(three, step);
  pad(three, { ch: 3, center: 60, vel: 36 });
  line(three, { ch: 6, notes: RAIN_TUNE_A, octave: -1, vel: 74 });
  line(three, { ch: 0, notes: RAIN_TUNE_B, vel: 74, at: 16 });
  line(three, { ch: 1, notes: RAIN_UNDER_B, vel: 62, at: 16 });
  drums(three, { pattern: [...bodhran, ...shaker], skip: (bar) => bar >= 14 });
  return song;
}

/* Last Orders: A major, a jazz waltz at 112. */
const ORDERS = ["I7", "vi7", "ii7", "V7", "I7", "IV7", "ii7", "V7", "iii7", "vi7", "ii7", "V7", "IV7", "iii7", "ii7", "V7sus4"];
const ORDERS_MINOR = ["i", "VI7", "iv7", "V+7", "i", "VI7", "iv7", "V+7", "III7", "VI7", "iv7", "V+7", "VI7", "i", "iv7", "V+7"];
const ORDERS_TUNE = tune("orders", 16, 3, [
  [4, 2], [2, 1],
  [5, 1.5], [4, 0.5], [2, 1],
  [3, 2], [1, 1],
  [1, 1], [3, 1], [6, 1],
  [7, 2], [6, 1],
  [5, 1.5], [7, 0.5], [9, 1],
  [8, 2], [7, 1],
  [6, 1], [4, 2],
  [9, 2], [8, 1],
  [9, 1], [7, 1], [5, 1],
  [8, 2], [7, 1],
  [6, 1], [8, 1], [10, 1],
  [9, 1.5], [7, 0.5], [5, 1],
  [6, 2], [4, 1],
  [5, 1], [3, 1], [1, 1],
  [4, 3],
]);
/** The third chorus: a solo over the same changes. */
const ORDERS_SOLO = tune("orders solo", 16, 3, [
  [null, 0.5], [4, 0.5], [6, 0.5], [7, 0.5], [9, 0.5], [7, 0.5],
  [9, 1], [7, 0.5], [5, 0.5], [4, 1],
  [5, 0.5], [7, 0.5], [8, 0.5], [10, 0.5], [8, 1],
  [6, 1.5], [8, 0.5], [6, 0.5], [4, 0.5],
  [7, 0.5], [6, 0.5], [7, 0.5], [9, 0.5], [11, 1],
  [12, 1.5], [11, 0.5], [9, 1],
  [10, 0.5], [8, 0.5], [7, 0.5], [5, 0.5], [7, 1],
  [6, 2], [null, 1],
  [9, 0.5], [11, 0.5], [13, 1], [11, 1],
  [12, 1], [9, 1], [7, 1],
  [10, 1.5], [8, 0.5], [7, 0.5], [5, 0.5],
  [6, 0.5], [8, 0.5], [10, 0.5], [11, 0.5], [10, 0.5], [8, 0.5],
  [9, 2], [7, 1],
  [8, 1], [6, 1], [4, 1],
  [5, 0.5], [7, 0.5], [8, 1], [10, 1],
  [7, 1], [8, 2],
]);

function orders(stem) {
  const tense = stem === "tense";
  const song = createSong({ id: `bg-tavern-3.${stem}`, bpm: 112, beatsPerBar: 3, key: key("A", tense ? "minor" : "major"), swing: 0.14 });
  song.reverb = { room: 0.5, damp: 0.5, width: 0.85, level: 0.45 };
  band(song, [
    [0, GM.vibes, 74, 50],
    [1, GM.accordion, 46, 40],
    [2, GM.jazzGuitar, 36, 30],
    [3, GM.acBass, 64, 15],
    [4, GM.clarinet, 58, 45],
    [5, GM.strings, 64, 60],
    [6, tense ? GM.tremolo : GM.piano, 84, 40],
    [DRUMS, tense ? KIT.standard : KIT.brush, 64, 20],
  ]);
  const comping = { ch: 2, hits: [[1, 0.6, 1], [2, 0.5, 0.8]], center: 59, vel: 48 };
  const walk = { ch: 3, pattern: [[0, "R", 1.7, 1], [2, "5", 0.9, 0.8]], vel: 82 };
  const ride = [[0, DR.ride, 40], [1, DR.ride, 34], [1.5, DR.ride, 26], [2, DR.ride, 38], [1, DR.pedal, 36], [2, DR.pedal, 32], [0, DR.kick, 40]];

  if (tense) {
    for (const lead of [4, 1]) {
      const s = section(song, "body", 16, ORDERS_MINOR);
      line(s, { ch: lead, notes: ORDERS_TUNE, vel: 74 });
      comp(s, { ...comping, vel: 46 });
      bass(s, { ch: 3, pattern: [[0, "R", 0.9, 1], [1, "R", 0.5, 0.6], [2, "A", 0.9, 0.8]], vel: 86 });
      pad(s, { ch: 6, center: 62, vel: 46 });
      drums(s, { pattern: [...at(DR.stick, 30, every(0.5, 3)), [0, DR.floorTom, 60], [0.5, DR.floorTom, 38], [2, DR.tamb, 28]] });
      if (lead === 1) {
        arp(s, { ch: 0, step: 0.5, pattern: [4, 2, 3, 1, 2, 0], center: 69, vel: 40 });
        roll(s, 15, { n: DR.floorTom, from: 1, step: 0.25, v0: 34, v1: 72 });
      }
    }
    return song;
  }

  const one = section(song, "body", 16, ORDERS);
  comp(one, comping);
  bass(one, walk);
  line(one, { ch: 0, notes: ORDERS_TUNE, vel: 76 });
  drums(one, { pattern: ride, vel: 0.9 });

  const two = section(song, "body", 16, ORDERS);
  comp(two, comping);
  bass(two, walk);
  line(two, { ch: 1, notes: ORDERS_TUNE, vel: 76 });
  arp(two, { ch: 0, step: 1, pattern: [null, 4, 3], center: 66, vel: 46 });
  pad(two, { ch: 5, center: 62, vel: 36 });
  drums(two, { pattern: ride });

  const three = section(song, "body", 16, ORDERS);
  comp(three, { ...comping, ch: 6, center: 62 });
  bass(three, { ch: 3, pattern: [[0, "R", 0.9, 1], [1, "3", 0.9, 0.8], [2, "5", 0.9, 0.84]], vel: 82 });
  line(three, { ch: 4, notes: ORDERS_SOLO, octave: -1, vel: 80 });
  pad(three, { ch: 5, center: 60, vel: 32 });
  drums(three, { pattern: ride, skip: (bar) => bar === 15 });
  return song;
}

/* ------------------------------------------------------------------------------------------- *
 * The fights
 * ------------------------------------------------------------------------------------------- */

/** The five stems' songs over one description of a fight: `opening` writes the bar before the loop. */
function fight({ id, bpm, k, reverb, voices, prog, opening, stems }) {
  return Object.entries(stems).map(([name, { bars, write }]) => {
    const song = createSong({ id: `${id}.${name}`, bpm, key: k, humanize: 0.006 });
    song.reverb = reverb;
    voices(song);
    const intro = section(song, "intro", 1, [prog[0]]);
    if (name === "pulse") opening(intro);
    write(section(song, "body", bars, prog));
    return { name, song };
  });
}

/* Tables Over: D minor, a brawling reel at 152. */
const TABLES = ["i", "i", "VII", "i", "VI", "III", "iv", "V+"];
const TABLES_TUNE = tune("tables", 16, 4, [
  [7, 0.5], [4, 0.5], [7, 0.5], [8, 0.5], [9, 1], [8, 0.5], [7, 0.5],
  [9, 0.5], [8, 0.5], [7, 0.5], [6, 0.5], [4, 1], [4, 0.5], [6, 0.5],
  [6, 0.5], [8, 0.5], [10, 0.5], [8, 0.5], [10, 1], [9, 0.5], [8, 0.5],
  [9, 0.5], [7, 0.5], [8, 0.5], [6, 0.5], [7, 1.5], [7, 0.5],
  [9, 1], [9, 0.5], [8, 0.5], [7, 0.5], [8, 0.5], [9, 0.5], [10, 0.5],
  [11, 1], [11, 0.5], [10, 0.5], [9, 0.5], [10, 0.5], [11, 1],
  [12, 0.5], [11, 0.5], [10, 0.5], [9, 0.5], [10, 1], [8, 0.5], [7, 0.5],
  [8, 0.5], [6, 0.5], [4, 0.5], [6, 0.5], [8, 1], [4, 1],
  [14, 1], [11, 0.5], [12, 0.5], [11, 0.5], [9, 0.5], [7, 1],
  [9, 0.5], [11, 0.5], [14, 0.5], [13, 0.5], [11, 1], [9, 1],
  [13, 1], [12, 0.5], [11, 0.5], [10, 0.5], [8, 0.5], [6, 1],
  [7, 0.5], [8, 0.5], [9, 0.5], [10, 0.5], [11, 2],
  [12, 1.5], [11, 0.5], [9, 1], [7, 1],
  [11, 1.5], [9, 0.5], [6, 1], [9, 1],
  [10, 0.5], [9, 0.5], [10, 0.5], [11, 0.5], [12, 1], [10, 1],
  [11, 0.5], [10, 0.5], [8, 0.5], [6, 0.5], [8, 0.5], [4, 0.5], [6, 1],
]);
/** The brass against it: long notes where the fiddle runs, and a push where it rests. */
const TABLES_BRASS = tune("tables brass", 16, 4, [
  [0, 1.5], [2, 0.5], [4, 2], [2, 1.5], [0, 0.5], [4, 2], [1, 1.5], [3, 0.5], [6, 2], [4, 3], [2, 1],
  [5, 1.5], [4, 0.5], [2, 2], [4, 1.5], [6, 0.5], [4, 2], [3, 1.5], [5, 0.5], [7, 2], [6, 2], [4, 1], [6, 1],
  [7, 3], [4, 1], [7, 1.5], [6, 0.5], [4, 2], [6, 3], [3, 1], [4, 2], [7, 2],
  [9, 2], [7, 1], [5, 1], [6, 2], [4, 2], [5, 1.5], [7, 0.5], [7, 2], [8, 2], [6, 2],
]);

const tablesOver = () => {
  const stomp = [[0, DR.kick, 104], [0, DR.floorTom, 92], [1, DR.clap, 58], [2, DR.kick, 96], [2, DR.floorTom, 84], [2.5, DR.floorTom, 60], [3, DR.clap, 66]];
  return fight({
    id: "bg-combat-1",
    bpm: 152,
    k: key("D", "minor"),
    reverb: { room: 0.45, damp: 0.5, width: 0.9, level: 0.42 },
    voices(song) {
      band(song, [
        [0, GM.fiddle, 74, 40],
        [1, GM.banjo, 40, 25],
        [2, GM.acBass, 64, 12],
        [3, GM.accordion, 50, 30],
        [4, GM.brass, 60, 45],
        [5, GM.tremolo, 78, 50],
        [6, GM.timpani, 64, 45],
        [7, GM.piccolo, 86, 45],
        [8, GM.trombone, 46, 40],
        [10, GM.cello, 54, 35],
        [DRUMS, KIT.power, 64, 22],
      ]);
    },
    prog: TABLES,
    opening(s) {
      for (const [t, v] of [[0, 112], [1.5, 96], [3, 104]]) {
        drums(s, { pattern: [[t, DR.kick, v], [t, DR.floorTom, v], [t, DR.clap, v * 0.7]] });
        for (const n of [38, 50, 57, 62]) note(s, 10, t, 0.4, n, v * 0.8);
      }
      line(s, { ch: 1, notes: [[null, 2], [4, 0.5], [6, 0.5], [7, 0.5], [8, 0.5]], octave: -1, vel: 88 });
      drums(s, { pattern: [[0, DR.crash, 74], ...at(DR.tomMid, 70, [3.5, 3.75])] });
    },
    stems: {
      pulse: {
        bars: 8,
        write(s) {
          drums(s, { pattern: stomp });
          arp(s, { ch: 1, step: 0.5, pattern: [0, 2, 3, 2, 0, 3, 2, 3], center: 57, vel: 78, accent: [1, 0.66, 0.84, 0.66], gate: 0.7 });
          bass(s, { ch: 10, pattern: [[0, "R", 0.5, 1], [2, "R", 0.5, 0.84]], vel: 76 });
        },
      },
      drive: {
        bars: 8,
        write(s) {
          const train = [...every(0.5).map((t) => [t, DR.snare, t % 1 === 0.5 ? 74 : 40]), ...at(DR.hat, 50, every(0.5)), [0, DR.kick2, 84], [1, DR.kick2, 60], [2, DR.kick2, 84], [3, DR.kick2, 60]];
          drums(s, { pattern: train, fill: [...train, ...at(DR.tomMid, 76, [2, 2.25, 2.5]), ...at(DR.tomLo, 84, [3, 3.25, 3.5, 3.75])] });
          bass(s, { ch: 2, pattern: [[0, "R", 0.45, 1], [0.5, "R", 0.4, 0.64], [1, "5", 0.45, 0.86], [1.5, "8", 0.4, 0.7], [2, "R", 0.45, 0.96], [2.5, "R", 0.4, 0.64], [3, "5", 0.45, 0.86], [3.5, "A", 0.4, 0.8]], vel: 92 });
          comp(s, { ch: 3, hits: [[0.5, 0.35, 0.9], [1.5, 0.35, 1], [2.5, 0.35, 0.9], [3.5, 0.35, 1]], center: 62, vel: 66 });
        },
      },
      theme: {
        bars: 16,
        write(s) {
          line(s, { ch: 0, notes: TABLES_TUNE, vel: 88, legato: 0.86 });
          const [one, two] = halves(TABLES_TUNE, 32);
          line(s, { ch: 3, notes: one, vel: 56, legato: 0.8 });
          line(s, { ch: 7, notes: two, octave: 1, vel: 60, at: 32, legato: 0.8 });
        },
      },
      peak: {
        bars: 16,
        write(s) {
          line(s, { ch: 4, notes: TABLES_BRASS, vel: 92 });
          line(s, { ch: 8, notes: TABLES_BRASS, octave: -1, vel: 86 });
          roots(s, { ch: 6, octave: -2, vel: 84, hits: [[0, 0.5, 1], [1.5, 0.4, 0.7], [3, 0.4, 0.84]] });
          drums(s, { pattern: [...at(DR.tamb, 60, every(0.5)), [1, DR.snare, 90], [3, DR.snare, 94], [3.75, DR.snare, 60], [1.5, DR.kick, 84]] });
          drums(s, { pattern: [[0, DR.crash, 84]], skip: (bar) => bar % 4 !== 0 });
        },
      },
      tense: {
        bars: 8,
        write(s) {
          pad(s, { ch: 5, center: 69, vel: 62 });
          pulse(s, { ch: 10, step: 0.25, octave: -2, vel: 66, accent: [1, 0.55, 0.7, 0.55], gate: 0.8 });
          line(s, { ch: 5, notes: Array.from({ length: 32 }, (_, i) => (i % 2 === 0 ? [4, 1.5] : [5, 0.5])), octave: -1, vel: 58 });
          drums(s, { pattern: [...at(DR.stick, 44, every(0.5)), [3.5, DR.tomLo, 58]] });
        },
      },
    },
  });
};

/* Shields Up: E minor at 132, over a 3+3+2 that never stops. */
const SHIELDS = ["i", "i", "VI", "VII", "i", "III", "iv", "V+"];
const SHIELDS_TUNE = tune("shields", 16, 4, [
  [0, 1.5], [2, 0.5], [4, 2],
  [7, 1.5], [6, 0.5], [4, 2],
  [5, 1.5], [4, 0.5], [2, 2],
  [3, 1], [4, 1], [6, 1.5], [4, 0.5],
  [4, 1.5], [2, 0.5], [0, 1], [4, 1],
  [9, 1.5], [8, 0.5], [6, 2],
  [7, 1], [5, 1], [3, 1], [5, 1],
  [4, 1.5], [3, 0.5], [1, 1], [6, 1],
  [7, 3], [8, 1],
  [9, 2], [8, 1], [7, 1],
  [9, 1.5], [7, 0.5], [5, 2],
  [8, 2], [6, 1], [8, 1],
  [9, 1.5], [8, 0.5], [7, 2],
  [11, 2], [9, 1], [8, 1],
  [10, 1.5], [9, 0.5], [7, 1], [5, 1],
  [8, 2], [6, 1], [4, 1],
]);
/** The trumpets' answer: high and held, a third or a sixth off the horns. */
const SHIELDS_ANSWER = tune("shields answer", 16, 4, [
  [null, 2], [7, 1.5], [6, 0.5], [9, 2], [7, 2], [null, 2], [9, 1.5], [7, 0.5], [8, 4],
  [null, 2], [7, 1], [9, 1], [11, 3], [9, 1], [10, 2], [9, 2], [8, 3], [6, 1],
  [9, 3], [11, 1], [11, 3], [9, 1], [12, 2], [9, 2], [10, 2], [8, 2],
  [11, 3], [9, 1], [13, 2], [11, 2], [12, 2], [10, 2], [11, 2], [8, 2],
]);

const shieldsUp = () => {
  const three = [0, 1.5, 3];
  return fight({
    id: "bg-combat-2",
    bpm: 132,
    k: key("E", "minor"),
    reverb: { room: 0.72, damp: 0.38, width: 1, level: 0.52 },
    voices(song) {
      band(song, [
        [0, GM.horn, 48, 55],
        [1, GM.strings, 74, 45],
        [2, GM.taiko, 64, 45],
        [3, GM.contrabass, 58, 30],
        [4, GM.trumpet, 82, 55],
        [5, GM.choir, 64, 70],
        [6, GM.brass, 60, 50],
        [7, GM.tremolo, 80, 55],
        [8, GM.timpani, 64, 45],
        [10, GM.cello, 50, 35],
        [DRUMS, KIT.orchestra, 64, 40],
      ]);
    },
    prog: SHIELDS,
    opening(s) {
      for (const [t, v] of [[0, 114], [1.5, 100], [3, 108]]) {
        for (const n of [28, 40]) note(s, 2, t, 0.6, n, v);
        for (const n of [40, 47, 52, 59]) note(s, 10, t, 0.5, n, v * 0.78);
      }
      drums(s, { pattern: [[0, DR.crash, 62], ...at(DR.tomLo, 74, [3.5, 3.75])] });
    },
    stems: {
      pulse: {
        bars: 8,
        write(s) {
          arp(s, { ch: 10, step: 0.5, pattern: [0, 0, 2, 0, 0, 2, 0, 2], center: 47, vel: 84, accent: [1, 0.6, 0.66, 1, 0.6, 0.66, 1, 0.7], gate: 0.55 });
          arp(s, { ch: 1, step: 0.5, pattern: [0, 0, 2, 0, 0, 2, 0, 2], center: 59, vel: 80, accent: [1, 0.6, 0.66, 1, 0.6, 0.66, 1, 0.7], gate: 0.45 });
          for (const span of s.spans) for (const t of three) note(s, 2, span.t + t, 0.5, 40, t === 0 ? 100 : 78);
          drums(s, { pattern: at(DR.stick, 30, every(0.5)) });
        },
      },
      drive: {
        bars: 8,
        write(s) {
          arp(s, { ch: 1, step: 0.25, pattern: [3, 2, 1, 2, 3, 2, 3, 2, 1, 2, 3, 2, 4, 3, 2, 3], center: 60, vel: 66, accent: [1, 0.6, 0.6, 0.76, 0.6, 0.6, 1, 0.6, 0.6, 0.76, 0.6, 0.6, 1, 0.6, 0.8, 0.6], gate: 0.7 });
          bass(s, { ch: 3, pattern: [[0, "R", 1.3, 1], [1.5, "R", 1.3, 0.84], [3, "5", 0.9, 0.9]], vel: 92 });
          roots(s, { ch: 8, octave: -2, vel: 78, hits: [[0, 0.6, 1], [1.5, 0.4, 0.7], [3, 0.4, 0.8]] });
          const march = [...at(DR.snare, 66, [1, 3]), ...at(DR.snare, 34, [0.5, 0.75, 1.75, 2.5, 2.75, 3.5]), ...at(DR.kick, 88, three)];
          drums(s, { pattern: march, fill: [...march, ...at(DR.snare, 60, [3.25, 3.5, 3.75]), ...at(DR.floorTom, 84, [2, 2.5, 3, 3.5])] });
        },
      },
      theme: {
        bars: 16,
        write(s) {
          line(s, { ch: 0, notes: SHIELDS_TUNE, vel: 94, legato: 0.98 });
          line(s, { ch: 10, notes: halves(SHIELDS_TUNE, 32)[0], octave: -1, vel: 72 });
          pad(s, { ch: 5, center: 59, vel: 46 });
        },
      },
      peak: {
        bars: 16,
        write(s) {
          line(s, { ch: 4, notes: SHIELDS_ANSWER, vel: 88 });
          comp(s, { ch: 6, hits: [[0, 0.8, 1], [1.5, 0.6, 0.84], [3, 0.7, 0.92]], center: 55, vel: 82 });
          pad(s, { ch: 5, center: 67, vel: 66 });
          for (const span of s.spans) for (const t of [0, 0.5, 1.5, 2, 3, 3.5]) note(s, 2, span.t + t, 0.4, t % 1.5 === 0 ? 33 : 38, t % 1.5 === 0 ? 104 : 78);
          drums(s, { pattern: [[1, DR.snare, 84], [3, DR.snare, 88], ...at(DR.ride, 46, every(0.5))] });
          drums(s, { pattern: [[0, DR.crash, 88]], skip: (bar) => bar % 4 !== 0 });
        },
      },
      tense: {
        bars: 8,
        write(s) {
          pad(s, { ch: 7, center: 71, vel: 62 });
          // The fifth and the minor sixth above it, turning on each other in the violins.
          line(s, { ch: 1, notes: Array.from({ length: 32 }, (_, i) => [i % 2 === 0 ? 4 : 5, 1, i % 4 === 0 ? 1 : 0.8]), vel: 54 });
          pulse(s, { ch: 3, step: 0.5, octave: -2, vel: 78, accent: [1, 0.6, 0.7, 1, 0.6, 0.7, 1, 0.6], gate: 0.6 });
          drums(s, { pattern: at(DR.blockHi, 34, every(0.5)) });
        },
      },
    },
  });
};

/* Quick Claws: A minor, a tarantella (12/8, four beats a bar) at 132. */
const CLAWS = ["i", "iv", "V+", "i", "i", "VI", "iv", "V+"];
const CLAWS_TUNE = tune("claws", 16, 4, thirds([
  [4, 1], [3, 1], [4, 1], [7, 2], [4, 1], [2, 1], [1, 1], [2, 1], [4, 2], [2, 1],
  [3, 1], [2, 1], [3, 1], [5, 2], [3, 1], [7, 1], [6, 1], [5, 1], [3, 3],
  [4, 1], [3, 1], [4, 1], [6, 2], [4, 1], [8, 1], [7, 1], [6, 1], [4, 3],
  [7, 2], [4, 1], [2, 1], [1, 1], [2, 1], [0, 3], [null, 1], [2, 1], [3, 1],
  [4, 1], [3, 1], [4, 1], [7, 2], [8, 1], [9, 1], [8, 1], [9, 1], [7, 2], [4, 1],
  [5, 1], [4, 1], [5, 1], [7, 2], [9, 1], [9, 1], [8, 1], [7, 1], [5, 3],
  [10, 2], [9, 1], [7, 1], [8, 1], [9, 1], [7, 2], [5, 1], [3, 3],
  [4, 1], [5, 1], [6, 1], [8, 2], [6, 1], [4, 3], [null, 1], [4, 1], [4, 1],
  [7, 6], [9, 3], [8, 3],
  [10, 6], [9, 3], [7, 3],
  [8, 6], [6, 3], [8, 3],
  [9, 3], [8, 3], [7, 6],
  [11, 6], [9, 3], [7, 3],
  [12, 3], [11, 3], [9, 6],
  [10, 3], [9, 3], [7, 3], [5, 3],
  [8, 6], [6, 6],
]));
const CLAWS_BRASS = tune("claws brass", 16, 4, thirds([
  [4, 3], [null, 3], [4, 2], [4, 1], [7, 3],
  [3, 3], [null, 3], [5, 2], [5, 1], [3, 3],
  [4, 3], [null, 3], [6, 2], [6, 1], [8, 3],
  [7, 3], [4, 3], [2, 6],
  [4, 3], [null, 3], [7, 2], [7, 1], [9, 3],
  [9, 3], [null, 3], [7, 2], [7, 1], [5, 3],
  [7, 3], [null, 3], [5, 2], [5, 1], [3, 3],
  [4, 3], [6, 3], [8, 6],
  [2, 6], [4, 6], [5, 6], [3, 6], [6, 6], [4, 6], [4, 6], [2, 6],
  [4, 6], [7, 6], [5, 6], [7, 6], [5, 6], [3, 6], [6, 3], [6, 3], [8, 6],
]));

const quickClaws = () => {
  const jangle = every(T).map((t, i) => [t, DR.tamb, i % 3 === 0 ? 62 : 38]);
  return fight({
    id: "bg-combat-3",
    bpm: 132,
    k: key("A", "minor"),
    reverb: { room: 0.5, damp: 0.45, width: 0.95, level: 0.45 },
    voices(song) {
      band(song, [
        [0, GM.clarinet, 56, 40],
        [1, GM.pizz, 74, 35],
        [2, GM.acBass, 64, 15],
        [3, GM.steel, 40, 25],
        [4, GM.violin, 80, 45],
        [5, GM.xylophone, 88, 35],
        [6, GM.brass, 54, 45],
        [7, GM.tremolo, 72, 50],
        [8, GM.timpani, 64, 45],
        [10, GM.bassoon, 48, 30],
        [DRUMS, KIT.standard, 64, 28],
      ]);
    },
    prog: CLAWS,
    opening(s) {
      line(s, { ch: 1, notes: thirds([[7, 1], [4, 1], [2, 1], [0, 1], [2, 1], [4, 1], [7, 3, 1.1], [6, 3, 1.1]]), octave: -1, vel: 98, legato: 0.6 });
      line(s, { ch: 10, notes: [[0, 1], [0, 1], [0, 1], [4, 1]], octave: -2, vel: 92, legato: 0.6 });
      drums(s, { pattern: [...jangle, [0, DR.kick, 100], [1, DR.kick, 84], [2, DR.kick, 100], [2, DR.crash, 60], [3, DR.kick, 92], ...at(DR.snare, 70, [3, 3 + T, 3 + 2 * T])] });
    },
    stems: {
      pulse: {
        bars: 8,
        write(s) {
          arp(s, { ch: 1, step: T, pattern: [0, 2, 3, 2, 3, 4], center: 60, vel: 82, accent: [1, 0.6, 0.72], gate: 0.7 });
          bass(s, { ch: 10, pattern: [[0, "R", 0.5, 1], [1, "5", 0.4, 0.76], [2, "R", 0.5, 0.94], [3, "5", 0.4, 0.76]], vel: 84 });
          drums(s, { pattern: [...jangle, [0, DR.kick, 84], [2, DR.kick, 76]], vel: 0.86 });
        },
      },
      drive: {
        bars: 8,
        write(s) {
          bass(s, { ch: 2, pattern: [[0, "R", 0.6, 1], [2 * T, "R", 0.3, 0.7], [1, "5", 0.6, 0.86], [2, "R", 0.6, 0.96], [2 + 2 * T, "8", 0.3, 0.7], [3, "5", 0.6, 0.86], [3 + 2 * T, "A", 0.3, 0.8]], vel: 94 });
          comp(s, { ch: 3, hits: [0, 1, 2, 3].flatMap((b) => [[b, 0.5, b % 2 === 0 ? 1 : 0.86], [b + 2 * T, 0.28, 0.7]]), center: 60, vel: 62 });
          const beat = [...at(DR.kick, 92, [0, 2]), ...at(DR.kick, 62, [2 * T, 2 + 2 * T]), ...at(DR.snare, 78, [1, 3]), ...at(DR.snare, 40, [1 + 2 * T, 3 + 2 * T]), ...at(DR.hat, 44, every(T))];
          drums(s, { pattern: beat, fill: [...beat, ...at(DR.tomHi, 74, [2, 2 + T, 2 + 2 * T]), ...at(DR.tomLo, 86, [3, 3 + T, 3 + 2 * T])] });
        },
      },
      theme: {
        bars: 16,
        write(s) {
          const [run, song] = halves(CLAWS_TUNE, 32);
          line(s, { ch: 0, notes: run, vel: 88, legato: 0.82 });
          line(s, { ch: 4, notes: song, vel: 86, at: 32 });
          line(s, { ch: 0, notes: song, octave: -1, vel: 66, at: 32 });
        },
      },
      peak: {
        bars: 16,
        write(s) {
          line(s, { ch: 6, notes: CLAWS_BRASS, octave: -1, vel: 94, legato: 0.8 });
          line(s, { ch: 6, notes: CLAWS_BRASS, vel: 78, legato: 0.8 });
          arp(s, { ch: 5, step: T, pattern: [2, 3, 4, 3, 4, 5, 4, 3, 2, 3, 2, 1], center: 69, vel: 64, accent: [1, 0.7, 0.8], gate: 0.6 });
          roots(s, { ch: 8, octave: -2, vel: 84, hits: [[0, 0.5, 1], [2, 0.4, 0.8], [2 + 2 * T, 0.3, 0.6], [3, 0.4, 0.86]] });
          drums(s, { pattern: [...at(DR.snare, 86, [1, 3]), ...at(DR.floorTom, 78, [0, 2 * T, 2, 2 + 2 * T]), ...at(DR.ride, 48, every(1))] });
          drums(s, { pattern: [[0, DR.crash, 84]], skip: (bar) => bar % 4 !== 0 });
        },
      },
      tense: {
        bars: 8,
        write(s) {
          pad(s, { ch: 7, center: 67, vel: 64 });
          line(s, { ch: 10, notes: Array.from({ length: 32 }, (_, i) => [[0, 1, 0, -1][i % 4], 1]), octave: -1, vel: 60, legato: 0.7 });
          pulse(s, { ch: 2, step: T, octave: -2, vel: 76, accent: [1, 0.55, 0.66], gate: 0.7 });
          drums(s, { pattern: [...at(DR.blockLo, 34, every(T)), [3, DR.floorTom, 60], [3 + 2 * T, DR.floorTom, 48]] });
        },
      },
    },
  });
};

/* ------------------------------------------------------------------------------------------- *
 * The stings
 * ------------------------------------------------------------------------------------------- */

/** A sting on D: `bars` bars to where the tavern comes back in. */
function sting(id, { bpm, mode, bars, prog, tail }, write) {
  const song = createSong({ id, bpm, key: key("D", mode), humanize: 0.006 });
  song.reverb = { room: 0.7, damp: 0.4, width: 0.95, level: 0.55 };
  song.post = { loudnessOverFile: true, fadeOutS: 0.8 };
  band(song, [
    [0, GM.brass, 60, 50],
    [1, GM.fiddle, 78, 45],
    [2, GM.strings, 64, 55],
    [3, GM.timpani, 64, 45],
    [4, GM.horn, 46, 55],
    [5, GM.bells, 84, 70],
    [6, GM.bassoon, 50, 45],
    [7, GM.choir, 64, 70],
    [8, GM.contrabass, 60, 35],
    [10, GM.cello, 52, 45],
    [11, GM.harp, 88, 55],
    [DRUMS, KIT.orchestra, 64, 45],
  ]);
  write(section(song, "intro", bars, prog));
  return { song, tail };
}

const won = () =>
  sting("bg-won", { bpm: 126, mode: "major", bars: 2, prog: [["IV", "V"], "I"], tail: 1.6 }, (s) => {
    line(s, { ch: 0, notes: [[4, 0.5], [5, 0.5], [7, 1.5], [6, 0.5], [8, 0.5], [9, 0.5], [11, 3.6]], octave: -1, vel: 98 });
    line(s, { ch: 1, notes: [[4, 0.5], [5, 0.5], [7, 1.5], [6, 0.5], [8, 0.5], [9, 0.5], [11, 2.6]], vel: 80 });
    bass(s, { ch: 8, pattern: [[0, "R", 1.8, 1]], vel: 92 });
    comp(s, { ch: 4, hits: [[0, 1.6, 1]], center: 57, vel: 80 });
    comp(s, { ch: 2, hits: [[0, 1.8, 1]], center: 64, vel: 66 });
    arp(s, { ch: 11, step: 0.25, pattern: [0, 1, 2, 3, 4, 5, 6, 7], center: 62, vel: 62, from: 4, until: 6 });
    for (const [t, v] of [[0, 84], [2, 90], [3, 70], [3.5, 80], [4, 104]]) note(s, 3, t, 0.8, t === 2 || t === 3 ? 45 : t === 0 ? 43 : t === 3.5 ? 45 : 38, v);
    note(s, DRUMS, 4, 0.5, DR.crash, 88);
    roll(s, 0, { n: DR.snare, from: 2, step: 0.25, v0: 30, v1: 72 });
  });

const lost = () =>
  sting("bg-lost", { bpm: 88, mode: "minor", bars: 2, prog: [["iv", "V+"], "i"], tail: 1.6 }, (s) => {
    line(s, { ch: 6, notes: [[7, 1], [5, 0.5], [3, 0.5], [4, 0.75], [6, 0.25], [4, 0.5], [1, 0.5], [0, 3.2]], octave: -1, vel: 86 });
    line(s, { ch: 10, notes: [[7, 1], [5, 0.5], [3, 0.5], [4, 0.75], [6, 0.25], [4, 0.5], [1, 0.5], [0, 3.2]], octave: -1, vel: 74 });
    bass(s, { ch: 8, pattern: [[0, "R", 1.9, 1]], vel: 80 });
    pad(s, { ch: 2, center: 58, vel: 56 });
    note(s, 3, 0, 0.8, 43, 62);
    note(s, 3, 4, 1, 38, 80);
    note(s, 3, 5, 0.6, 38, 50);
  });

const out = () =>
  sting("bg-out", { bpm: 72, mode: "minor", bars: 2, prog: [["VI", "ii"], "i"], tail: 2.4 }, (s) => {
    for (const [t, v] of [[0, 90], [2, 72], [4, 84]]) note(s, 5, t, 2, t === 2 ? 64 : 62, v);
    line(s, { ch: 4, notes: [[4, 1.5], [3, 0.5], [1, 1.5], [0, 0.5], [0, 4]], octave: -1, vel: 86 });
    line(s, { ch: 10, notes: [[2, 2], [1, 1], [-1, 1], [0, 4]], octave: -1, vel: 74 });
    pad(s, { ch: 7, center: 57, vel: 66 });
    pad(s, { ch: 2, center: 53, vel: 60 });
    bass(s, { ch: 8, pattern: [[0, "R", 1.95, 1]], vel: 88 });
    note(s, 3, 0, 1, 46, 90);
    note(s, 3, 4, 1, 38, 104);
    roll(s, 0, { n: DR.floorTom, from: 2, step: 0.25, v0: 24, v1: 70 });
  });

const first = () =>
  sting("bg-first", { bpm: 116, mode: "major", bars: 4, prog: ["I", ["vi", "IV"], ["ii", "V"], "I"], tail: 2.4 }, (s) => {
    const fanfare = [[4, 0.5], [5, 0.5], [7, 1.5], [6, 0.5], [5, 0.5], [4, 0.5], [7, 1], [9, 1], [8, 1], [7, 1], [8, 1], [10, 0.5], [9, 0.5], [8, 1], [6, 1], [7, 0.5], [9, 0.5], [11, 3.6]];
    line(s, { ch: 0, notes: fanfare, octave: -1, vel: 100 });
    line(s, { ch: 1, notes: fanfare, vel: 80 });
    line(s, { ch: 4, notes: [[2, 2], [4, 2], [5, 2], [3, 2], [3, 2], [4, 2], [4, 1], [2, 3.4]], octave: -1, vel: 88 });
    pad(s, { ch: 2, center: 62, vel: 70 });
    pad(s, { ch: 7, center: 62, vel: 70 });
    bass(s, { ch: 8, pattern: [[0, "R", 1.9, 1], [2, "5", 1.8, 0.9]], vel: 92 });
    arp(s, { ch: 11, step: 0.25, pattern: [0, 1, 2, 3, 4, 5, 6, 7], center: 62, vel: 60, from: 13, until: 15 });
    roots(s, { ch: 3, octave: -2, vel: 92, hits: [[0, 1, 1], [1.5, 0.4, 0.7]] });
    for (const t of [0, 4, 13]) note(s, DRUMS, t, 0.5, DR.crash, t === 13 ? 100 : 78);
    drums(s, { pattern: [...at(DR.snare, 62, [0, 1, 1.5, 2, 3]), ...at(DR.snare, 44, [3.5, 3.75])], skip: (bar) => bar === 3 });
    roll(s, 2, { n: DR.snare, from: 2, step: 0.25, v0: 40, v1: 92 });
    note(s, 5, 13, 3, 74, 84);
  });

const tavern = (write) => () => ({ apart: true, turn: 16, rmsDb: TAVERN_RMS_DB, stems: ["house", "tense"].map((name) => ({ name, song: write(name) })) });
const combat = (write) => () => ({ turn: 8, rmsDb: FIGHT_RMS_DB, stems: write() });

export const BATTLEGROUNDS_TRACKS = [
  { id: "bg-tavern-1", loop: true, build: tavern(kettle) },
  { id: "bg-tavern-2", loop: true, build: tavern(rain) },
  { id: "bg-tavern-3", loop: true, build: tavern(orders) },
  { id: "bg-combat-1", loop: true, build: combat(tablesOver) },
  { id: "bg-combat-2", loop: true, build: combat(shieldsUp) },
  { id: "bg-combat-3", loop: true, build: combat(quickClaws) },
  { id: "bg-won", loop: false, build: won },
  { id: "bg-lost", loop: false, build: lost },
  { id: "bg-out", loop: false, build: out },
  { id: "bg-first", loop: false, build: first },
];
