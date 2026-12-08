// The quickdraw family's card intros (R1352, R5827000, R5832000).
// ../README.md says who owns this file.
//
// A western showdown, not a fanfare (R5832000): a whistle call and a whip-crack for the
// opening, a root-and-fifth trot under the lead with off-beat steel strums and block
// hooves, and a showdown unison for the ending. No timpani, cymbal riser, brass, choir or
// orchestra hit anywhere, and the motif is never played: the lead's western arc repeats a
// note or leaps inside every run of six, so it steps out none of INTRO_CONTOURS.

import { DR, DRUMS, GM, KIT, bass, comp, createSong, drums, instrument, line, note, section } from "../../compose.mjs";
import { key, pitch } from "../../theory.mjs";
import { glintRun, holdCadence, lastBarOf, mythicBars, octaveFor, pickup } from "../gestures.mjs";

/** R5832000: the opening this family declares, a whistle call answered by a whip-crack. */
export const QUICKDRAW_OPENING = "whistle-call-and-whip-crack";
/** R5832000: the ending this family declares, the whole band striking the tonic in unison. */
export const QUICKDRAW_ENDING = "showdown-unison";
/** R5832000: the accompaniment this family declares, a root-and-fifth trot with steel strums. */
export const QUICKDRAW_ACCOMPANIMENT = "trot";
/** R5832000: the whistle call's length in beats (the opening, before the body). */
export const QUICKDRAW_OPEN_BEATS = 2;
/** R5832000: the meter every quickdraw intro plays in (the trot is written in four). */
export const QUICKDRAW_BEATS_PER_BAR = 4;
/**
 * R5832000: the showdown unison's length in beats (the ending, after the body or a Mythic's
 * restatement): what the whistle call left of its bar, so the music hands off on a bar line
 * (R631); its gesture is struck where it always was and the rest of the bar held.
 */
export const QUICKDRAW_END_BEATS = QUICKDRAW_BEATS_PER_BAR - (QUICKDRAW_OPEN_BEATS % QUICKDRAW_BEATS_PER_BAR) || QUICKDRAW_BEATS_PER_BAR;
/** R5832000: the channels, past the drums. */
export const QUICKDRAW_CH = { lead: 0, steel: 1, bass: 2, banjo: 3, glint: 6 };

/** R5832000: the whistle call, degrees of the key and beats, answered by the whip-crack. */
const QUICKDRAW_CALL = [[7, 0.5], [4, 0.5], [5, 1]];
/** R5832000: the whip-crack's beat in the opening, just ahead of the downbeat. */
const QUICKDRAW_CRACK_AT = 1.75;
/** R5832000: the set's glint into the cadence: its notes, and where its sweep starts in the last bar. */
const QUICKDRAW_GLINT_NOTES = 5;
const QUICKDRAW_GLINT_LEAD_BEATS = 0.625;
const QUICKDRAW_GLINT_CENTER = 70;

/** R5832000: the opening: the whistle's call on the lead, cracked shut by the whip. */
function whistleCall(song, s) {
  const sec = pickup(song, QUICKDRAW_OPEN_BEATS, "V");
  line(sec, { ch: QUICKDRAW_CH.lead, notes: QUICKDRAW_CALL, octave: s.leadOctave, vel: 84 });
  note(sec, DRUMS, QUICKDRAW_CRACK_AT, 0.2, DR.stick, 92, { exact: true });
}

/** R5832000: the trot under the lead: root-and-fifth bass, off-beat steel strums, block hooves. */
function trotBody(sec) {
  const last = lastBarOf(sec);
  comp(sec, { ch: QUICKDRAW_CH.steel, hits: [[1, 0.3, 0.8], [3, 0.3, 0.75]], center: 60, vel: 52, until: last });
  holdCadence(sec, QUICKDRAW_CH.steel, 60, 54);
  bass(sec, { ch: QUICKDRAW_CH.bass, pattern: [[0, "R", 0.9, 1], [1, "5", 0.45, 0.8], [2, "R", 0.9, 0.9], [3, "5", 0.45, 0.75]], vel: 74 });
  drums(sec, {
    pattern: [[0, DR.blockLo, 54], [0.75, DR.blockHi, 40], [1, DR.blockLo, 48], [2, DR.blockLo, 54], [2.75, DR.blockHi, 40], [3, DR.blockLo, 48]],
    skip: (bar) => bar === sec.bars - 1,
  });
}

