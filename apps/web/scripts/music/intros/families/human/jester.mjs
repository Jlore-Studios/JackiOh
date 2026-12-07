// The human jester's sub-style: a bassoon's oom-pah with a xylophone's pratfall (R5831000).
// This is Silly Silas's own palette.

import {
  DR, DRUMS, GM, KIT,
  bass, comp, drums, instrument, line, melodic, note,
} from "../../../compose.mjs";
import { droop, glintRun, octaveFor } from "../../gestures.mjs";
import { pitch } from "../../../theory.mjs";

/** The tune's first bar, the material the Mythic version grows from. */
function firstBar(melody, bpb) {
  const out = [];
  let t = 0;
  for (const [d, b] of melody) {
    if (t >= bpb - 1e-9) break;
    out.push([d, Math.min(b, bpb - t)]);
    t += b;
  }
  return out;
}

export const SUB = {
  id: "jester",
  palette: {
    lead: GM.bassoon, second: GM.pizz, bass: GM.tuba, color: GM.xylophone,
    style: "jester", modes: ["major", "mixolydian"], feel: "fast", center: 58,
  },
  setup(song, s) {
    instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 55 });
    instrument(song, 1, s.palette.second, { volume: 78, pan: 50, reverb: 60 });
    instrument(song, 2, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
    instrument(song, 3, s.palette.color, { volume: 76, pan: 84, reverb: 60 });
    instrument(song, 7, s.palette.extra ?? GM.clarinet, { volume: 70, pan: 44, reverb: 65 });
    instrument(song, DRUMS, KIT.standard, { volume: 84, reverb: 45 });
  },
  open(sec) {
    // A xylophone glissando, woodblocks and a short snare roll.
    glintRun(sec, 3, 0, { count: 6, step: 0.125 });
    note(sec, DRUMS, 0, 0.25, DR.blockHi, 62, { exact: true });
    note(sec, DRUMS, 0.5, 0.25, DR.blockLo, 62, { exact: true });
    note(sec, DRUMS, 1, 0.25, DR.blockHi, 66, { exact: true });
    note(sec, DRUMS, 1.5, 0.25, DR.blockLo, 66, { exact: true });
    for (let i = 0; i < 4; i += 1) note(sec, DRUMS, 1 + i * 0.25, 0.2, DR.snare, 40 + (40 * i) / 3, { exact: true });
  },
  accompany(sec) {
    const last = (sec.bars - 1) * sec.song.beatsPerBar;
    bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [2, "R", 0.45, 0.9]], vel: 76 });
    comp(sec, { ch: 1, hits: [[1, 0.25, 0.9], [3, 0.25, 0.8]], center: 64, vel: 52, until: last });
    comp(sec, { ch: 1, hits: [[0, 1.9, 1]], center: 64, vel: 54, from: last });
    drums(sec, { pattern: [[0, DR.kick, 70], [1, DR.snare, 50], [2, DR.kick, 70], [3, DR.snare, 50]] });
  },
  close(sec, s) {
    // Bassoon and tuba on the tonic with a droop, then a ba-dum-tss.
    note(sec, 0, 0, 1, melodic(sec, 0, 0, s.leadOctave), 88, { exact: true });
    note(sec, 2, 0, 1, pitch(sec.k, 0, -2), 84, { exact: true });
    droop(sec, 0, 0.25);
    note(sec, DRUMS, 1, 0.25, DR.snare, 80, { exact: true });
    note(sec, DRUMS, 1.25, 0.25, DR.kick, 84, { exact: true });
    note(sec, DRUMS, 1.5, 0.25, DR.crash, 76, { exact: true });
  },
  grow(sec, s) {
    // Double-time oom-pah with a clarinet doubling the call in parallel thirds.
    bass(sec, {
      ch: 2,
      pattern: [
        [0, "R", 0.4, 1], [0.5, "5", 0.4, 0.8], [1, "R", 0.4, 0.9], [1.5, "5", 0.4, 0.8],
        [2, "R", 0.4, 1], [2.5, "5", 0.4, 0.8], [3, "R", 0.4, 0.9], [3.5, "5", 0.4, 0.8],
      ],
      vel: 74,
    });
    drums(sec, { pattern: [[0, DR.kick, 70], [1, DR.snare, 50], [2, DR.kick, 70], [3, DR.snare, 50]] });
    const first = firstBar(s.melody, sec.song.beatsPerBar);
    const oct = s.leadOctave ?? octaveFor(sec.k, first, s.palette.center);
    const bpb = sec.song.beatsPerBar;
    for (let bar = 0; bar < sec.bars; bar += 1) {
      line(sec, { ch: 7, notes: first.map(([d, b]) => [d + 2, b]), octave: oct, vel: 68, at: bar * bpb });
    }
  },
};
