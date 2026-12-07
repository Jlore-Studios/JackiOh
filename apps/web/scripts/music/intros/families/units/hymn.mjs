// The hymn family's card intros (R1352, R5834001): a choir and an organ, no drums at all. It calls with two
// bell strikes under a choir swelling in, sings its own phrase over organ pads, choir block chords and slow
// bass roots, and ends on an amen, the plagal fall onto a held choir-and-organ chord that fades with no hit.
// A Mythic restates its phrase a step higher each bar with the choir doubled an octave up and a bell descant.

import { GM, cc, comp, createSong, instrument, line, note, pad, roots, section } from "../../../compose.mjs";
import { key, pitch, rng, seedOf } from "../../../theory.mjs";
import { mythicBars, octaveFor, pickup } from "../../gestures.mjs";

/** The bell-call's length and the amen's, in beats: together one bar, so the music ends on a bar line. */
const OPEN_BEATS = 1;
const END_BEATS = 3;
/** The amen's two chords, in beats: the fourth for one, the tonic held for the rest. */
const PLAGAL_BEATS = 1;
/** The contours, rhythms and anchors a hymn's phrase takes: a rise to the fifth and a step-wise fall. */
const CONTOURS = [[0, 2, 5, 4, 2, 0], [0, 4, 5, 4, 2, 0]];
const RHYTHMS = [[1, 0.5, 0.5, 1, 0.5, 0.5], [1.5, 0.5, 0.5, 0.5, 0.5, 0.5]];
const ANCHORS = [0, 2, -2];
/** The closing bar: a long descent onto the tonic. */
const ANSWER = [[4, 1], [2, 1], [1, 0.5], [0, 1.5]];
/** A Mythic's bars climb through these chords, a step higher in the phrase each bar. */
const CLIMB = ["I", "V", "vi", "IV"];

/** The card's own phrase: a bar of its contour and rhythm, then the answer. */
function phrase(s) {
  const r = rng(seedOf(`intro:${s.card.card}:hymn`));
  const contour = r.pick(CONTOURS);
  const rhythm = r.pick(RHYTHMS);
  const anchor = r.pick(ANCHORS);
  const motif = contour.map((step, i) => [anchor + step, rhythm[i]]);
  return { motif, notes: [...motif, ...ANSWER] };
}

export function hymnIntro(s) {
  if (s.bpb !== 4 || s.bars !== 2) throw new Error(`intro ${s.card.card}: the hymn family plays two bars of 4/4`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: 4, key: key(s.tonic, s.mode) });
  song.reverb = { room: 0.9, damp: 0.25, width: 1, level: 0.7 };
  const { motif, notes } = phrase(s);
  const octave = octaveFor(song.key, notes, s.palette.center);
  instrument(song, 0, s.palette.lead, { volume: 98, pan: 62, reverb: 80 });
  instrument(song, 1, s.palette.second, { volume: 76, pan: 50, reverb: 70 });
  instrument(song, 2, s.palette.bass, { volume: 80, pan: 64, reverb: 50 });
  instrument(song, 3, s.palette.color, { volume: 74, pan: 88, reverb: 75 });
  instrument(song, 4, GM.oohs, { volume: 80, pan: 70, reverb: 80 });
  if (s.mythic) instrument(song, 5, GM.choir, { volume: 66, pan: 56, reverb: 85 });

  // Bell-call: two solo bell strikes, the choir swelling in under them.
  const call = pickup(song, OPEN_BEATS, "V");
  note(call, 3, 0, 1.5, pitch(call.k, 4, 1), 78, { exact: true });
  note(call, 3, 0.5, 1.5, pitch(call.k, 7, 1), 70, { exact: true });
  pad(call, { ch: 4, center: 62, vel: 40 });
  for (let i = 0; i <= 8; i += 1) cc(call, 4, (OPEN_BEATS * i) / 8, 11, 30 + (97 * i) / 8);

  if (s.mythic) {
    const bars = mythicBars(s, OPEN_BEATS, END_BEATS);
    const sec = section(song, "intro", bars, CLIMB);
    const climbing = [];
    for (let bar = 0; bar < bars; bar += 1) for (const [degree, beats] of motif) climbing.push([degree + (bar % CLIMB.length), beats]);
    line(sec, { ch: 0, notes: climbing, octave, vel: 94 });
    line(sec, { ch: 5, notes: climbing, octave: octave + 1, vel: 70 });
    line(sec, { ch: 3, notes: climbing.map(([degree, beats]) => [degree + 2, beats]), octave: octave + 2, vel: 44 });
    chorale(sec);
  }

  // The chorale: organ pads, choir block chords and slow bass roots under the phrase.
  const body = section(song, "intro", s.bars, s.prog);
  line(body, { ch: 0, notes, octave, vel: 90 });
  chorale(body);

  // Amen: the fourth, then the tonic held by the choir and the organ to the bar line, fading with no hit.
  const amen = pickup(song, PLAGAL_BEATS, "IV");
  comp(amen, { ch: 4, hits: [[0, PLAGAL_BEATS - 0.05, 1]], center: 62, vel: 66 });
  pad(amen, { ch: 1, center: 58, vel: 44 });
  const hold = END_BEATS - PLAGAL_BEATS;
  const home = pickup(song, hold, "I");
  comp(home, { ch: 4, hits: [[0, hold - 0.05, 1]], center: 62, vel: 70 });
  pad(home, { ch: 1, center: 58, vel: 50 });
  note(home, 2, 0, hold - 0.05, pitch(home.k, 0, -2), 70, { exact: true });
  for (let i = 0; i <= 8; i += 1) cc(home, 4, (hold * i) / 8, 11, 127 - (80 * i) / 8);

  return { song };
}

/** The hymn's body: an organ pad, choir blocks on the half bar and a bass root held under each chord. */
function chorale(sec) {
  pad(sec, { ch: 1, center: 58, vel: 46 });
  comp(sec, { ch: 4, hits: [[0, 1.9, 1], [2, 1.9, 0.9]], center: 64, vel: 52 });
  roots(sec, { ch: 2, octave: -2, vel: 66 });
}

export const FAMILY = {
  id: "hymn",
  palette: { lead: GM.choir, second: GM.organ, bass: GM.contrabass, color: GM.bells, style: "chorale", modes: ["major", "lydian"], feel: "slow", center: 67 },
  descriptors: { opening: "bell-call", ending: "amen", accompaniment: "chorale", meters: [4], forces: "choir and organ" },
  build: hymnIntro,
};
