// The quickdraw family's card intros (R1352, R5827000, R5832000): a western showdown. ../README.md says who owns this file.

import { DR, DRUMS, GM, KIT, bass, comp, createSong, drums, instrument, line, note, section } from "../../compose.mjs";
import { key, pitch } from "../../theory.mjs";
import { glintRun, holdCadence, lastBarOf, mythicBars, octaveFor, pickup } from "../gestures.mjs";

/** R5832000: the opening. */
export const QUICKDRAW_OPENING = "whistle-call-and-whip-crack";
/** R5832000: the ending. */
export const QUICKDRAW_ENDING = "showdown-unison";
/** R5832000: the accompaniment. */
export const QUICKDRAW_ACCOMPANIMENT = "trot";
/** R5832000: the whistle call's length in beats. */
export const QUICKDRAW_OPEN_BEATS = 2;
/** R5832000: the meter. */
export const QUICKDRAW_BEATS_PER_BAR = 4;
/** R5832000, R631: the unison's length in beats, filling the bar. */
export const QUICKDRAW_END_BEATS = QUICKDRAW_BEATS_PER_BAR - (QUICKDRAW_OPEN_BEATS % QUICKDRAW_BEATS_PER_BAR) || QUICKDRAW_BEATS_PER_BAR;
/** R5832000: the channels. */
export const QUICKDRAW_CH = { lead: 0, steel: 1, bass: 2, banjo: 3, glint: 6 };

/** R5832000: the whistle call, as [degree, beats]. */
const QUICKDRAW_CALL = [[7, 0.5], [4, 0.5], [5, 1]];
/** R5832000: the whip-crack's beat. */
const QUICKDRAW_CRACK_AT = 1.75;
/** R5832000: the set's glint. */
const QUICKDRAW_GLINT_NOTES = 5;
const QUICKDRAW_GLINT_LEAD_BEATS = 0.625;
const QUICKDRAW_GLINT_CENTER = 70;

/** The opening: a whistle call and a whip-crack. */
function whistleCall(song, s) {
  const sec = pickup(song, QUICKDRAW_OPEN_BEATS, "V");
  line(sec, { ch: QUICKDRAW_CH.lead, notes: QUICKDRAW_CALL, octave: s.leadOctave, vel: 84 });
  note(sec, DRUMS, QUICKDRAW_CRACK_AT, 0.2, DR.stick, 92, { exact: true });
}

/** The trot under the lead. */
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

/** The set's glint into the cadence. */
function quickdrawGlint(sec) {
  glintRun(sec, QUICKDRAW_CH.glint, lastBarOf(sec) - QUICKDRAW_GLINT_LEAD_BEATS, { count: QUICKDRAW_GLINT_NOTES, center: QUICKDRAW_GLINT_CENTER, vel: 46 });
}

/** A melody's first `beats` beats, cycled. */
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

/** A Mythic's growth: extra bars restating the tune, a banjo doubling it. */
function quickdrawRestatement(song, s, bars) {
  const sec = section(song, "intro", bars, s.prog);
  const notes = restateMelody(s.melody, bars * s.bpb);
  line(sec, { ch: QUICKDRAW_CH.lead, notes, octave: s.leadOctave, vel: 96 });
  line(sec, { ch: QUICKDRAW_CH.banjo, notes, octave: s.leadOctave + 1, vel: 60 });
  trotBody(sec);
}

/** The ending: the tonic in unison, a whip-crack and a crash. */
function showdownHold(song, s) {
  const sec = pickup(song, QUICKDRAW_END_BEATS, "I");
  const hold = QUICKDRAW_END_BEATS - 0.05;
  note(sec, QUICKDRAW_CH.lead, 0, hold, pitch(sec.k, s.melody[s.melody.length - 1][0], s.leadOctave), 96, { exact: true });
  comp(sec, { ch: QUICKDRAW_CH.steel, hits: [[0, hold, 1]], center: 60, vel: 72 });
  bass(sec, { ch: QUICKDRAW_CH.bass, pattern: [[0, "R", hold, 1]], vel: 80 });
  note(sec, DRUMS, 0, 0.2, DR.stick, 96, { exact: true });
  note(sec, DRUMS, 0, 0.25, DR.crash, 90, { exact: true });
}

/** R5832000: builds a quickdraw intro. */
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