/** R5832000: the set's glint, swept up the chord the cadence leaves, five notes of `s.glint`. */
function quickdrawGlint(sec) {
  glintRun(sec, QUICKDRAW_CH.glint, lastBarOf(sec) - QUICKDRAW_GLINT_LEAD_BEATS, { count: QUICKDRAW_GLINT_NOTES, center: QUICKDRAW_GLINT_CENTER, vel: 46 });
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
 * R5832000: a Mythic's growth: it restates the tune. As many extra bars as hold its file
 * to the limits' Mythic minimum, the lead stating the melody again with the banjo doubling
 * it an octave up, over the same trot. Bigger in its own western voice, not an orchestra.
 */
function quickdrawRestatement(song, s, bars) {
  const sec = section(song, "intro", bars, s.prog);
  const notes = restateMelody(s.melody, bars * s.bpb);
  line(sec, { ch: QUICKDRAW_CH.lead, notes, octave: s.leadOctave, vel: 96 });
  line(sec, { ch: QUICKDRAW_CH.banjo, notes, octave: s.leadOctave + 1, vel: 60 });
  trotBody(sec);
}

/** R5832000: the ending: the tonic struck in unison, a last whip-crack and a crash. */
function showdownHold(song, s) {
  const sec = pickup(song, QUICKDRAW_END_BEATS, "I");
  const hold = QUICKDRAW_END_BEATS - 0.05;
  note(sec, QUICKDRAW_CH.lead, 0, hold, pitch(sec.k, s.melody[s.melody.length - 1][0], s.leadOctave), 96, { exact: true });
  comp(sec, { ch: QUICKDRAW_CH.steel, hits: [[0, hold, 1]], center: 60, vel: 72 });
  bass(sec, { ch: QUICKDRAW_CH.bass, pattern: [[0, "R", hold, 1]], vel: 80 });
  note(sec, DRUMS, 0, 0.2, DR.stick, 96, { exact: true });
  note(sec, DRUMS, 0, 0.25, DR.crash, 90, { exact: true });
}

/** A quickdraw intro: the whistle call, the trot under the lead, a Mythic's restatement, the showdown (R5832000). */
export function quickdrawBuild(s) {
  if (s.bpb !== QUICKDRAW_BEATS_PER_BAR) throw new Error(`intro ${s.card.card}: the quickdraw family plays in ${QUICKDRAW_BEATS_PER_BAR}, not ${s.bpb}`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode) });
  song.reverb = { room: 0.72, damp: 0.38, width: 1, level: 0.58 };
  s.leadOctave = octaveFor(song.key, s.melody, s.palette.center);
  instrument(song, QUICKDRAW_CH.lead, s.palette.lead, { volume: 100, pan: 62, reverb: 55 });
  instrument(song, QUICKDRAW_CH.steel, s.palette.second, { volume: 80, pan: 50, reverb: 60 });
  instrument(song, QUICKDRAW_CH.bass, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
  instrument(song, QUICKDRAW_CH.banjo, s.palette.color, { volume: 76, pan: 84, reverb: 65 });
  instrument(song, QUICKDRAW_CH.glint, s.glint, { volume: 66, pan: 30, reverb: 70 });
  instrument(song, DRUMS, KIT.standard, { volume: 84, reverb: 45 });

  whistleCall(song, s);
  const sec = section(song, "intro", s.bars, s.prog);
  line(sec, { ch: QUICKDRAW_CH.lead, notes: s.melody, octave: s.leadOctave, vel: 90 });
  trotBody(sec);
  quickdrawGlint(sec);
  if (s.mythic) quickdrawRestatement(song, s, mythicBars(s, QUICKDRAW_OPEN_BEATS, QUICKDRAW_END_BEATS));
  showdownHold(song, s);
  return { song };
}

export const FAMILY = {
  id: "quickdraw",
  palette: { lead: GM.whistle, second: GM.steel, bass: GM.acBass, color: GM.banjo, style: "trot", modes: ["mixolydian", "dorian"], feel: "fast", center: 76 },
  descriptors: { opening: QUICKDRAW_OPENING, ending: QUICKDRAW_ENDING, accompaniment: QUICKDRAW_ACCOMPANIMENT, meters: [QUICKDRAW_BEATS_PER_BAR], forces: "western folk" },
  build: quickdrawBuild,
};
