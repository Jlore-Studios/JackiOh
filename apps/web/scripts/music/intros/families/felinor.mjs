// The felinor family's card intros (R1352, R5827000, R5832001).
// ../README.md says who owns this file.
//
// A sneaking pizzicato, not a fanfare (R5832001): a pizz fragment sneaking in with a
// triangle for the opening, off-beat violin comping with a walking bass and claves under
// the lead, and a cheeky glockenspiel tag for the ending. No timpani, cymbal riser,
// brass, choir or orchestra hit anywhere, and the motif is never played: the lead moves
// by step and pounces, repeating a note or leaping inside every run of six, so it steps
// out none of INTRO_CONTOURS.

import { DR, DRUMS, GM, KIT, bass, comp, createSong, drums, instrument, line, note, section } from "../../compose.mjs";
import { key, pitch } from "../../theory.mjs";
import { glintRun, holdCadence, lastBarOf, mythicBars, octaveFor, pickup } from "../gestures.mjs";

/** R5832001: the opening this family declares, a pizzicato fragment sneaking in. */
export const FELINOR_OPENING = "pizz-sneak-in";
/** R5832001: the ending this family declares, the tonic held with a cheeky glockenspiel tag. */
export const FELINOR_ENDING = "cheeky-tag";
/** R5832001: the accompaniment this family declares, sneaking comping with a pouncing bass. */
export const FELINOR_ACCOMPANIMENT = "sneak-and-pounce";
/** R5832001: the sneak-in's length in beats (the opening, before the body). */
export const FELINOR_OPEN_BEATS = 1;
/** R5832001: the meter every felinor intro plays in (the sneak is written in four). */
export const FELINOR_BEATS_PER_BAR = 4;
/**
 * R5832001: the cheeky tag's length in beats (the ending, after the body or a Mythic's
 * restatement): what the sneak-in left of its bar, so the music hands off on a bar line (R631);
 * its gesture is struck where it always was and the rest of the bar held.
 */
export const FELINOR_END_BEATS = FELINOR_BEATS_PER_BAR - (FELINOR_OPEN_BEATS % FELINOR_BEATS_PER_BAR) || FELINOR_BEATS_PER_BAR;
/** R5832001: the channels, past the drums. */
export const FELINOR_CH = { lead: 0, violin: 1, bass: 2, glock: 3, glint: 6 };

/** R5832001: the sneak-in, degrees of the key and beats, landing on the tonic's downbeat. */
const FELINOR_SNEAK = [[4, 0.25], [2, 0.25], [0, 0.5]];
/** R5832001: the set's glint into the cadence: its notes, and where its sweep starts in the last bar. */
const FELINOR_GLINT_NOTES = 5;
const FELINOR_GLINT_LEAD_BEATS = 0.625;
const FELINOR_GLINT_CENTER = 70;
/** R5832001: the cheeky tag, degrees above the held tonic and beats, struck exact. */
const FELINOR_TAG = [[0, 0.5], [2, 0.5]];
const FELINOR_TAG_AT = 0.5;

/** R5832001: the opening: the pizzicato's fragment on the lead, a triangle marking the prowl. */
function sneakIn(song, s) {
  const sec = pickup(song, FELINOR_OPEN_BEATS, "V");
  line(sec, { ch: FELINOR_CH.lead, notes: FELINOR_SNEAK, octave: s.leadOctave, vel: 70 });
  note(sec, DRUMS, 0, 0.25, DR.triOpen, 46, { exact: true });
}

/** R5832001: the sneak under the lead: off-beat violin, a walking bass of eighths, claves. */
function sneakBody(sec) {
  const last = lastBarOf(sec);
  comp(sec, { ch: FELINOR_CH.violin, hits: [[1, 0.3, 0.8], [3, 0.3, 0.7]], center: 62, vel: 50, until: last });
  holdCadence(sec, FELINOR_CH.violin, 62, 46);
  bass(sec, {
    ch: FELINOR_CH.bass,
    pattern: [[0, "R", 0.45, 1], [0.5, "5", 0.45, 0.8], [1, "8", 0.45, 0.85], [1.5, "5", 0.45, 0.8], [2, "R", 0.45, 0.95], [2.5, "5", 0.45, 0.8], [3, "8", 0.45, 0.85], [3.5, "5", 0.45, 0.75]],
    vel: 70,
  });
  drums(sec, { pattern: [[0.5, DR.claves, 26], [1.5, DR.claves, 22], [2.5, DR.claves, 26], [3.5, DR.claves, 22]] });
}

