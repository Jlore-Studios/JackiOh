// The hymn family's card intros (R5835001): the Spells that heal, answer a prayer, raise the fallen or
// rally the faithful, scored as a hymn. A choir over a church organ, a cello's pedal and a harp rolling
// underneath, no drums at all; one bell and a swelling choir open it, a plagal amen closes it.
// ../../README.md says who owns this file.

import { GM, arp, bass, cc, line, note, pad, section } from "../../../compose.mjs";
import { pitch } from "../../../theory.mjs";
import { lastBarOf, mythicBars, pickup, setGlint } from "../../gestures.mjs";
import { barOf, endingBeats, setup, strike } from "./_craft.mjs";

/** R5835001: the opening this family declares, one bell struck as the choir swells in. */
export const HYMN_OPENING = "candle-light";
/** R5835001: the ending this family declares, the plagal amen (IV then I) held, with no crash. */
export const HYMN_ENDING = "amen-hold";
/** R5835001: the accompaniment this family declares, a hymn's organ chords over a cello pedal and a rolling harp. */
export const HYMN_ACCOMPANIMENT = "hymn";
/** The candle's length in beats, the swell's steps and its expression range (CC11). */
const HYMN_PICKUP_BEATS = 1;
const HYMN_SWELL_STEPS = 8;
const HYMN_SWELL_FROM = 24;
const HYMN_SWELL_TO = 110;
/** How many degrees up (a third) a Mythic's preface sings the closing phrase. */
const HYMN_THIRD = 2;
/** The amen's IV, in beats, before the I that is held. */
const HYMN_AMEN_IV_BEATS = 1;
const HYMN_BELL_CH = 5;
const HYMN_OOHS_CH = 7;

export const FAMILY = {
  id: "hymn",
  palette: { lead: GM.choir, second: GM.churchOrgan, bass: GM.cello, color: GM.harp, style: "hymn", modes: ["major", "lydian", "mixolydian"], feel: "slow", center: 72 },
  descriptors: { opening: HYMN_OPENING, ending: HYMN_ENDING, accompaniment: HYMN_ACCOMPANIMENT, meters: [4], forces: "choir and organ" },
  build(s) {
    const song = setup(s, {
      room: 0.85, damp: 0.3, level: 0.6,
      voices: { 0: [s.palette.lead, 96, 64, 80], 1: [s.palette.second, 70, 50, 70], 2: [s.palette.bass, 78, 64, 40], 3: [s.palette.color, 64, 84, 70], 6: [s.glint, 56, 30, 75], [HYMN_BELL_CH]: [GM.bells, 70, 90, 85], [HYMN_OOHS_CH]: [GM.oohs, 60, 40, 85] },
    });
    // The candle: one bell on the dominant, a choir swelling in under it.
    const open = pickup(song, HYMN_PICKUP_BEATS, "V");
    note(open, HYMN_BELL_CH, 0, 1.5, pitch(open.k, 4, 1), 74, { exact: true });
    pad(open, { ch: HYMN_OOHS_CH, center: 62, vel: 50 });
    for (let i = 0; i <= HYMN_SWELL_STEPS; i += 1) cc(open, HYMN_OOHS_CH, (HYMN_PICKUP_BEATS * i) / HYMN_SWELL_STEPS, 11, HYMN_SWELL_FROM + ((HYMN_SWELL_TO - HYMN_SWELL_FROM) * i) / HYMN_SWELL_STEPS);
    const ending = endingBeats(s, HYMN_PICKUP_BEATS);

    // A Mythic's preface: the choir and organ sing the melody's closing phrase a third up, over the cello's pedal, bar after bar.
    if (s.mythic) {
      const n = mythicBars(s, HYMN_PICKUP_BEATS, ending);
      const sec = section(song, "intro", n, s.prog);
      for (let bar = 0; bar < n; bar += 1) {
        const phrase = barOf(s.melody, -1, s.bpb).map(([d, b]) => [d + HYMN_THIRD, b]);
        line(sec, { ch: 0, notes: phrase, octave: s.leadOctave, vel: 84 + 3 * bar, at: bar * s.bpb, legato: 1 });
        line(sec, { ch: 1, notes: phrase, octave: s.leadOctave - 1, vel: 56, at: bar * s.bpb, legato: 1 });
      }
      bass(sec, { ch: 2, pattern: [[0, "R", s.bpb - 0.1, 1]], vel: 66 });
      pad(sec, { ch: 1, center: 55, vel: 40 });
    }

    const sec = section(song, "intro", s.bars, s.prog);
    const last = lastBarOf(sec);
    line(sec, { ch: 0, notes: s.melody, octave: s.leadOctave, vel: 88, legato: 1 });
    pad(sec, { ch: 1, center: 55, vel: 46 });
    bass(sec, { ch: 2, pattern: [[0, "R", s.bpb - 0.1, 1]], vel: 64 });
    arp(sec, { ch: 3, step: 0.5, pattern: [0, 1, 2, 1], center: 60, vel: 34, gate: 1.8, until: last });
    setGlint(sec);

    // The amen: IV for a beat, then I held to the bar line, the cello under it, the harp's last roll, no crash.
    const amen = pickup(song, ending, "I");
    strike(amen, 0, "IV", { dur: HYMN_AMEN_IV_BEATS, center: 64, vel: 78 });
    strike(amen, 1, "IV", { dur: HYMN_AMEN_IV_BEATS, center: 55, vel: 56 });
    strike(amen, 0, "I", { at: HYMN_AMEN_IV_BEATS, dur: ending - HYMN_AMEN_IV_BEATS - 0.05, center: 64, vel: 84 });
    strike(amen, 1, "I", { at: HYMN_AMEN_IV_BEATS, dur: ending - HYMN_AMEN_IV_BEATS - 0.05, center: 55, vel: 60 });
    note(amen, 2, 0, HYMN_AMEN_IV_BEATS, pitch(amen.k, 3, -2), 66, { exact: true });
    note(amen, 2, HYMN_AMEN_IV_BEATS, ending - HYMN_AMEN_IV_BEATS - 0.05, pitch(amen.k, 0, -2), 72, { exact: true });
    return { song };
  },
};
