// The human rogue's sub-style: a bandoneon's tango over contrabass and claves (R5831000).

import {
  DR, DRUMS, GM, KIT,
  bass, bend, comp, drums, instrument, line, melodic, note,
} from "../../../compose.mjs";
import { octaveFor } from "../../gestures.mjs";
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
  id: "rogue",
  palette: {
    lead: GM.tangoAccordion, second: GM.pizz, bass: GM.contrabass, color: GM.piano,
    style: "rogue", modes: ["harmonic", "minor", "phrygian"], feel: "mid", center: 64,
  },
  setup(song, s) {
    instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 55 });
    instrument(song, 1, s.palette.second, { volume: 78, pan: 50, reverb: 60 });
    instrument(song, 2, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
    instrument(song, 3, s.palette.color, { volume: 80, pan: 84, reverb: 60 });
    instrument(song, 7, s.palette.extra ?? GM.violin, { volume: 70, pan: 44, reverb: 65 });
    instrument(song, DRUMS, KIT.standard, { volume: 84, reverb: 45 });
  },
  open(sec) {
    // Claves marking the beat, a short bandoneon stab under a rising bend.
    note(sec, DRUMS, 0, 0.25, DR.claves, 72, { exact: true });
    note(sec, DRUMS, 0.75, 0.25, DR.claves, 60, { exact: true });
    note(sec, 0, 1.5, 0.4, melodic(sec, 0, 1.5, 0), 84, { exact: true });
    note(sec, 0, 1.5, 0.4, melodic(sec, 2, 1.5, 0), 80, { exact: true });
    for (let i = 0; i <= 4; i += 1) bend(sec, 0, 1 + (0.5 * i) / 4, -4096 + (4096 * i) / 4);
  },
  accompany(sec) {
    const last = (sec.bars - 1) * sec.song.beatsPerBar;
    comp(sec, { ch: 3, hits: [[0, 0.3, 1], [1.5, 0.3, 0.85], [3, 0.3, 0.9]], center: 60, vel: 56, until: last });
    comp(sec, { ch: 3, hits: [[0, 1.9, 1]], center: 60, vel: 58, from: last });
    drums(sec, {
      pattern: [
        [0, DR.claves, 50], [0.5, DR.cabasa, 28], [1, DR.cabasa, 30], [1.5, DR.claves, 44],
        [2, DR.cabasa, 28], [2.5, DR.cabasa, 30], [3, DR.claves, 48], [3.5, DR.cabasa, 28],
      ],
    });
    bass(sec, { ch: 2, pattern: [[0, "R", 0.9, 1], [2, "R", 0.9, 0.9]], vel: 72 });
  },
  close(sec, s) {
    // Three staccato stabs, ta-ta-TA with the last held, and claves on the last.
    const oct = s.leadOctave;
    note(sec, 0, 0, 0.3, melodic(sec, 0, 0, oct), 88, { exact: true });
    note(sec, 0, 0.5, 0.3, melodic(sec, 0, 0.5, oct), 84, { exact: true });
    note(sec, 0, 1, 0.95, melodic(sec, 0, 1, oct), 92, { exact: true });
    comp(sec, { ch: 3, hits: [[0, 0.3, 1], [0.5, 0.3, 0.9], [1, 0.95, 1]], center: 60, vel: 56 });
    note(sec, DRUMS, 1, 0.25, DR.claves, 70, { exact: true });
  },
  grow(sec, s) {
    // Bandoneon and piano trade the tune's first bar in call and response over
    // claves, with a rising violin bend across it.
    const first = firstBar(s.melody, sec.song.beatsPerBar);
    const oct = s.leadOctave ?? octaveFor(sec.k, first, s.palette.center);
    const bpb = sec.song.beatsPerBar;
    for (let bar = 0; bar < sec.bars; bar += 1) {
      if (bar % 2 === 0) {
        line(sec, { ch: 0, notes: first, octave: oct, vel: 80, at: bar * bpb });
      } else {
        line(sec, { ch: 3, notes: first, octave: oct - 1, vel: 76, at: bar * bpb });
      }
    }
    drums(sec, { pattern: [[0, DR.claves, 52], [1, DR.claves, 48], [2, DR.claves, 52], [3, DR.claves, 48]] });
    note(sec, 7, 0, sec.beats - 0.05, pitch(sec.k, 7, 1), 46, { exact: true });
    const steps = 8;
    for (let i = 0; i <= steps; i += 1) bend(sec, 7, (sec.beats * i) / steps, -4096 + (4096 * i) / steps);
  },
};