/** R5832001: the set's glint, swept up the chord the cadence leaves, five notes of `s.glint`. */
function felinorGlint(sec) {
  glintRun(sec, FELINOR_CH.glint, lastBarOf(sec) - FELINOR_GLINT_LEAD_BEATS, { count: FELINOR_GLINT_NOTES, center: FELINOR_GLINT_CENTER, vel: 46 });
}

/** The first `beats` beats of a melody, cycled from its start, for a Mythic's restatement. */
function restateMelody(melody, beats) {
  const out = [];
  let total = 0;
  while (total < beats - 1e-9) {
    for (const [degree, length] of melody) {
      if (total >= beats - 1e-9) break;
      const take = Math.min(length, beats - total);
      out.push([degree, take]);
      total += take;
    }
  }
  return out;
}

/**
 * R5832001: a Mythic's growth: it pounces higher. As many extra bars as hold its file to
 * the limits' Mythic minimum, the lead restating the tune a third higher with an octave-up
 * grace on its first note, the glockenspiel doubling it above. Bigger by height, not an
 * orchestra.
 */
function felinorRestatement(song, s, bars) {
  const sec = section(song, "intro", bars, s.prog);
  const notes = restateMelody(s.melody, bars * s.bpb).map(([degree, length]) => [degree + 3, length]);
  note(sec, FELINOR_CH.lead, 0, 0.2, pitch(sec.k, notes[0][0], s.leadOctave + 1), 72, { exact: true });
  line(sec, { ch: FELINOR_CH.lead, notes, octave: s.leadOctave, vel: 96 });
  line(sec, { ch: FELINOR_CH.glock, notes, octave: s.leadOctave + 1, vel: 56 });
  sneakBody(sec);
}

/** R5832001: the ending: the tonic held, the glockenspiel's cheeky third-up tag over it. */
function cheekyTag(song, s) {
  const sec = pickup(song, FELINOR_END_BEATS, "I");
  const hold = FELINOR_END_BEATS - 0.05;
  note(sec, FELINOR_CH.lead, 0, hold, pitch(sec.k, s.melody[s.melody.length - 1][0], s.leadOctave), 90, { exact: true });
  let t = FELINOR_TAG_AT;
  for (const [degree, length] of FELINOR_TAG) {
    note(sec, FELINOR_CH.glock, t, length * 0.9, pitch(sec.k, degree, 1), 60, { exact: true });
    t += length;
  }
}

/** A felinor intro: the sneak-in, the sneak under the lead, a Mythic's higher restatement, the cheeky tag (R5832001). */
export function felinorBuild(s) {
  if (s.bpb !== FELINOR_BEATS_PER_BAR) throw new Error(`intro ${s.card.card}: the felinor family plays in ${FELINOR_BEATS_PER_BAR}, not ${s.bpb}`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode) });
  song.reverb = { room: 0.72, damp: 0.38, width: 1, level: 0.58 };
  s.leadOctave = octaveFor(song.key, s.melody, s.palette.center);
  instrument(song, FELINOR_CH.lead, s.palette.lead, { volume: 100, pan: 62, reverb: 55 });
  instrument(song, FELINOR_CH.violin, s.palette.second, { volume: 80, pan: 50, reverb: 60 });
  instrument(song, FELINOR_CH.bass, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
  instrument(song, FELINOR_CH.glock, s.palette.color, { volume: 76, pan: 84, reverb: 65 });
  instrument(song, FELINOR_CH.glint, s.glint, { volume: 66, pan: 30, reverb: 70 });
  instrument(song, DRUMS, KIT.brush, { volume: 84, reverb: 45 });

  sneakIn(song, s);
  const sec = section(song, "intro", s.bars, s.prog);
  line(sec, { ch: FELINOR_CH.lead, notes: s.melody, octave: s.leadOctave, vel: 90 });
  sneakBody(sec);
  felinorGlint(sec);
  if (s.mythic) felinorRestatement(song, s, mythicBars(s, FELINOR_OPEN_BEATS, FELINOR_END_BEATS));
  cheekyTag(song, s);
  return { song };
}

export const FAMILY = {
  id: "felinor",
  palette: { lead: GM.pizz, second: GM.violin, bass: GM.pizz, color: GM.glock, style: "sneak", modes: ["dorian", "major", "harmonic"], feel: "fast", center: 69 },
  descriptors: { opening: FELINOR_OPENING, ending: FELINOR_ENDING, accompaniment: FELINOR_ACCOMPANIMENT, meters: [FELINOR_BEATS_PER_BAR], forces: "pizzicato strings" },
  build: felinorBuild,
};
