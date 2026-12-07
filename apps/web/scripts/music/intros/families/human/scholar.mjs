// The human scholar's sub-style: chamber strings over a harpsichord continuo (R5831000).
// It plays no drums: the only sub-style without a kit.

import {
  GM,
  arp, bass, cc, instrument, line, melodic, note, pad,
} from "../../../compose.mjs";
import { glintRun, octaveFor } from "../../gestures.mjs";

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
  id: "scholar",
  palette: {
    lead: GM.violin, second: GM.viola, bass: GM.cello, color: GM.harpsichord,
    style: "scholar", modes: ["minor", "dorian", "major"], feel: "slow", center: 72,
  },
  setup(song, s) {
    instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 60 });
    instrument(song, 1, s.palette.second, { volume: 80, pan: 50, reverb: 65 });
    instrument(song, 2, s.palette.bass, { volume: 84, pan: 64, reverb: 40 });
    instrument(song, 3, s.palette.color, { volume: 76, pan: 84, reverb: 65 });
    instrument(song, 7, s.palette.extra ?? GM.warmPad, { volume: 70, pan: 76, reverb: 60 });
  },
  open(sec) {
    // Viola and cello on an open fifth swelling under a quick harpsichord run.
    note(sec, 2, 0, 1.95, melodic(sec, 0, 0, -1), 62, { exact: true });
    note(sec, 1, 0, 1.95, melodic(sec, 4, 0, -1), 60, { exact: true });
    for (let i = 0; i <= 4; i += 1) {
      cc(sec, 1, (2 * i) / 4, 11, 50 + ((127 - 50) * i) / 4);
      cc(sec, 2, (2 * i) / 4, 11, 50 + ((127 - 50) * i) / 4);
    }
    glintRun(sec, 3, 0, { count: 4 });
  },
  accompany(sec) {
    const last = (sec.bars - 1) * sec.song.beatsPerBar;
    arp(sec, { ch: 3, step: 0.25, pattern: [0, 1, 2, 3, 2, 1], center: 60, vel: 46, until: last });
    pad(sec, { ch: 1, center: 66, vel: 46 });
    bass(sec, {
      ch: 2,
      pattern: [
        [0, "R", 0.4, 1], [0.5, "5", 0.4, 0.75], [1, "8", 0.4, 0.85], [1.5, "5", 0.4, 0.75],
        [2, "R", 0.4, 0.9], [2.5, "5", 0.4, 0.75], [3, "8", 0.4, 0.85], [3.5, "5", 0.4, 0.75],
      ],
      vel: 62,
    });
  },
  close(sec, s) {
    // One beat of Isus4 resolving to one of I, the strings holding under it.
    pad(sec, { ch: 1, center: 66, vel: 50 });
    bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1]], vel: 64 });
    note(sec, 0, 0, 1.95, melodic(sec, 0, 0, s.leadOctave), 88, { exact: true });
    note(sec, 3, 0, 0.95, melodic(sec, 3, 0, 1), 52, { exact: true });
    note(sec, 3, 1, 0.95, melodic(sec, 2, 1, 1), 52, { exact: true });
  },
  grow(sec, s) {
    // A canon: the viola enters the tune's first bar one bar late over the continuo.
    arp(sec, { ch: 3, step: 0.25, pattern: [0, 1, 2, 3, 2, 1], center: 60, vel: 44 });
    bass(sec, {
      ch: 2,
      pattern: [
        [0, "R", 0.4, 1], [0.5, "5", 0.4, 0.75], [1, "8", 0.4, 0.85], [1.5, "5", 0.4, 0.75],
        [2, "R", 0.4, 0.9], [2.5, "5", 0.4, 0.75], [3, "8", 0.4, 0.85], [3.5, "5", 0.4, 0.75],
      ],
      vel: 60,
    });
    const first = firstBar(s.melody, sec.song.beatsPerBar);
    const oct = s.leadOctave ?? octaveFor(sec.k, first, s.palette.center);
    const bpb = sec.song.beatsPerBar;
    for (let bar = 0; bar < sec.bars; bar += 1) {
      line(sec, { ch: 0, notes: first, octave: oct, vel: 78, at: bar * bpb });
      if (bar >= 1) line(sec, { ch: 1, notes: first, octave: oct, vel: 72, at: bar * bpb });
    }
  },
};
