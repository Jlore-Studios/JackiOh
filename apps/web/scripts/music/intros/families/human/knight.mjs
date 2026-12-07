// The human knight's sub-style: heraldic brass over timpani and a snare roll (R5831000).

import {
  DR, DRUMS, GM, KIT,
  bass, cc, comp, drums, instrument, line, note, roots,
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
  id: "knight",
  palette: {
    lead: GM.trumpet, second: GM.horn, bass: GM.tuba, color: GM.trombone,
    style: "knight", modes: ["major", "mixolydian", "dorian"], feel: "mid", center: 66,
  },
  setup(song, s) {
    instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 55 });
    instrument(song, 1, s.palette.second, { volume: 82, pan: 50, reverb: 60 });
    instrument(song, 2, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
    instrument(song, 3, s.palette.color, { volume: 84, pan: 70, reverb: 50 });
    instrument(song, 4, GM.timpani, { volume: 88, pan: 64, reverb: 60 });
    instrument(song, 7, s.palette.extra ?? GM.warmPad, { volume: 74, pan: 76, reverb: 60 });
    instrument(song, DRUMS, KIT.standard, { volume: 84, reverb: 45 });
  },
  open(sec) {
    // Horns on a stacked fifth swelling over a snare-roll crescendo and one timpani stroke.
    note(sec, 1, 0, 1.95, pitch(sec.k, 0, -1), 70, { exact: true });
    note(sec, 1, 0, 1.95, pitch(sec.k, 4, -1), 70, { exact: true });
    for (let i = 0; i <= 8; i += 1) cc(sec, 1, (2 * i) / 8, 11, 50 + ((127 - 50) * i) / 8);
    for (let i = 0; i < 8; i += 1) note(sec, DRUMS, i * 0.25, 0.2, DR.snare, 36 + (54 * i) / 7, { exact: true });
    note(sec, 4, 0, 1.5, pitch(sec.k, 0, -2), 80, { exact: true });
  },
  accompany(sec) {
    const last = (sec.bars - 1) * sec.song.beatsPerBar;
    comp(sec, { ch: 1, hits: [[0, 0.45, 1], [1.5, 0.4, 0.75], [2, 1.9, 0.9]], center: 58, vel: 60, until: last });
    comp(sec, { ch: 1, hits: [[0, 1.9, 1]], center: 58, vel: 62, from: last });
    bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1], [2, "5", 1.9, 0.85]], vel: 72 });
    roots(sec, { ch: 4, octave: -2, vel: 64, hits: [[0, 0.5, 1], [2, 0.5, 0.8]] });
    drums(sec, { pattern: [[0, DR.crash, 70]], skip: (bar) => bar !== 0 });
  },
  close(sec) {
    const hold = sec.beats - 0.05;
    note(sec, 1, 0, hold, pitch(sec.k, 0, -1), 84, { exact: true });
    note(sec, 3, 0, hold, pitch(sec.k, 0, -1), 82, { exact: true });
    note(sec, 2, 0, hold, pitch(sec.k, 0, -2), 84, { exact: true });
    note(sec, 4, 0, 0.5, pitch(sec.k, 0, -2), 82, { exact: true });
    drums(sec, { pattern: [[0, DR.crash, 78]] });
  },
  grow(sec, s) {
    // Horn and trombone state the tune's first bar a step higher each bar.
    const first = firstBar(s.melody, sec.song.beatsPerBar);
    const oct = s.leadOctave ?? octaveFor(sec.k, first, s.palette.center);
    const bpb = sec.song.beatsPerBar;
    for (let bar = 0; bar < sec.bars; bar += 1) {
      line(sec, { ch: 1, notes: first.map(([d, b]) => [d + bar, b]), octave: oct, vel: 80, at: bar * bpb });
      line(sec, { ch: 3, notes: first.map(([d, b]) => [d + bar, b]), octave: oct - 1, vel: 76, at: bar * bpb });
    }
    const steps = sec.bars * bpb * 4;
    for (let i = 0; i < steps; i += 1) {
      note(sec, DRUMS, i * 0.25, 0.2, DR.snare, 40 + (44 * i) / (steps - 1), { exact: true });
    }
    roots(sec, { ch: 4, octave: -2, vel: 70, hits: [[0, 0.5, 1], [2, 0.5, 0.8]] });
  },
};
