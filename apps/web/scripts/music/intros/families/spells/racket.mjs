// The racket family's card intros (R5835005): the Field Spells that are a scheme run for money, a till, a
// vault, a vending machine, a job to apply for, scored as a street band. A clarinet over an accordion's
// oom-pah, a tuba, bells for the register; a shutter's snare clatter and a coin open it, a till's ring
// and one band hit close it. No timpani, riser, crash or tutti.
// ../../README.md says who owns this file.

import { DR, DRUMS, GM, KIT, bass, comp, line, note, section } from "../../../compose.mjs";
import { pitch } from "../../../theory.mjs";
import { holdCadence, introDrums, lastBarOf, mythicBars, onLastBar, pickup, setGlint } from "../../gestures.mjs";
import { barOf, endingBeats, setup, strike } from "./_craft.mjs";

/** R5835005: the opening this family declares, a shutter's snare clatter and a coin dropped. */
export const RACKET_OPENING = "shutter-clatter";
/** R5835005: the ending this family declares, the till's bell and one band hit. */
export const RACKET_ENDING = "till-ring";
/** R5835005: the accompaniment this family declares, the hustle: accordion oom-pah, a tuba, a shuffling kit. */
export const RACKET_ACCOMPANIMENT = "hustle";
/** The clatter's length in beats, its snare strokes and the coin's two glock notes (when, degree). */
const RACKET_PICKUP_BEATS = 1;
const RACKET_CLATTER = [0, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75];
const RACKET_COIN = [[0.75, 9], [0.875, 11]];
const RACKET_COIN_CH = 7;
const RACKET_BELL_VEL = 96;

export const FAMILY = {
  id: "racket",
  palette: { lead: GM.clarinet, second: GM.accordion, bass: GM.tuba, color: GM.bells, style: "hustle", modes: ["mixolydian", "dorian", "minor"], feel: "fast", center: 70 },
  descriptors: { opening: RACKET_OPENING, ending: RACKET_ENDING, accompaniment: RACKET_ACCOMPANIMENT, meters: [4], forces: "street band" },
  build(s) {
    const song = setup(s, {
      room: 0.4, damp: 0.5, level: 0.34,
      voices: { 0: [s.palette.lead, 98, 60, 30], 1: [s.palette.second, 80, 44, 30], 2: [s.palette.bass, 86, 66, 18], 3: [s.palette.color, 70, 88, 40], 6: [s.glint, 58, 30, 40], [RACKET_COIN_CH]: [GM.glock, 70, 94, 50] },
      kit: KIT.standard,
    });
    // The shutter rattles up and a coin drops: a snare roll of thirty-seconds, then two glock notes.
    const open = pickup(song, RACKET_PICKUP_BEATS, "V");
    RACKET_CLATTER.forEach((at, i) => note(open, DRUMS, at, 0.1, DR.snare, 30 + 6 * i, { exact: true }));
    for (const [at, degree] of RACKET_COIN) note(open, RACKET_COIN_CH, at, 0.3, pitch(open.k, degree, 1), 72, { exact: true });
    const ending = endingBeats(s, RACKET_PICKUP_BEATS);

    // A Mythic's preface: the clarinet plays the melody bar by bar with the accordion doubling it an octave down, the band stomping under.
    if (s.mythic) {
      const n = mythicBars(s, RACKET_PICKUP_BEATS, ending);
      const sec = section(song, "intro", n, s.prog);
      for (let bar = 0; bar < n; bar += 1) {
        const phrase = barOf(s.melody, bar, s.bpb);
        line(sec, { ch: 0, notes: phrase, octave: s.leadOctave, vel: 88, at: bar * s.bpb, legato: 0.8 });
        line(sec, { ch: 1, notes: phrase, octave: s.leadOctave - 1, vel: 72, at: bar * s.bpb, legato: 0.8 });
      }
      bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [1, "5", 0.45, 0.8], [2, "R", 0.45, 0.95], [3, "5", 0.45, 0.8]], vel: 78 });
      introDrums(sec, [[0, DR.kick, 78], [1, DR.snare, 66], [2, DR.kick, 74], [3, DR.snare, 66], [0.5, DR.hat, 40], [1.5, DR.hat, 34], [2.5, DR.hat, 40], [3.5, DR.hat, 34]]);
    }

    const sec = section(song, "intro", s.bars, s.prog);
    const last = lastBarOf(sec);
    line(sec, { ch: 0, notes: s.melody, octave: s.leadOctave, vel: 94, legato: 0.8 });
    bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [2, "5", 0.45, 0.9]], vel: 78 });
    comp(sec, { ch: 1, hits: [[1, 0.3, 0.9], [3, 0.3, 0.8]], center: 60, vel: 56, until: last });
    holdCadence(sec, 1, 60, 48);
    introDrums(sec, [[0, DR.kick, 74], [1, DR.snare, 62], [2, DR.kick, 70], [3, DR.snare, 62], [0.5, DR.hat, 36], [1.5, DR.hat, 30], [2.5, DR.hat, 36], [3.5, DR.hat, 30]], { skip: onLastBar(sec) });
    setGlint(sec);

    // The till rings: a bell on the tonic, the accordion and tuba hitting the chord once with the kick and snare, held to the bar line.
    const till = pickup(song, ending, "I");
    note(till, 0, 0, ending - 0.05, pitch(till.k, s.melody[s.melody.length - 1][0], s.leadOctave), 90, { exact: true });
    note(till, 3, 0, ending - 0.05, pitch(till.k, 7, 1), RACKET_BELL_VEL, { exact: true });
    strike(till, 1, "I", { dur: ending - 0.05, center: 60, vel: 80 });
    note(till, 2, 0, ending - 0.05, pitch(till.k, 0, -2), 88, { exact: true });
    note(till, DRUMS, 0, 0.25, DR.kick, 100, { exact: true });
    note(till, DRUMS, 0, 0.25, DR.snare, 90, { exact: true });
    return { song };
  },
};
