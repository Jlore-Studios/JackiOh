// The workshop family's card intros (R5835002): the Spells that craft, assemble or open a box, scored
// at a workbench. A music box over xylophone ticks, a bouncing acoustic bass and a glockenspiel's
// sparkle, woodblocks keeping the beat; a toolbox's rattle opens it and a lid shuts it.
// ../../README.md says who owns this file.

import { DR, DRUMS, GM, KIT, arp, bass, comp, line, note, section } from "../../../compose.mjs";
import { pitch } from "../../../theory.mjs";
import { holdCadence, introDrums, lastBarOf, mythicBars, onLastBar, pickup, setGlint } from "../../gestures.mjs";
import { barOf, endingBeats, setup } from "./_craft.mjs";

/** R5835002: the opening this family declares, a toolbox's rattle of woodblocks. */
export const WORKSHOP_OPENING = "toolbox-rattle";
/** R5835002: the ending this family declares, two glock notes falling and a wooden lid shut. */
export const WORKSHOP_ENDING = "lid-shut";
/** R5835002: the accompaniment this family declares, the tinker: xylophone ticks, a bouncing bass, woodblock beats. */
export const WORKSHOP_ACCOMPANIMENT = "tinker";
/** The rattle's length in beats and where its woodblocks fall. */
const WORKSHOP_PICKUP_BEATS = 1;
const WORKSHOP_RATTLE = [[0, DR.blockLo, 54], [0.25, DR.blockHi, 46], [0.5, DR.blockLo, 58], [0.625, DR.blockHi, 44], [0.75, DR.blockHi, 52], [0.875, DR.claves, 62]];
const WORKSHOP_COUNTER_CH = 7;

export const FAMILY = {
  id: "workshop",
  palette: { lead: GM.musicBox, second: GM.xylophone, bass: GM.acBass, color: GM.glock, style: "tinker", modes: ["major", "mixolydian", "lydian"], feel: "fast", center: 79 },
  descriptors: { opening: WORKSHOP_OPENING, ending: WORKSHOP_ENDING, accompaniment: WORKSHOP_ACCOMPANIMENT, meters: [4], forces: "music box and workbench percussion" },
  build(s) {
    const song = setup(s, {
      room: 0.45, damp: 0.5, level: 0.4,
      voices: { 0: [s.palette.lead, 98, 60, 45], 1: [s.palette.second, 74, 44, 30], 2: [s.palette.bass, 84, 64, 15], 3: [s.palette.color, 62, 88, 55], 6: [s.glint, 60, 30, 55], [WORKSHOP_COUNTER_CH]: [GM.marimba, 66, 76, 35] },
      kit: KIT.standard,
    });
    const open = pickup(song, WORKSHOP_PICKUP_BEATS, "V");
    for (const [at, drum, vel] of WORKSHOP_RATTLE) note(open, DRUMS, at, 0.1, drum, vel, { exact: true });
    const ending = endingBeats(s, WORKSHOP_PICKUP_BEATS);

    // A Mythic's preface: the music box and the glockenspiel (an octave up) state the melody bar by bar, a marimba answering in contrary motion.
    if (s.mythic) {
      const n = mythicBars(s, WORKSHOP_PICKUP_BEATS, ending);
      const sec = section(song, "intro", n, s.prog);
      for (let bar = 0; bar < n; bar += 1) {
        const phrase = barOf(s.melody, bar, s.bpb);
        line(sec, { ch: 0, notes: phrase, octave: s.leadOctave, vel: 84, at: bar * s.bpb, legato: 0.85 });
        line(sec, { ch: 3, notes: phrase, octave: s.leadOctave + 1, vel: 50, at: bar * s.bpb, legato: 0.6 });
        line(sec, { ch: WORKSHOP_COUNTER_CH, notes: phrase.map(([d, b]) => [3 - d, b]), octave: s.leadOctave, vel: 58, at: bar * s.bpb, legato: 0.5 });
      }
      bass(sec, { ch: 2, pattern: [[0, "R", 0.4, 1], [2, "5", 0.4, 0.85]], vel: 64 });
      introDrums(sec, [[0, DR.blockLo, 50], [1, DR.blockHi, 40], [2, DR.blockLo, 46], [3, DR.blockHi, 40]]);
    }

    const sec = section(song, "intro", s.bars, s.prog);
    const last = lastBarOf(sec);
    line(sec, { ch: 0, notes: s.melody, octave: s.leadOctave, vel: 92, legato: 0.85 });
    comp(sec, { ch: 1, hits: [[0.5, 0.2, 0.8], [1.5, 0.2, 0.6], [2.5, 0.2, 0.8], [3.5, 0.2, 0.6]], center: 66, vel: 46, until: last });
    holdCadence(sec, 1, 66, 40);
    bass(sec, { ch: 2, pattern: [[0, "R", 0.4, 1], [1, "5", 0.4, 0.75], [2, "R", 0.4, 0.9], [3, "5", 0.4, 0.75]], vel: 68 });
    arp(sec, { ch: 3, step: 0.25, pattern: [4, 5, 3, 5], center: 74, vel: 28, gate: 0.5, until: last });
    introDrums(sec, [[0, DR.blockLo, 48], [1, DR.blockHi, 38], [2, DR.blockLo, 44], [3, DR.blockHi, 38], [3.5, DR.claves, 32]], { skip: onLastBar(sec) });
    setGlint(sec);

    // The lid shuts: two glock notes falling, a block and a stick, the music box's tonic left ringing.
    const lid = pickup(song, ending, "I");
    note(lid, 0, 0, ending - 0.05, pitch(lid.k, s.melody[s.melody.length - 1][0], s.leadOctave), 80, { exact: true });
    note(lid, 3, 0.5, 0.4, pitch(lid.k, 4, s.leadOctave + 1), 60, { exact: true });
    note(lid, 3, 0.75, 0.6, pitch(lid.k, 2, s.leadOctave + 1), 56, { exact: true });
    note(lid, DRUMS, 1, 0.1, DR.blockLo, 100, { exact: true });
    note(lid, DRUMS, 1, 0.1, DR.stick, 84, { exact: true });
    return { song };
  },
};
